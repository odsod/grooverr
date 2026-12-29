//! The download worker: get the file, inspect, extract, commit, record, refresh, succeed.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use buffa::Enumeration;
use grooverr_proto::v1::{
    Problem,
    download::{State, Type},
    release::Type as ReleaseType,
};
use rusqlite::{OptionalExtension, params};
use tokio_util::sync::CancellationToken;

use super::{
    commit::{self, Committed, Destination},
    link,
};
use crate::{
    app::App,
    download::{
        self, archive_refused, first_writable, no_writable_problem, unexpected,
        unpack::{self, Failure as UnpackFailure, Plan},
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

struct Claimed {
    id: i64,
    kind: Type,
    url: Option<String>,
    source_file: Option<String>,
    release: Option<String>,
}

struct Origin {
    pack_page: Option<String>,
    song_page: Option<String>,
    sync: Option<String>,
    complete: Option<bool>,
}

struct Placement {
    pack_folder: Option<String>,
}

struct Fetched {
    archive: PathBuf,
    origin: Origin,
    placement: Placement,
}

/// The outcome of a step: a stop with no error, problems for the person in a state, or a fault of ours.
pub(super) enum Step {
    Stopped,
    Failed { from: State, problems: Vec<Problem> },
    Fault(Error),
}

impl From<Error> for Step {
    fn from(error: Error) -> Self {
        Self::Fault(error)
    }
}

pub(super) fn failed(from: State, problem: Problem) -> Step {
    Step::Failed {
        from,
        problems: vec![problem],
    }
}

pub(super) fn storage_problem(path: &Path, cause: &io::Error) -> Problem {
    problems::storage_failed(
        &path.display().to_string(),
        &format!("cannot be used: {cause}"),
    )
}

pub(super) fn at<T>(result: io::Result<T>, from: State, path: &Path) -> Result<T, Step> {
    result.map_err(|cause| failed(from, storage_problem(path, &cause)))
}

pub(super) fn check(stop: &CancellationToken) -> Result<(), Step> {
    if stop.is_cancelled() {
        Err(Step::Stopped)
    } else {
        Ok(())
    }
}

pub(super) async fn blocking_step<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Step> + Send + 'static,
) -> Result<T, Step> {
    match blocking(move || Ok(work())).await {
        Ok(result) => result,
        Err(error) => Err(Step::Fault(error)),
    }
}

pub(crate) async fn startup(app: &App) -> Result<(), Error> {
    reset(app).await?;
    super::clean::clean(app, true).await
}

pub(crate) async fn run(
    app: App,
    wake: Signal,
    stop: CancellationToken,
) -> Result<Option<Duration>, Error> {
    if stop.is_cancelled() {
        return Ok(None);
    }
    reset(&app).await?;
    super::clean::clean(&app, false).await?;
    while !stop.is_cancelled() {
        let Some(row) = claim(&app).await? else {
            break;
        };
        process(&app, &row, &wake, &stop).await?;
    }
    super::clean::clean(&app, false).await?;
    Ok(None)
}

/// Puts rows that were active when the server stopped back in the queue; staging is still there.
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

/// Moves the oldest pending row to its active state, and fails rows of kinds not built, in one transaction.
async fn claim(app: &App) -> Result<Option<Claimed>, Error> {
    app.db
        .write(&Caller::server(), |tx, _| {
            loop {
                let found = tx
                    .query_row(
                        "SELECT id, type, url, source_file, release FROM download
                            WHERE state = ? ORDER BY id LIMIT 1",
                        [row::name(State::Pending)],
                        |row| {
                            Ok((
                                row.get::<_, i64>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, Option<String>>(2)?,
                                row.get::<_, Option<String>>(3)?,
                                row.get::<_, Option<String>>(4)?,
                            ))
                        },
                    )
                    .optional()?;
                let Some((id, kind_name, url, source_file, release)) = found else {
                    return Ok(None);
                };
                let kind = Type::from_proto_name(&kind_name).unwrap_or(Type::TYPE_UNSPECIFIED);
                if !matches!(kind, Type::Link | Type::Upload | Type::Release) {
                    let problem = [unexpected("This kind of download is not built yet.")];
                    download::update_state(tx, id, State::Pending, State::Failed, &problem)?;
                    continue;
                }
                let to = if matches!(kind, Type::Link | Type::Release) {
                    State::Downloading
                } else {
                    State::Importing
                };
                let changed = tx.execute(
                    "UPDATE download SET state = ?, update_time = ?,
                        downloaded_bytes = CASE WHEN type IN (?, ?) THEN 0 ELSE NULL END,
                        size_bytes = CASE WHEN type = ? THEN NULL ELSE size_bytes END
                    WHERE id = ? AND state = ?",
                    params![
                        row::name(to),
                        time::now(),
                        row::name(Type::Link),
                        row::name(Type::Release),
                        row::name(Type::Link),
                        id,
                        row::name(State::Pending)
                    ],
                )? > 0;
                if changed {
                    return Ok(Some(Claimed {
                        id,
                        kind,
                        url,
                        source_file,
                        release,
                    }));
                }
            }
        })
        .await
}

async fn process(
    app: &App,
    row: &Claimed,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<(), Error> {
    match work(app, row, wake, stop).await {
        Ok(()) | Err(Step::Stopped) => {}
        Err(Step::Failed { from, problems }) => {
            let problems = problems.clone();
            let id = row.id;
            app.db
                .write(&Caller::server(), move |tx, _| {
                    download::update_state(tx, id, from, State::Failed, &problems)?;
                    Ok(())
                })
                .await?;
        }
        Err(Step::Fault(error)) => {
            let problem =
                unexpected("Grooverr had a fault while it handled the download. The log has more.");
            let id = row.id;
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
            super::clean::clean(app, false).await?;
            return Err(error);
        }
    }
    super::clean::clean(app, false).await?;
    Ok(())
}

pub(super) async fn row_active(app: &App, id: i64, state: State) -> Result<bool, Error> {
    app.db
        .read(move |conn| {
            let sql = "SELECT EXISTS (SELECT 1 FROM download WHERE id = ? AND state = ?)";
            Ok(conn.query_row(sql, params![id, row::name(state)], |row| {
                row.get::<_, bool>(0)
            })?)
        })
        .await
}

/// One straight line of steps.
async fn work(
    app: &App,
    claim: &Claimed,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<(), Step> {
    check(stop)?;
    ensure_libraries_read(app).await?;
    let Fetched {
        archive,
        origin,
        placement,
    } = get_file(app, claim, wake, stop).await?;
    check(stop)?;
    let plan = inspect_plan(&archive, stop).await?;
    check(stop)?;
    let destination = choose_destination(app, &plan, &placement).await?;
    check(stop)?;
    let tree = extract(
        app,
        claim.id,
        &archive,
        &plan,
        &destination.library_root,
        wake,
        stop,
    )
    .await?;
    check(stop)?;
    let files = app.files.lock().await;
    let wanted = placement
        .pack_folder
        .clone()
        .unwrap_or_else(|| plan.pack_folder().to_owned());
    let committed = commit(
        app,
        &files,
        Target {
            id: claim.id,
            plan,
            destination,
            tree,
            wanted,
        },
        wake,
        stop,
    )
    .await?;
    // The row stays IMPORTING until `succeed`. If the server stops after the rename and before
    // this record, the next start imports the same file again, finds the folder already there,
    // and records the origin then. So neither the song nor its origin is lost.
    record(app, claim.id, &committed, &origin).await?;
    drop(files);
    refresh(app).await?;
    check(stop)?;
    succeed(app, claim.id, &committed).await
}

async fn ensure_libraries_read(app: &App) -> Result<(), Step> {
    let unread = app
        .db
        .read(|conn| {
            let sql = "SELECT EXISTS (SELECT 1 FROM library
                LEFT JOIN library_state ON library_state.library = library.path
                WHERE library_state.library IS NULL)";
            Ok(conn.query_row(sql, [], |row| row.get::<_, bool>(0))?)
        })
        .await?;
    if unread && !app.signals.stop.is_cancelled() {
        library::refresh::run(app).await?;
    }
    Ok(())
}

async fn get_file(
    app: &App,
    claim: &Claimed,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<Fetched, Step> {
    match claim.kind {
        Type::Link => {
            let url = claim.url.clone().unwrap_or_default();
            let archive = link::download(app, claim.id, &url, wake, stop).await?;
            finish_download(app, claim.id).await?;
            Ok(Fetched {
                archive,
                origin: Origin {
                    pack_page: Some(url.clone()),
                    song_page: Some(url),
                    sync: None,
                    complete: None,
                },
                placement: Placement { pack_folder: None },
            })
        }
        Type::Upload => Ok(Fetched {
            archive: upload_source(app, claim).await?,
            origin: Origin {
                pack_page: None,
                song_page: None,
                sync: None,
                complete: None,
            },
            placement: Placement { pack_folder: None },
        }),
        Type::Release => release_file(app, claim, wake, stop).await,
        Type::TYPE_UNSPECIFIED => Err(failed(
            State::Pending,
            unexpected("This kind of download is not built yet."),
        )),
    }
}

async fn finish_download(app: &App, id: i64) -> Result<(), Step> {
    let changed = app
        .db
        .write(&Caller::server(), move |tx, _| {
            download::update_state(tx, id, State::Downloading, State::Importing, &[])
        })
        .await?;
    if changed { Ok(()) } else { Err(Step::Stopped) }
}

async fn release_file(
    app: &App,
    claim: &Claimed,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<Fetched, Step> {
    let path = claim.release.clone().unwrap_or_default();
    let release = fetch_release(app, &path).await?;
    let is_song = release.r#type.and_then(|value| value.as_known()) == Some(ReleaseType::SONG);
    if !set_release_fields(app, claim.id, State::Downloading, &release).await? {
        return Err(Step::Stopped);
    }
    let (parent, placement) = if is_song {
        if let Some(parent_path) = release.pack_release.clone() {
            let parent = fetch_release(app, &parent_path).await?;
            let folder = parent.display_name.as_deref().map(unpack::folder_name);
            (
                Some(parent),
                Placement {
                    pack_folder: folder,
                },
            )
        } else {
            (None, Placement { pack_folder: None })
        }
    } else {
        (None, Placement { pack_folder: None })
    };
    let archive =
        super::release_download::download(app, claim.id, &path, release.size_bytes, wake, stop)
            .await?;
    finish_download(app, claim.id).await?;
    let sync = release
        .published_sync
        .or_else(|| parent.as_ref().and_then(|parent| parent.published_sync))
        .and_then(|value| value.as_known())
        .map(row::name)
        .map(ToOwned::to_owned);
    let origin = if is_song {
        Origin {
            pack_page: parent
                .as_ref()
                .and_then(|parent| parent.page_url.clone())
                .or_else(|| release.page_url.clone()),
            song_page: release.page_url.clone(),
            sync,
            complete: Some(false),
        }
    } else {
        Origin {
            pack_page: release.page_url.clone(),
            song_page: release.page_url.clone(),
            sync,
            complete: Some(true),
        }
    };
    Ok(Fetched {
        archive,
        origin,
        placement,
    })
}

async fn fetch_release(app: &App, path: &str) -> Result<grooverr_proto::v1::Release, Step> {
    match crate::release::get_for_download(app, path).await {
        Ok(release) => Ok(release),
        Err(crate::release::FetchError::NotFound) => {
            Err(failed(State::Downloading, site_down_release(path)))
        }
        Err(crate::release::FetchError::Site(problem)) => Err(failed(State::Downloading, *problem)),
        Err(crate::release::FetchError::Fault(error)) => Err(Step::Fault(error)),
    }
}

fn site_down_release(path: &str) -> Problem {
    Problem {
        reason: Some(grooverr_proto::v1::problem::Reason::SITE_DOWN.into()),
        message: Some(format!(
            "The site no longer has `{path}`. Delete this download."
        )),
        ..Problem::default()
    }
}

async fn set_release_fields(
    app: &App,
    id: i64,
    state: State,
    release: &grooverr_proto::v1::Release,
) -> Result<bool, Step> {
    let display_name = release.display_name.clone();
    let size_bytes = release.size_bytes;
    let changed = app
        .db
        .write(&Caller::server(), move |tx, _| {
            Ok(tx.execute(
                "UPDATE download SET display_name = COALESCE(?, display_name),
                    size_bytes = COALESCE(?, size_bytes)
                WHERE id = ? AND state = ?",
                params![display_name, size_bytes, id, row::name(state)],
            )? > 0)
        })
        .await?;
    Ok(changed)
}

async fn upload_source(app: &App, claim: &Claimed) -> Result<PathBuf, Step> {
    let folders = app
        .db
        .read(|conn| {
            let mut libraries =
                conn.prepare("SELECT folder FROM library ORDER BY create_time, path")?;
            let folders = libraries.query_map([], |row| row.get::<_, String>(0))?;
            Ok(folders.collect::<Result<Vec<_>, _>>()?)
        })
        .await?;
    let first = folders.first().cloned();
    let name = claim.source_file.clone().unwrap_or_default();
    let source = blocking(move || {
        Ok(folders
            .into_iter()
            .map(|folder| Path::new(&folder).join("._grooverr/uploads").join(&name))
            .find(|path| path.is_file()))
    })
    .await?;
    if let Some(path) = source {
        Ok(path)
    } else {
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
        Err(failed(State::Importing, problem))
    }
}

async fn inspect_plan(archive: &Path, stop: &CancellationToken) -> Result<Plan, Step> {
    check(stop)?;
    let path = archive.to_path_buf();
    blocking_step(move || {
        let bytes = fs::metadata(&path)
            .map_err(|cause| failed(State::Importing, storage_problem(&path, &cause)))?
            .len();
        match unpack::inspect(&path, bytes) {
            Ok(plan) => Ok(plan),
            Err(UnpackFailure::Refused(refused)) => {
                Err(failed(State::Importing, archive_refused(refused.message)))
            }
            Err(UnpackFailure::Storage { path, error }) => {
                Err(failed(State::Importing, storage_problem(&path, &error)))
            }
        }
    })
    .await
}

/// Uses the library where a pack with this name already is, and else the first writable library.
async fn choose_destination(
    app: &App,
    plan: &Plan,
    placement: &Placement,
) -> Result<Destination, Step> {
    let wanted = placement
        .pack_folder
        .clone()
        .unwrap_or_else(|| plan.pack_folder().to_owned());
    let query = wanted.clone();
    let existing = app
        .db
        .read(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT library.folder, pack.folder FROM pack
                        JOIN library ON library.path = pack.library
                        WHERE pack.folder_name = ? COLLATE NOCASE LIMIT 1",
                    [&query],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()?)
        })
        .await?;
    if let Some((library, folder)) = existing {
        return Ok(Destination {
            library_root: PathBuf::from(library),
            existing: Some(commit::Existing { folder }),
        });
    }
    let Some(root) = first_writable(app).await? else {
        let problem = app.db.read(no_writable_problem).await?;
        return Err(failed(State::Importing, problem));
    };
    Ok(Destination {
        library_root: PathBuf::from(root),
        existing: None,
    })
}

/// Runs blocking file work on a worker thread, and stops it between entries when the row is gone or fails.
async fn watching<T: Send + 'static>(
    app: &App,
    id: i64,
    state: State,
    wake: &Signal,
    work: impl FnOnce(Arc<AtomicBool>) -> Result<T, Step> + Send + 'static,
) -> Result<T, Step> {
    let flag = Arc::new(AtomicBool::new(false));
    let inner = Arc::clone(&flag);
    let mut worker = tokio::task::spawn_blocking(move || work(inner));
    let mut error = None;
    let result = loop {
        tokio::select! {
            result = &mut worker => break result,
            () = wake.woken(), if error.is_none() => {
                match row_active(app, id, state).await {
                    Ok(true) => {}
                    Ok(false) => flag.store(true, Ordering::Relaxed),
                    Err(cause) => {
                        flag.store(true, Ordering::Relaxed);
                        error = Some(cause);
                    }
                }
            }
        }
    };
    if let Some(error) = error {
        return Err(Step::Fault(error));
    }
    match result {
        Ok(result) => result,
        Err(join) => Err(Step::Fault(error::internal(&join))),
    }
}

async fn extract(
    app: &App,
    id: i64,
    archive: &Path,
    plan: &Plan,
    library_root: &Path,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<PathBuf, Step> {
    // Only this worker reads staging, so each file change takes the lock and extraction does not hold it long.
    let files = app.files.unshared();
    let temp_dir = library_root.join("._grooverr").join(id.to_string());
    let tree = temp_dir.join("tree");
    let setup_dir = temp_dir.clone();
    let setup_tree = tree.clone();
    let setup_root = library_root.to_path_buf();
    let setup_files = files.clone();
    blocking_step(move || {
        at(
            setup_files.create_dir(&setup_dir),
            State::Importing,
            &setup_root,
        )?;
        if fs::symlink_metadata(&setup_tree).is_ok() {
            at(
                setup_files.remove_tree(&setup_tree),
                State::Importing,
                &setup_tree,
            )?;
        }
        Ok(())
    })
    .await?;
    let extract_archive = archive.to_path_buf();
    let extract_tree = tree.clone();
    let extract_plan = plan.clone();
    let extract_stop = stop.clone();
    let extract_files = files.clone();
    watching(app, id, State::Importing, wake, move |flag| {
        let mut check = move || flag.load(Ordering::Relaxed) || extract_stop.is_cancelled();
        match unpack::extract(
            &extract_files,
            &extract_archive,
            &extract_plan,
            &extract_tree,
            &mut check,
        ) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Step::Stopped),
            Err(UnpackFailure::Refused(refused)) => {
                Err(failed(State::Importing, archive_refused(refused.message)))
            }
            Err(UnpackFailure::Storage { path, error }) => {
                Err(failed(State::Importing, storage_problem(&path, &error)))
            }
        }
    })
    .await?;
    Ok(tree)
}

struct Target {
    id: i64,
    plan: Plan,
    destination: Destination,
    tree: PathBuf,
    wanted: String,
}

async fn commit(
    app: &App,
    files: &FilesLock,
    target: Target,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<Committed, Step> {
    let files = files.clone();
    let stop = stop.clone();
    let Target {
        id,
        plan,
        destination,
        tree,
        wanted,
    } = target;
    watching(app, id, State::Importing, wake, move |flag| {
        let mut check = move || flag.load(Ordering::Relaxed) || stop.is_cancelled();
        commit::tree(&files, &plan, &destination, &wanted, &tree, &mut check)
    })
    .await
}

async fn record(app: &App, id: i64, committed: &Committed, origin: &Origin) -> Result<(), Step> {
    let pack_folder = committed.pack_folder.clone();
    let song_folder = committed.song_folder.clone();
    let complete = origin.complete.unwrap_or(song_folder.is_none());
    let pack_page = origin.pack_page.clone();
    let song_page = origin
        .song_page
        .clone()
        .or_else(|| origin.pack_page.clone());
    let sync = origin.sync.clone();
    let recorded = app
        .db
        .write(&Caller::server(), move |tx, _| {
            let active = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM download WHERE id = ? AND state = ?)",
                params![id, row::name(State::Importing)],
                |row| row.get::<_, bool>(0),
            )?;
            if !active {
                return Ok(false);
            }
            let now = time::now();
            tx.execute(
                "INSERT INTO origin (pack_folder, song_folder, page_url, sync, complete, create_time)
                    VALUES (?, NULL, ?, ?, ?, ?)
                    ON CONFLICT DO UPDATE SET page_url = coalesce(page_url, excluded.page_url),
                        sync = coalesce(sync, excluded.sync),
                        complete = max(coalesce(complete, 0), coalesce(excluded.complete, 0))",
                params![&pack_folder, pack_page.as_deref(), sync.as_deref(), complete, &now],
            )?;
            if let Some(song) = song_folder.as_deref() {
                tx.execute(
                    "INSERT INTO origin (pack_folder, song_folder, page_url, sync, complete, create_time)
                        VALUES (?, ?, ?, ?, ?, ?)
                        ON CONFLICT DO UPDATE SET page_url = coalesce(page_url, excluded.page_url),
                            sync = coalesce(sync, excluded.sync),
                            complete = max(coalesce(complete, 0), coalesce(excluded.complete, 0))",
                    params![
                        &pack_folder,
                        song,
                        song_page.as_deref(),
                        sync.as_deref(),
                        false,
                        &now
                    ],
                )?;
            }
            Ok(true)
        })
        .await?;
    if recorded { Ok(()) } else { Err(Step::Stopped) }
}

async fn refresh(app: &App) -> Result<(), Step> {
    if let Err(error) = library::refresh::run(app).await {
        return Err(failed(
            State::Importing,
            unexpected(format!(
                "Grooverr could not read the library after the download: {error}."
            )),
        ));
    }
    Ok(())
}

async fn succeed(app: &App, id: i64, committed: &Committed) -> Result<(), Step> {
    let pack_folder = committed.pack_folder.clone();
    let song_folder = committed.song_folder.clone();
    let song_pack = song_folder.as_ref().map(|_| pack_folder.clone());
    let succeeded = app
        .db
        .write(&Caller::server(), move |tx, _| {
            let changed = tx.execute(
                "UPDATE download SET state = ?, update_time = ?, pack_folder = ?, song_folder = ?
                    WHERE id = ? AND state = ?",
                params![
                    row::name(State::Succeeded),
                    time::now(),
                    song_pack,
                    song_folder,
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
            Ok(true)
        })
        .await?;
    if succeeded {
        Ok(())
    } else {
        Err(Step::Stopped)
    }
}
