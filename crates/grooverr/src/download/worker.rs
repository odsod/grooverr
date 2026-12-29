//! The download worker: it downloads, checks, unpacks and moves complete folders into a library.

use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use buffa::Enumeration;
use grooverr_proto::v1::{
    Problem,
    download::{State, Type},
};
use rusqlite::{OptionalExtension, params};
use tokio_util::sync::CancellationToken;

use crate::{
    app::App,
    download::{
        self, archive_refused, first_writable, no_writable_problem, site_down, unexpected,
        unpack::{self, Failure as UnpackFailure, Plan, Shape},
    },
    library,
    server::{
        caller::Caller,
        error::{self, Error},
        files::FilesLock,
        problems, row, time,
        work::{Signal, blocking},
    },
};

/// The `Pack.ini` of the folder for single songs, as DeadSync writes it.
const SINGLES_PACK_INI: &str = "[Group]\n\
# Written by DeadSync's Find Content.\n\
# Songs downloaded one at a time land here, all null-synced: one from\n\
# an ITG-synced pack has its offsets moved 9 ms as it installs.\n\
Version=1\n\
SyncOffset=NULL\n";

/// A row that the worker claimed.
struct Claimed {
    id: i64,
    kind: Type,
    url: Option<String>,
}

/// What happened to one download.
enum Outcome {
    Done,
    Stopped,
    Failed { from: State, problems: Vec<Problem> },
}

/// What the worker does once before any call arrives: reset interrupted rows and empty the hidden
/// folders, except the source files of uploads that wait.
///
/// # Errors
///
/// If the database or a folder cannot be used.
pub(crate) async fn startup(app: &App) -> Result<(), Error> {
    reset(app).await?;
    clean(app, true).await
}

/// Works all waiting downloads, oldest first.
///
/// # Errors
///
/// If the database cannot be used, or a fault of ours stops the round.
pub(crate) async fn run(
    app: App,
    _wake: Signal,
    stop: CancellationToken,
) -> Result<Option<Duration>, Error> {
    if stop.is_cancelled() {
        return Ok(None);
    }
    reset(&app).await?;
    clean(&app, false).await?;
    if stop.is_cancelled() {
        return Ok(None);
    }
    loop {
        if stop.is_cancelled() {
            break;
        }
        let Some(row) = claim(&app).await? else {
            break;
        };
        process(&app, row, &stop).await?;
    }
    clean(&app, false).await?;
    Ok(None)
}

async fn reset(app: &App) -> Result<(), Error> {
    app.db
        .write(&Caller::server(), |tx, _| {
            tx.execute(
                "UPDATE download SET state = ?, update_time = ?, problems = '[]'
                    WHERE state IN (?, ?)",
                params![
                    row::name(State::Pending),
                    time::now(),
                    row::name(State::Downloading),
                    row::name(State::Importing)
                ],
            )?;
            Ok(())
        })
        .await?;
    Ok(())
}

/// Removes staging that no row needs. At startup, also the temporary files of uploads that were on
/// their way. During work, those are in use.
async fn clean(app: &App, startup: bool) -> Result<(), Error> {
    let files = app.files.lock().await;
    let (libraries, waiting) = app
        .db
        .read(|conn| {
            let mut libraries =
                conn.prepare("SELECT folder FROM library ORDER BY create_time, path")?;
            let libraries = libraries
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            let mut uploads =
                conn.prepare("SELECT id FROM download WHERE type = ? AND state <> ?")?;
            let waiting = uploads
                .query_map(
                    params![row::name(Type::Upload), row::name(State::Succeeded)],
                    |row| row.get::<_, i64>(0),
                )?
                .collect::<Result<HashSet<_>, _>>()?;
            Ok((libraries, waiting))
        })
        .await?;
    let for_clean = files.clone();
    blocking(move || {
        clean_libraries(&for_clean, &libraries, &waiting, startup);
        Ok(())
    })
    .await?;
    drop(files);
    Ok(())
}

fn clean_libraries(files: &FilesLock, libraries: &[String], waiting: &HashSet<i64>, startup: bool) {
    for library in libraries {
        let hidden = Path::new(library).join("._grooverr");
        let entries = match fs::read_dir(&hidden) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                tracing::warn!(folder = %hidden.display(), %error, "cannot clean the hidden folder");
                continue;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == "uploads" {
                let kept = clean_uploads(files, &path, waiting, startup);
                if !kept {
                    let _: io::Result<()> = fs::remove_dir(&path);
                }
            } else {
                remove_path(files, &path);
            }
        }
        let _: io::Result<()> = fs::remove_dir(&hidden);
    }
}

fn clean_uploads(files: &FilesLock, uploads: &Path, waiting: &HashSet<i64>, startup: bool) -> bool {
    let Ok(entries) = fs::read_dir(uploads) else {
        return false;
    };
    let mut kept = false;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !startup && name.starts_with("incoming-") {
            kept = true;
            continue;
        }
        let waiting_id = name.parse::<i64>().is_ok_and(|id| waiting.contains(&id));
        if waiting_id {
            kept = true;
            continue;
        }
        remove_path(files, &path);
    }
    kept
}

fn remove_path(files: &FilesLock, path: &Path) {
    let Ok(about) = fs::symlink_metadata(path) else {
        return;
    };
    let removed = if about.is_dir() {
        files.remove_tree(path)
    } else {
        files.delete(path)
    };
    if let Err(error) = removed
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(path = %path.display(), %error, "cannot remove a temporary file");
    }
}

async fn claim(app: &App) -> Result<Option<Claimed>, Error> {
    app.db
        .write(&Caller::server(), |tx, _| {
            loop {
                let found = tx
                    .query_row(
                        "SELECT id, type, url FROM download WHERE state = ? ORDER BY id LIMIT 1",
                        [row::name(State::Pending)],
                        |row| {
                            Ok((
                                row.get::<_, i64>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, Option<String>>(2)?,
                            ))
                        },
                    )
                    .optional()?;
                let Some((id, kind_name, url)) = found else {
                    return Ok(None);
                };
                let kind = Type::from_proto_name(&kind_name).unwrap_or(Type::TYPE_UNSPECIFIED);
                match kind {
                    Type::Link | Type::Upload => {
                        let to = if kind == Type::Link {
                            State::Downloading
                        } else {
                            State::Importing
                        };
                        let changed = tx.execute(
                            "UPDATE download SET state = ?, update_time = ?,
                                downloaded_bytes = CASE WHEN type = ? THEN 0 ELSE NULL END,
                                size_bytes = CASE WHEN type = ? THEN NULL ELSE size_bytes END
                            WHERE id = ? AND state = ?",
                            params![
                                row::name(to),
                                time::now(),
                                row::name(Type::Link),
                                row::name(Type::Link),
                                id,
                                row::name(State::Pending)
                            ],
                        )? > 0;
                        if !changed {
                            continue;
                        }
                        return Ok(Some(Claimed { id, kind, url }));
                    }
                    Type::Release | Type::TYPE_UNSPECIFIED => {
                        let problem = [unexpected("This kind of download is not built yet.")];
                        download::update_state(tx, id, State::Pending, State::Failed, &problem)?;
                    }
                }
            }
        })
        .await
}

async fn process(app: &App, row: Claimed, stop: &CancellationToken) -> Result<(), Error> {
    download::ensure_initial_refresh(app).await?;
    let id = row.id;
    let outcome = match row.kind {
        Type::Link => run_link(app, &row, stop).await,
        Type::Upload => run_upload(app, &row, stop).await,
        Type::Release | Type::TYPE_UNSPECIFIED => Ok(Outcome::Failed {
            from: State::Pending,
            problems: vec![unexpected("This kind of download is not built yet.")],
        }),
    };
    match outcome {
        Ok(Outcome::Done | Outcome::Stopped) => {}
        Ok(Outcome::Failed { from, problems }) => {
            mark_failed(app, id, from, &problems).await?;
        }
        Err(error) => {
            let problem =
                unexpected("Grooverr had a fault while it handled the download. The log has more.");
            let _ = app
                .db
                .write(&Caller::server(), move |tx, _| {
                    let problems = [problem];
                    if download::update_state(tx, id, State::Downloading, State::Failed, &problems)?
                    {
                        return Ok(());
                    }
                    download::update_state(tx, id, State::Importing, State::Failed, &problems)?;
                    Ok(())
                })
                .await;
            clean(app, false).await?;
            return Err(error);
        }
    }
    clean(app, false).await?;
    Ok(())
}

async fn mark_failed(app: &App, id: i64, from: State, problems: &[Problem]) -> Result<(), Error> {
    let problems = problems.to_vec();
    app.db
        .write(&Caller::server(), move |tx, _| {
            download::update_state(tx, id, from, State::Failed, &problems)?;
            Ok(())
        })
        .await?;
    Ok(())
}

async fn row_active(app: &App, id: i64, state: State) -> Result<bool, Error> {
    app.db
        .read(move |conn| {
            let sql = "SELECT EXISTS (SELECT 1 FROM download WHERE id = ? AND state = ?)";
            Ok(conn.query_row(sql, params![id, row::name(state)], |row| {
                row.get::<_, bool>(0)
            })?)
        })
        .await
}

async fn run_link(app: &App, claim: &Claimed, stop: &CancellationToken) -> Result<Outcome, Error> {
    let url = claim.url.as_deref().unwrap_or_default().to_owned();
    let downloaded = match download_link(app, claim.id, &url, stop).await? {
        LinkDownload::Ready(path) => path,
        LinkDownload::Stopped => return Ok(Outcome::Stopped),
        LinkDownload::Failed(problems) => {
            return Ok(Outcome::Failed {
                from: State::Downloading,
                problems,
            });
        }
    };
    let id = claim.id;
    let importing = app
        .db
        .write(&Caller::server(), move |tx, _| {
            download::update_state(tx, id, State::Downloading, State::Importing, &[])
        })
        .await?;
    if !importing {
        return Ok(Outcome::Stopped);
    }
    import(app, claim.id, &downloaded, Some(&url), stop).await
}

async fn run_upload(
    app: &App,
    claim: &Claimed,
    stop: &CancellationToken,
) -> Result<Outcome, Error> {
    let libraries = app
        .db
        .read(|conn| {
            let mut statement =
                conn.prepare("SELECT folder FROM library ORDER BY create_time, path")?;
            let libraries = statement
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(libraries)
        })
        .await?;
    let first = libraries.first().cloned();
    let mut source = None;
    for folder in &libraries {
        let candidate = Path::new(folder)
            .join("._grooverr")
            .join("uploads")
            .join(claim.id.to_string());
        if candidate.is_file() {
            source = Some(candidate);
            break;
        }
    }
    let Some(source) = source else {
        let problem = match first {
            Some(folder) => problems::storage_failed(
                &folder,
                "does not have the uploaded file any more. Upload it again",
            ),
            None => problems::storage_failed(
                "libraries",
                "are empty: add a library folder that can be written",
            ),
        };
        return Ok(Outcome::Failed {
            from: State::Importing,
            problems: vec![problem],
        });
    };
    import(app, claim.id, &source, None, stop).await
}

enum LinkDownload {
    Ready(PathBuf),
    Stopped,
    Failed(Vec<Problem>),
}

async fn download_link(
    app: &App,
    id: i64,
    url: &str,
    stop: &CancellationToken,
) -> Result<LinkDownload, Error> {
    let choice = app
        .db
        .read(|conn| {
            if let Some(writable) = first_writable(conn)? {
                return Ok((Some(writable), None));
            }
            Ok((None, Some(no_writable_problem(conn)?)))
        })
        .await?;
    let Some((_, folder)) = choice.0 else {
        let problem = choice
            .1
            .unwrap_or_else(|| problems::storage_failed("libraries", "cannot take a download now"));
        return Ok(LinkDownload::Failed(vec![problem]));
    };
    let library_root = PathBuf::from(&folder);
    let temp_dir = library_root.join("._grooverr").join(id.to_string());
    let archive = temp_dir.join("archive.zip");
    {
        let files = app.files.lock().await;
        if let Err(cause) = files.create_dir(&temp_dir) {
            drop(files);
            return Ok(LinkDownload::Failed(vec![storage_problem(
                &library_root,
                &cause,
            )]));
        }
    }
    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .build()
    {
        Ok(client) => client,
        Err(error) => return Err(error::internal(&error)),
    };
    let request = client.get(url).send();
    tokio::pin!(request);
    let response = loop {
        tokio::select! {
            () = stop.cancelled() => return Ok(LinkDownload::Stopped),
            result = &mut request => match result {
                Ok(response) => break response,
                Err(error) => {
                    return Ok(LinkDownload::Failed(vec![site_down(format!(
                        "The site of the link did not answer: {error}."
                    ))]));
                }
            },
            () = tokio::time::sleep(Duration::from_millis(100)) => {
                if !row_active(app, id, State::Downloading).await? {
                    return Ok(LinkDownload::Stopped);
                }
            }
        }
    };
    let status = response.status();
    if !status.is_success() {
        return Ok(LinkDownload::Failed(vec![site_down(format!(
            "The site of the link answered with status {}.",
            status.as_u16()
        ))]));
    }
    let expected = response.content_length();
    if expected.is_some_and(|size| size > unpack::MAX_ARCHIVE_BYTES) {
        return Ok(LinkDownload::Failed(vec![archive_refused(format!(
            "The archive of the link is larger than {} GiB.",
            unpack::MAX_ARCHIVE_BYTES / (1024 * 1024 * 1024)
        ))]));
    }
    if let Some(size) = expected
        && !set_progress(app, id, 0, Some(size), State::Downloading).await?
    {
        return Ok(LinkDownload::Stopped);
    }
    stream_link(app, id, response, expected, archive, &library_root, stop).await
}

async fn stream_link(
    app: &App,
    id: i64,
    mut response: reqwest::Response,
    expected: Option<u64>,
    archive: PathBuf,
    library_root: &Path,
    stop: &CancellationToken,
) -> Result<LinkDownload, Error> {
    let (send, mut receive) = tokio::sync::mpsc::channel::<bytes::Bytes>(8);
    let archive_for_writer = archive.clone();
    let writer = tokio::task::spawn_blocking(move || -> io::Result<u64> {
        let mut file = fs::File::create(&archive_for_writer)?;
        let mut total = 0_u64;
        while let Some(chunk) = receive.blocking_recv() {
            file.write_all(&chunk)?;
            total += chunk.len() as u64;
        }
        file.sync_all()?;
        Ok(total)
    });
    let mut downloaded = 0_u64;
    let mut failed = None;
    let mut stopped = false;
    let mut last_progress = Instant::now();
    let mut last_check = Instant::now();
    loop {
        if stop.is_cancelled() {
            stopped = true;
            break;
        }
        if last_check.elapsed() >= Duration::from_millis(100) {
            if !row_active(app, id, State::Downloading).await? {
                stopped = true;
                break;
            }
            last_check = Instant::now();
        }
        let Some(next) = next_chunk(app, id, &mut response, stop).await? else {
            stopped = true;
            break;
        };
        match next {
            Ok(Some(chunk)) => {
                downloaded += chunk.len() as u64;
                if downloaded > unpack::MAX_ARCHIVE_BYTES {
                    failed = Some(archive_refused(format!(
                        "The archive of the link is larger than {} GiB.",
                        unpack::MAX_ARCHIVE_BYTES / (1024 * 1024 * 1024)
                    )));
                    break;
                }
                if send.send(chunk).await.is_err() {
                    break;
                }
                if last_progress.elapsed() >= Duration::from_secs(1)
                    && !set_progress(app, id, downloaded, None, State::Downloading).await?
                {
                    stopped = true;
                    break;
                } else if last_progress.elapsed() >= Duration::from_secs(1) {
                    last_progress = Instant::now();
                }
            }
            Ok(None) => break,
            Err(error) => {
                failed = Some(site_down(format!(
                    "The site stopped sending the file: {error}."
                )));
                break;
            }
        }
    }
    drop(send);
    let written = writer.await;
    if stopped {
        let _ = written;
        return Ok(LinkDownload::Stopped);
    }
    if let Some(problem) = failed {
        let _ = written;
        return Ok(LinkDownload::Failed(vec![problem]));
    }
    match written {
        Ok(Ok(total)) => {
            if let Some(expected) = expected
                && total != expected
            {
                return Ok(LinkDownload::Failed(vec![site_down(format!(
                    "The site sent {total} bytes but said it would send {expected}."
                ))]));
            }
            if !set_progress(app, id, total, None, State::Downloading).await? {
                return Ok(LinkDownload::Stopped);
            }
            Ok(LinkDownload::Ready(archive))
        }
        Ok(Err(cause)) => Ok(LinkDownload::Failed(vec![storage_problem(
            library_root,
            &cause,
        )])),
        Err(error) => Err(error::internal(&error)),
    }
}

async fn next_chunk(
    app: &App,
    id: i64,
    response: &mut reqwest::Response,
    stop: &CancellationToken,
) -> Result<Option<reqwest::Result<Option<bytes::Bytes>>>, Error> {
    let chunk = response.chunk();
    tokio::pin!(chunk);
    loop {
        tokio::select! {
            () = stop.cancelled() => return Ok(None),
            result = &mut chunk => return Ok(Some(result)),
            () = tokio::time::sleep(Duration::from_millis(100)) => {
                if !row_active(app, id, State::Downloading).await? {
                    return Ok(None);
                }
            }
        }
    }
}

async fn set_progress(
    app: &App,
    id: i64,
    downloaded: u64,
    size: Option<u64>,
    state: State,
) -> Result<bool, Error> {
    let downloaded = i64::try_from(downloaded).map_err(|error| error::internal(&error))?;
    let size = size
        .map(|size| i64::try_from(size).map_err(|error| error::internal(&error)))
        .transpose()?;
    app.db
        .write(&Caller::server(), move |tx, _| {
            let changed = tx.execute(
                "UPDATE download SET downloaded_bytes = ?, size_bytes = COALESCE(?, size_bytes)
                    WHERE id = ? AND state = ?",
                params![downloaded, size, id, row::name(state)],
            )? > 0;
            Ok(changed)
        })
        .await
}

struct Existing {
    library_folder: String,
    folder: String,
}

struct Destination {
    library_root: PathBuf,
    existing: Option<Existing>,
}

impl Destination {
    fn existing(&self) -> Option<&Existing> {
        self.existing.as_ref()
    }
}

async fn import(
    app: &App,
    id: i64,
    archive: &Path,
    page_url: Option<&str>,
    stop: &CancellationToken,
) -> Result<Outcome, Error> {
    let plan = match inspect_plan(archive).await? {
        Ok(plan) => plan,
        Err(problems) => {
            return Ok(Outcome::Failed {
                from: State::Importing,
                problems,
            });
        }
    };
    let (destination, wanted) = match choose_destination(app, &plan).await? {
        Ok(found) => found,
        Err(problems) => {
            return Ok(Outcome::Failed {
                from: State::Importing,
                problems,
            });
        }
    };
    let tree = match extract_to(app, id, archive, &plan, &destination.library_root, stop).await? {
        ExtractOutcome::Done(tree) => tree,
        ExtractOutcome::Stopped => return Ok(Outcome::Stopped),
        ExtractOutcome::Failed(problems) => {
            return Ok(Outcome::Failed {
                from: State::Importing,
                problems,
            });
        }
    };
    let files = app.files.lock().await;
    let context = CommitContext {
        app,
        files: &files,
        id,
        plan: &plan,
        destination: &destination,
        wanted: &wanted,
        tree: &tree,
        stop,
    };
    let committed = commit(&context).await?;
    drop(files);
    let (pack_folder, song_folder) = match committed {
        CommitOutcome::Done {
            pack_folder,
            song_folder,
        } => (pack_folder, song_folder),
        CommitOutcome::Stopped => return Ok(Outcome::Stopped),
        CommitOutcome::Failed(problems) => {
            return Ok(Outcome::Failed {
                from: State::Importing,
                problems,
            });
        }
    };
    save_import(
        app,
        id,
        &pack_folder,
        song_folder.as_deref(),
        page_url,
        stop,
    )
    .await
}

async fn inspect_plan(archive: &Path) -> Result<Result<Plan, Vec<Problem>>, Error> {
    let bytes = match fs::metadata(archive) {
        Ok(metadata) => metadata.len(),
        Err(error) => return Ok(Err(vec![storage_problem(archive, &error)])),
    };
    let archive_path = archive.to_path_buf();
    let inspected =
        tokio::task::spawn_blocking(move || unpack::inspect(&archive_path, bytes)).await;
    match inspected {
        Ok(Ok(plan)) => Ok(Ok(plan)),
        Ok(Err(UnpackFailure::Refused(refused))) => Ok(Err(vec![archive_refused(refused.message)])),
        Ok(Err(UnpackFailure::Storage { path, error })) => {
            Ok(Err(vec![storage_problem(&path, &error)]))
        }
        Err(error) => Err(error::internal(&error)),
    }
}

async fn choose_destination(
    app: &App,
    plan: &Plan,
) -> Result<Result<(Destination, String), Vec<Problem>>, Error> {
    let wanted = match &plan.shape {
        Shape::Song(_) => "Singles".to_owned(),
        Shape::Pack(top) => top.clone(),
    };
    let wanted_for_query = wanted.clone();
    let (existing, writable, no_writable) = app
        .db
        .read(move |conn| {
            let existing = conn
                .query_row(
                    "SELECT library.folder, pack.folder FROM pack
                        JOIN library ON library.path = pack.library
                        WHERE pack.folder_name = ? COLLATE NOCASE LIMIT 1",
                    [&wanted_for_query],
                    |row| {
                        Ok(Existing {
                            library_folder: row.get(0)?,
                            folder: row.get(1)?,
                        })
                    },
                )
                .optional()?;
            if existing.is_some() {
                return Ok((existing, None, None));
            }
            let writable = first_writable(conn)?;
            let no_writable = if writable.is_none() {
                Some(no_writable_problem(conn)?)
            } else {
                None
            };
            Ok((None, writable, no_writable))
        })
        .await?;
    let library_root = if let Some(existing) = &existing {
        PathBuf::from(&existing.library_folder)
    } else if let Some((_, folder)) = &writable {
        PathBuf::from(folder)
    } else {
        let problem = no_writable
            .unwrap_or_else(|| problems::storage_failed("libraries", "cannot take a download now"));
        return Ok(Err(vec![problem]));
    };
    Ok(Ok((
        Destination {
            library_root,
            existing,
        },
        wanted,
    )))
}

enum ExtractOutcome {
    Done(PathBuf),
    Stopped,
    Failed(Vec<Problem>),
}

async fn extract_to(
    app: &App,
    id: i64,
    archive: &Path,
    plan: &Plan,
    library_root: &Path,
    stop: &CancellationToken,
) -> Result<ExtractOutcome, Error> {
    let temp_dir = library_root.join("._grooverr").join(id.to_string());
    let tree = temp_dir.join("tree");
    {
        let files = app.files.lock().await;
        if let Err(cause) = files.create_dir(&temp_dir) {
            drop(files);
            return Ok(ExtractOutcome::Failed(vec![storage_problem(
                library_root,
                &cause,
            )]));
        }
        if fs::symlink_metadata(&tree).is_ok()
            && let Err(cause) = files.remove_tree(&tree)
        {
            drop(files);
            return Ok(ExtractOutcome::Failed(vec![storage_problem(&tree, &cause)]));
        }
    }
    let flag = Arc::new(AtomicBool::new(false));
    let extract_archive = archive.to_path_buf();
    let extract_tree = tree.clone();
    let extract_plan = plan.clone();
    let extract_stop = stop.clone();
    let extract_flag = Arc::clone(&flag);
    let mut worker = tokio::task::spawn_blocking(move || {
        let mut check = move || extract_flag.load(Ordering::Relaxed) || extract_stop.is_cancelled();
        unpack::extract(&extract_archive, &extract_plan, &extract_tree, &mut check)
    });
    let extracted = loop {
        tokio::select! {
            result = &mut worker => break result,
            () = tokio::time::sleep(Duration::from_millis(100)) => {
                if !flag.load(Ordering::Relaxed)
                    && !row_active(app, id, State::Importing).await.unwrap_or(false)
                {
                    flag.store(true, Ordering::Relaxed);
                }
            }
        }
    };
    match extracted {
        Ok(Ok(true)) => Ok(ExtractOutcome::Done(tree)),
        Ok(Ok(false)) => Ok(ExtractOutcome::Stopped),
        Ok(Err(UnpackFailure::Refused(refused))) => {
            Ok(ExtractOutcome::Failed(vec![archive_refused(
                refused.message,
            )]))
        }
        Ok(Err(UnpackFailure::Storage { path, error })) => {
            Ok(ExtractOutcome::Failed(vec![storage_problem(&path, &error)]))
        }
        Err(error) => Err(error::internal(&error)),
    }
}

async fn save_import(
    app: &App,
    id: i64,
    pack_folder: &str,
    song_folder: Option<&str>,
    page_url: Option<&str>,
    stop: &CancellationToken,
) -> Result<Outcome, Error> {
    let page_url = page_url.map(ToOwned::to_owned);
    let whole_pack = song_folder.is_none();
    let saved = app
        .db
        .write(&Caller::server(), {
            let pack_folder = pack_folder.to_owned();
            let song_folder = song_folder.map(ToOwned::to_owned);
            move |tx, _| {
                let changed = tx.execute(
                    "UPDATE download SET pack_folder = ?, song_folder = ?
                        WHERE id = ? AND state = ?",
                    params![
                        song_folder.as_ref().map(|_| pack_folder.as_str()),
                        song_folder.as_deref(),
                        id,
                        row::name(State::Importing)
                    ],
                )? > 0;
                if !changed {
                    return Ok(false);
                }
                tx.execute(
                    "INSERT OR IGNORE INTO download_pack (download, pack_folder) VALUES (?, ?)",
                    params![id, &pack_folder],
                )?;
                let now = time::now();
                tx.execute(
                    "INSERT INTO origin (pack_folder, song_folder, page_url, sync, complete, create_time)
                        VALUES (?, NULL, ?, NULL, ?, ?)
                        ON CONFLICT DO UPDATE SET page_url = coalesce(page_url, excluded.page_url),
                            complete = max(coalesce(complete, 0), coalesce(excluded.complete, 0))",
                    params![&pack_folder, page_url.as_deref(), whole_pack, &now],
                )?;
                if let Some(song) = song_folder.as_deref() {
                    tx.execute(
                        "INSERT INTO origin (pack_folder, song_folder, page_url, sync, complete, create_time)
                            VALUES (?, ?, ?, NULL, ?, ?)
                            ON CONFLICT DO UPDATE SET page_url = coalesce(page_url, excluded.page_url),
                                complete = max(coalesce(complete, 0), coalesce(excluded.complete, 0))",
                        params![&pack_folder, song, page_url.as_deref(), false, &now],
                    )?;
                }
                Ok(true)
            }
        })
        .await?;
    if !saved {
        return Ok(Outcome::Stopped);
    }
    if let Err(error) = library::refresh::run(app).await {
        return Ok(Outcome::Failed {
            from: State::Importing,
            problems: vec![unexpected(format!(
                "Grooverr could not read the library after the download: {error}."
            ))],
        });
    }
    if stop.is_cancelled() {
        return Ok(Outcome::Stopped);
    }
    let succeeded = app
        .db
        .write(&Caller::server(), move |tx, _| {
            download::update_state(tx, id, State::Importing, State::Succeeded, &[])
        })
        .await?;
    if succeeded {
        Ok(Outcome::Done)
    } else {
        Ok(Outcome::Stopped)
    }
}

enum CommitOutcome {
    Done {
        pack_folder: String,
        song_folder: Option<String>,
    },
    Stopped,
    Failed(Vec<Problem>),
}

struct CommitContext<'a> {
    app: &'a App,
    files: &'a FilesLock,
    id: i64,
    plan: &'a Plan,
    destination: &'a Destination,
    wanted: &'a str,
    tree: &'a Path,
    stop: &'a CancellationToken,
}

async fn commit(context: &CommitContext<'_>) -> Result<CommitOutcome, Error> {
    let library_root = context.destination.library_root.as_path();
    let pack_path =
        match resolve_pack_path(library_root, context.destination.existing(), context.wanted) {
            Ok(path) => path,
            Err(problems) => return Ok(CommitOutcome::Failed(problems)),
        };
    let pack_exists = match path_exists(&pack_path) {
        Ok(exists) => exists,
        Err(problems) => return Ok(CommitOutcome::Failed(problems)),
    };
    let committed = match &context.plan.shape {
        Shape::Song(top) => commit_song(context, &pack_path, top).await?,
        Shape::Pack(_) => commit_pack(context, &pack_path, pack_exists).await?,
    };
    let song_folder = match committed {
        CommitStep::Done(song) => song,
        CommitStep::Stopped => return Ok(CommitOutcome::Stopped),
        CommitStep::Failed(problems) => return Ok(CommitOutcome::Failed(problems)),
    };
    let pack_folder = pack_path.file_name().map_or_else(
        || context.wanted.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    Ok(CommitOutcome::Done {
        pack_folder,
        song_folder,
    })
}

enum CommitStep {
    Done(Option<String>),
    Stopped,
    Failed(Vec<Problem>),
}

fn resolve_pack_path(
    library_root: &Path,
    existing: Option<&Existing>,
    wanted: &str,
) -> Result<PathBuf, Vec<Problem>> {
    if let Some(existing) = existing {
        return Ok(library_root.join(&existing.folder));
    }
    match find_child_ci(library_root, wanted) {
        Ok(Some(path)) => Ok(path),
        Ok(None) => Ok(library_root.join(wanted)),
        Err(cause) => Err(vec![storage_problem(library_root, &cause)]),
    }
}

fn path_exists(path: &Path) -> Result<bool, Vec<Problem>> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(cause) => Err(vec![storage_problem(path, &cause)]),
    }
}

async fn commit_song(
    context: &CommitContext<'_>,
    pack_path: &Path,
    top: &str,
) -> Result<CommitStep, Error> {
    let files = context.files;
    if let Err(cause) = ensure_dir(files, pack_path) {
        return Ok(CommitStep::Failed(vec![storage_problem(pack_path, &cause)]));
    }
    write_singles_ini(files, pack_path);
    let song_name = unpack::song_folder_name(top);
    let existing_song = match find_child_ci(pack_path, &song_name) {
        Ok(found) => found,
        Err(cause) => return Ok(CommitStep::Failed(vec![storage_problem(pack_path, &cause)])),
    };
    if let Some(path) = existing_song {
        return Ok(CommitStep::Done(Some(path.file_name().map_or_else(
            || song_name.clone(),
            |name| name.to_string_lossy().into_owned(),
        ))));
    }
    if context.stop.is_cancelled() || !row_active(context.app, context.id, State::Importing).await?
    {
        return Ok(CommitStep::Stopped);
    }
    let destination = pack_path.join(&song_name);
    if let Err(cause) = files.rename(context.tree, &destination) {
        return Ok(CommitStep::Failed(vec![storage_problem(pack_path, &cause)]));
    }
    Ok(CommitStep::Done(Some(song_name)))
}

async fn commit_pack(
    context: &CommitContext<'_>,
    pack_path: &Path,
    pack_exists: bool,
) -> Result<CommitStep, Error> {
    let files = context.files;
    if pack_exists {
        match fs::metadata(pack_path) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => {
                return Ok(CommitStep::Failed(vec![problems::storage_failed(
                    &pack_path.display().to_string(),
                    "is not a folder",
                )]));
            }
            Err(cause) => {
                return Ok(CommitStep::Failed(vec![storage_problem(pack_path, &cause)]));
            }
        }
        let mut children = match fs::read_dir(context.tree) {
            Ok(entries) => entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name())
                .collect::<Vec<_>>(),
            Err(cause) => {
                return Ok(CommitStep::Failed(vec![storage_problem(
                    context.tree,
                    &cause,
                )]));
            }
        };
        children.sort();
        for child in children {
            let child_name = child.to_string_lossy().into_owned();
            match find_child_ci(pack_path, &child_name) {
                Ok(Some(_)) => continue,
                Ok(None) => {}
                Err(cause) => {
                    return Ok(CommitStep::Failed(vec![storage_problem(pack_path, &cause)]));
                }
            }
            if context.stop.is_cancelled()
                || !row_active(context.app, context.id, State::Importing).await?
            {
                return Ok(CommitStep::Stopped);
            }
            if let Err(cause) = files.rename(&context.tree.join(&child), &pack_path.join(&child)) {
                return Ok(CommitStep::Failed(vec![storage_problem(pack_path, &cause)]));
            }
        }
    } else {
        if let Some(parent) = pack_path.parent()
            && let Err(cause) = ensure_dir(files, parent)
        {
            return Ok(CommitStep::Failed(vec![storage_problem(parent, &cause)]));
        }
        if context.stop.is_cancelled()
            || !row_active(context.app, context.id, State::Importing).await?
        {
            return Ok(CommitStep::Stopped);
        }
        if let Err(cause) = files.rename(context.tree, pack_path) {
            return Ok(CommitStep::Failed(vec![storage_problem(pack_path, &cause)]));
        }
    }
    if context.plan.songs.len() != 1 {
        return Ok(CommitStep::Done(None));
    }
    let song = &context.plan.songs[0];
    match find_child_ci(pack_path, song) {
        Ok(Some(path)) => Ok(CommitStep::Done(Some(
            path.file_name()
                .map_or_else(|| song.clone(), |name| name.to_string_lossy().into_owned()),
        ))),
        Ok(None) => Ok(CommitStep::Done(Some(song.clone()))),
        Err(cause) => Ok(CommitStep::Failed(vec![storage_problem(pack_path, &cause)])),
    }
}

fn ensure_dir(files: &FilesLock, path: &Path) -> io::Result<()> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "there is a file with this name",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => files.create_dir(path),
        Err(error) => Err(error),
    }
}

fn find_child_ci(parent: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    let entries = match fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case(name)
        {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

fn write_singles_ini(files: &FilesLock, pack_path: &Path) {
    match find_child_ci(pack_path, "Pack.ini") {
        Ok(Some(_)) => {}
        Ok(None) => {
            if let Err(error) =
                files.replace(&pack_path.join("Pack.ini"), SINGLES_PACK_INI.as_bytes())
            {
                tracing::warn!(path = %pack_path.display(), %error, "cannot write Pack.ini");
            }
        }
        Err(error) => {
            tracing::warn!(path = %pack_path.display(), %error, "cannot look for Pack.ini");
        }
    }
}

fn storage_problem(path: &Path, cause: &io::Error) -> Problem {
    problems::storage_failed(
        &path.display().to_string(),
        &format!("cannot be used: {cause}"),
    )
}
