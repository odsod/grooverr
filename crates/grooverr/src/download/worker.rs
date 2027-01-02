//! The worker that does the downloads, one after the other: it gets the archive, looks if it is safe, unpacks it where nobody
//! looks, and moves its songs to their place.
//!
//! A stop in the middle is no harm. The next start does the same download again, and what is in its place already stays.

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use grooverr_proto::v1::{
    Problem, Release,
    download::{Content, State},
    problem::Reason,
    release::Type,
    song_folder::State as FolderState,
};
use grooverr_sites::Failure;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use tokio_util::sync::CancellationToken;

use super::{
    clean::clean,
    commit::{Committed, Destination, commit},
    link, staging, uploads,
};
use crate::{
    app::App,
    library,
    pack::originals::plan_convert_new,
    publication, release,
    server::{
        caller::Caller,
        database::Changes,
        error::Error,
        files::{NotWritable, check_writable},
        problems, row, time, unpack,
        work::{Progress, blocking},
    },
    site::{self, FetchError},
    song_folder,
};

/// A download that is at work.
struct Claimed {
    id: i64,
    content: Content,
    /// Of an upload: the name of its file in [`uploads`].
    source_file: Option<String>,
    /// Not set if it is gone.
    song_folder: Option<String>,
}

/// What is known about the archive, and not in it.
#[derive(Default)]
struct Origin {
    pack_page_url: Option<String>,
    song_page_url: Option<String>,
    /// If the release is a pack or a song. None for a link or upload, where the archive decides.
    is_complete: Option<bool>,
    /// The name of the pack release, also for a song of it.
    pack_name: Option<String>,
    /// The path of the pack release, also for a song of it.
    pack_release: Option<String>,
}

impl From<&Release> for Origin {
    fn from(release: &Release) -> Self {
        let kind = release.r#type.and_then(|kind| kind.as_known());
        let is_pack = kind == Some(Type::PACK);
        let is_song = kind == Some(Type::SONG);
        Self {
            pack_page_url: is_pack.then(|| release.page_url.clone()).flatten(),
            song_page_url: is_song.then(|| release.page_url.clone()).flatten(),
            is_complete: is_pack.then_some(true).or(is_song.then_some(false)),
            pack_name: None,
            pack_release: None,
        }
    }
}

/// Why a download does not go on.
pub(super) enum Halt {
    /// The server stops, or somebody deleted the download.
    Stopped,
    /// Something that a person can do something about.
    Failed(Box<Problem>),
    /// A fault of ours.
    Fault(Error),
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        Self::Fault(error)
    }
}

impl From<unpack::Failure> for Halt {
    fn from(failure: unpack::Failure) -> Self {
        failed(failure.problem())
    }
}

impl From<FetchError> for Halt {
    fn from(error: FetchError) -> Self {
        match error {
            FetchError::NotFound => failed(site::problem(&Failure::NotFound)),
            FetchError::Site(problem) => Self::Failed(problem),
            FetchError::Fault(error) => Self::Fault(error),
        }
    }
}

pub(super) fn failed(problem: Problem) -> Halt {
    Halt::Failed(Box::new(problem))
}

/// A download cannot go on, also if it is no fault.
pub(super) fn not_writable(why: NotWritable) -> Halt {
    let directory = match why {
        NotWritable::Fault(problem) => return Halt::Failed(problem),
        NotWritable::ReadOnly(directory) => directory,
    };
    let what = "is read-only now, so nothing can be downloaded to it";
    failed(problems::storage_failed(
        &directory.display().to_string(),
        what,
    ))
}

fn cannot_use(path: &Path, error: &io::Error) -> Halt {
    let what = format!("cannot be used: {error}");
    failed(problems::storage_failed(&path.display().to_string(), &what))
}

/// What came of a file or folder, or that it cannot be used.
pub(super) fn at<T>(result: io::Result<T>, path: &Path) -> Result<T, Halt> {
    result.map_err(|error| cannot_use(path, &error))
}

/// If no row changed, somebody deleted the download.
pub(super) fn if_changed(rows: usize) -> Result<(), Halt> {
    if rows > 0 { Ok(()) } else { Err(Halt::Stopped) }
}

fn check(app: &App) -> Result<(), Halt> {
    if app.signals.stop.is_cancelled() {
        return Err(Halt::Stopped);
    }
    Ok(())
}

/// Does all downloads that wait.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn run(app: &App) -> Result<Option<Duration>, Error> {
    app.db.write(&Caller::server(), reset).await?;
    clean(app, false).await?;
    while !app.signals.stop.is_cancelled() {
        let Some(claimed) = app.db.write(&Caller::server(), claim).await? else {
            break;
        };
        let id = claimed.id;
        let problem = match work(app, claimed).await {
            Ok(()) | Err(Halt::Stopped) => None,
            Err(Halt::Failed(problem)) => Some(*problem),
            Err(Halt::Fault(error)) => {
                tracing::error!(download = id, %error, "a download had a fault");
                let what = "Grooverr had a fault while it did the download. The log has more.";
                Some(problems::new(Reason::UNEXPECTED, what))
            }
        };
        if let Some(problem) = problem {
            fail(app, id, problem).await?;
        }
        clean(app, false).await?;
    }
    Ok(None)
}

/// A stop left these. They start again from the beginning.
fn reset(tx: &Transaction<'_>, _: &mut Changes) -> Result<(), Error> {
    let sql = "UPDATE download SET state = 'PENDING', update_time = ? WHERE state IN ('DOWNLOADING', 'IMPORTING')";
    tx.execute(sql, [time::now()])?;
    Ok(())
}

/// Takes the oldest one that waits.
fn claim(tx: &Transaction<'_>, _: &mut Changes) -> Result<Option<Claimed>, Error> {
    let sql = format!(
        "{} WHERE state = 'PENDING' ORDER BY id LIMIT 1",
        super::select()
    );
    let claimed = tx.query_row(&sql, [], |row| {
        Ok(Claimed {
            id: row.get("id")?,
            content: super::from_row(row)?
                .content
                .expect("a download has its content"),
            source_file: row.get("source_file")?,
            song_folder: row.get("destination")?,
        })
    });
    let Some(claimed) = claimed.optional()? else {
        return Ok(None);
    };
    // The file of an upload is here already.
    let is_upload = matches!(claimed.content, Content::FileName(_));
    let (state, bytes) = if is_upload {
        (State::IMPORTING, None)
    } else {
        (State::DOWNLOADING, Some(0))
    };
    // Another try of a link can give another file.
    let sql = "UPDATE download SET state = ?, downloaded_bytes = ?, size_bytes = iif(type = 'LINK', NULL, size_bytes),
            update_time = ?
        WHERE id = ?";
    tx.execute(
        sql,
        params![row::name(state), bytes, time::now(), claimed.id],
    )?;
    Ok(Some(claimed))
}

async fn fail(app: &App, id: i64, problem: Problem) -> Result<(), Error> {
    let save = move |tx: &Transaction<'_>, _: &mut _| {
        let sql =
            "UPDATE download SET state = 'FAILED', problems = ?, update_time = ? WHERE id = ?";
        tx.execute(
            sql,
            params![problems::to_json(&[problem])?, time::now(), id],
        )?;
        Ok(())
    };
    app.db.write(&Caller::server(), save).await
}

async fn work(app: &App, claimed: Claimed) -> Result<(), Halt> {
    let mut destination = destination_of(app, &claimed).await?;
    let song_folder = destination.song_folder.clone();
    // Before that, nobody knows if the pack is there already.
    let wanted = song_folder.clone();
    let found = app.db.read(move |conn| song_folder::get(conn, &wanted));
    if found.await?.state == Some(FolderState::INITIALIZING.into()) {
        library::refresh::run(app, &song_folder, &Progress::default()).await?;
    }
    check(app)?;
    let id = claimed.id;
    let (archive, mut origin) = get_archive(app, claimed, &destination.directory).await?;
    check(app)?;
    let plan = {
        let archive = archive.clone();
        let pack_name = origin.pack_name.clone();
        blocking(move || Ok(unpack::inspect(&archive, pack_name.as_deref()))).await??
    };
    let is_pack_release = origin.pack_release.is_some() && origin.is_complete == Some(true);
    origin.is_complete = Some(origin.is_complete.unwrap_or(plan.has_pack_folder()));
    let release = origin.pack_release.clone();
    destination.pack = known_pack(app, &song_folder, &plan.pack_folder, release).await?;
    if is_pack_release && let Some((pack, _)) = destination.pack.clone() {
        must_be_same_copy(app, pack, plan.songs.clone()).await?;
    }
    let tree = staging(&destination.directory)
        .join(id.to_string())
        .join("tree");
    // Nobody else changes what is in this folder, and it takes minutes. So it does not take the lock.
    let files = app.files.unshared();
    let videos_kept = app.db.read(library::choice).await?.videos_kept;
    let (plan, tree) = work_while_active(app, id, move |stop| {
        if tree.exists() {
            at(files.remove_tree(&tree), &tree)?;
        }
        if !unpack::extract(&files, &archive, &plan, &tree, stop)? {
            return Err(Halt::Stopped);
        }
        let converted = plan_convert_new(&tree, &plan.songs).map_err(|error| {
            let what = format!("The game can play no song of the archive: {error}.");
            failed(problems::new(Reason::ARCHIVE_REFUSED, what))
        })?;
        converted.apply(&files)?;
        if !videos_kept {
            let songs = plan.songs.iter().map(|song| tree.join(song));
            at(
                library::videos::delete_new(&files, &songs.collect::<Vec<_>>()),
                &tree,
            )?;
        }
        Ok((plan, tree))
    })
    .await?;
    let files = app.files.lock().await;
    // Their order can have changed while it unpacked.
    destination.series_texts = app.db.read(crate::pack::series_texts).await?;
    let committed = {
        let (files, destination) = (files.clone(), destination.clone());
        work_while_active(app, id, move |stop| {
            commit(&files, &plan, &destination, &tree, stop)
        })
        .await?
    };
    // A stop before this is no harm: the next start finds the songs in their place, and records where they are from.
    record(app, &committed, origin).await?;
    drop(files);
    library::refresh::run(app, &song_folder, &Progress::default()).await?;
    check(app)?;
    must_be_in_library(app, &destination, &committed).await?;
    succeed(app, id, committed).await
}

/// Waits for something, until the server stops or somebody deletes the download.
pub(super) async fn while_active<T>(
    app: &App,
    id: i64,
    answer: impl Future<Output = T>,
) -> Result<T, Halt> {
    tokio::pin!(answer);
    loop {
        tokio::select! {
            () = app.signals.stop.cancelled() => return Err(Halt::Stopped),
            answer = &mut answer => return Ok(answer),
            () = app.signals.downloads.woken() => if_active(app, id).await?,
        }
    }
}

/// The same for slow work with files. It is told to stop, and must end before anything else uses its files.
async fn work_while_active<T: Send + 'static>(
    app: &App,
    id: i64,
    work: impl FnOnce(&CancellationToken) -> Result<T, Halt> + Send + 'static,
) -> Result<T, Halt> {
    let stop = CancellationToken::new();
    let told = stop.clone();
    let done = blocking(move || Ok(work(&told)));
    tokio::pin!(done);
    match while_active(app, id, &mut done).await {
        Ok(done) => done?,
        Err(halt) => {
            stop.cancel();
            // It can be done already, and then its songs are in their place.
            done.await?.or(Err(halt))
        }
    }
}

/// If nobody has deleted the download.
async fn if_active(app: &App, id: i64) -> Result<(), Halt> {
    let sql = "SELECT EXISTS (SELECT 1 FROM download WHERE id = ?)";
    let read = move |conn: &Connection| Ok(conn.query_row(sql, [id], |row| row.get(0))?);
    let is_there: bool = app.db.read(read).await?;
    if is_there { Ok(()) } else { Err(Halt::Stopped) }
}

async fn get_archive(
    app: &App,
    claimed: Claimed,
    directory: &Path,
) -> Result<(PathBuf, Origin), Halt> {
    let id = claimed.id;
    let (archive, origin) = match claimed.content {
        Content::FileName(_) => {
            let name = claimed.source_file.unwrap_or_default();
            return Ok((uploaded(directory, name).await?, Origin::default()));
        }
        Content::Url(url) => {
            let archive = link::from_url(app, id, &url, directory).await?;
            let origin = Origin {
                pack_page_url: Some(url.clone()),
                song_page_url: Some(url),
                ..Origin::default()
            };
            (archive, origin)
        }
        Content::Release(path) => {
            let release = release::fetch(app, &path).await?;
            let mut origin = Origin::from(&release);
            match release.r#type.and_then(|kind| kind.as_known()) {
                Some(Type::PACK) => {
                    origin.pack_release.clone_from(&release.path);
                    origin.pack_name = Some(release.display_name.clone().ok_or_else(|| {
                        failed(problems::new(
                            Reason::SITE_CHANGED,
                            format!("The pack release `{path}` has no name."),
                        ))
                    })?);
                }
                Some(Type::SONG) => {
                    if let Some(pack_path) = release.pack_release.as_deref() {
                        let pack = release::fetch(app, pack_path).await?;
                        origin.pack_page_url = pack.page_url;
                        origin.pack_release = pack.path;
                        origin.pack_name = Some(pack.display_name.ok_or_else(|| {
                            failed(problems::new(
                                Reason::SITE_CHANGED,
                                format!("The pack release `{pack_path}` has no name."),
                            ))
                        })?);
                    }
                }
                _ => {}
            }
            (
                link::from_release(app, id, &path, release, directory).await?,
                origin,
            )
        }
    };
    let save = move |tx: &Transaction<'_>, _: &mut _| {
        let sql = "UPDATE download SET state = 'IMPORTING', update_time = ? WHERE id = ?";
        Ok(tx.execute(sql, params![time::now(), id])?)
    };
    if_changed(app.db.write(&Caller::server(), save).await?)?;
    Ok((archive, origin))
}

async fn uploaded(directory: &Path, name: String) -> Result<PathBuf, Halt> {
    let file = uploads(directory).join(&name);
    let found = file.clone();
    if blocking(move || Ok(found.is_file())).await? {
        return Ok(file);
    }
    let what = "does not have the uploaded file any more. Upload it again";
    let directory = directory.display().to_string();
    Err(failed(problems::storage_failed(&directory, what)))
}

/// The song folder that the download has. If that is gone, such as before another try, the first one that is not read-only.
async fn destination_of(app: &App, claimed: &Claimed) -> Result<Destination, Halt> {
    let (id, chosen) = (claimed.id, claimed.song_folder.clone());
    let find = move |tx: &Transaction<'_>, _: &mut _| {
        if let Some(path) = chosen {
            let directory = song_folder::directory_of(tx, &path)?;
            return Ok(Some((path, directory)));
        }
        let all = song_folder::directories(tx)?;
        let Ok((path, directory)) = song_folder::default_of(all, "song_folder") else {
            return Ok(None);
        };
        let sql = "UPDATE download SET destination = ? WHERE id = ?";
        tx.execute(sql, params![path, id])?;
        Ok(Some((path, directory)))
    };
    let found = app.db.write(&Caller::server(), find).await?;
    let (song_folder, directory) = found.ok_or_else(|| {
        let what = "There is no song folder that it can go to. Add one, and try again.";
        failed(problems::new(Reason::UNEXPECTED, what))
    })?;
    check_writable(&directory).map_err(not_writable)?;
    Ok(Destination {
        song_folder,
        directory,
        pack: None,
        series_texts: HashMap::new(),
    })
}

/// The path and the place of the pack, if the song folder has it already. The catalogue knows a pack also under another name of its
/// folder.
async fn known_pack(
    app: &App,
    song_folder: &str,
    pack_folder: &str,
    pack_release: Option<String>,
) -> Result<Option<(String, String)>, Error> {
    let (song_folder, name) = (song_folder.to_owned(), pack_folder.to_owned());
    let find = move |conn: &Connection| {
        let of_release = match &pack_release {
            Some(release) => publication::pack_of(conn, release)?,
            None => None,
        };
        let sql = "SELECT path, place FROM pack WHERE song_folder = ?1 AND (folder_name = ?2 COLLATE NOCASE OR path = ?3)
            ORDER BY folder_name = ?2 COLLATE NOCASE DESC LIMIT 1";
        let pack = conn.query_row(sql, params![song_folder, name, of_release], |row| {
            Ok((row.get(0)?, row.get(1)?))
        });
        Ok(pack.optional()?)
    };
    app.db.read(find).await
}

/// Two copies of a pack can have other folder names for one song, and then the pack would have it twice (ADR-0037).
async fn must_be_same_copy(app: &App, pack: String, songs: Vec<String>) -> Result<(), Halt> {
    let read = move |conn: &Connection| {
        let sql = "SELECT song.folder_name FROM song JOIN pack ON pack.id = song.pack WHERE pack.path = ? ORDER BY song.folder_name";
        let mut statement = conn.prepare(sql)?;
        let names = statement.query_map([pack], |row| row.get::<_, String>(0))?;
        Ok(names.collect::<Result<Vec<_>, _>>()?)
    };
    let own = app.db.read(read).await?;
    let is_new = |name: &&String| !songs.iter().any(|song| song.eq_ignore_ascii_case(name));
    let others = own.iter().filter(is_new).collect::<Vec<_>>();
    let Some(first) = others.first() else {
        return Ok(());
    };
    Err(failed(problems::new(
        Reason::ARCHIVE_REFUSED,
        format!(
            "The library has another copy of this pack: {} of its {} songs are not in this download, such as `{first}`. To get this copy, delete the pack first.",
            others.len(),
            own.len(),
        ),
    )))
}

/// Saves where the pack and its song are from, also if somebody deleted the download now: the songs are there.
async fn record(app: &App, committed: &Committed, origin: Origin) -> Result<(), Error> {
    let Committed { pack, song } = committed.clone();
    let save = move |tx: &Transaction<'_>, _: &mut _| {
        let is_complete = origin.is_complete.unwrap_or(false);
        let sql = "INSERT INTO origin (pack_folder, song_folder, page_url, complete, create_time, release)
            VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT DO UPDATE SET page_url = coalesce(page_url, excluded.page_url),
                complete = max(coalesce(complete, 0), excluded.complete),
                release = CASE WHEN excluded.complete THEN coalesce(excluded.release, release) ELSE coalesce(release, excluded.release) END";
        let mut insert = tx.prepare_cached(sql)?;
        let now = time::now();
        insert.execute(params![
            pack,
            None::<&str>,
            origin.pack_page_url,
            is_complete,
            now,
            origin.pack_release,
        ])?;
        if let Some(song) = song {
            insert.execute(params![
                pack,
                song,
                origin.song_page_url,
                false,
                now,
                None::<&str>,
            ])?;
        }
        Ok(())
    };
    app.db.write(&Caller::server(), save).await
}

/// The folder can be there from before, with files that DeadSync cannot use.
async fn must_be_in_library(
    app: &App,
    destination: &Destination,
    committed: &Committed,
) -> Result<(), Halt> {
    let Committed { pack, song } = committed.clone();
    let song_folder = destination.song_folder.clone();
    let find = move |conn: &Connection| {
        let sql = "SELECT EXISTS (SELECT 1 FROM song JOIN pack ON pack.id = song.pack
            WHERE pack.song_folder = ?3 AND pack_folder = ?1 COLLATE NOCASE
            AND (?2 IS NULL OR song.folder_name = ?2 COLLATE NOCASE) AND (simfile LIKE '%.sm' OR simfile LIKE '%.ssc'))";
        Ok(conn.query_row(sql, params![pack, song, song_folder], |row| row.get(0))?)
    };
    if app.db.read(find).await? {
        return Ok(());
    }
    let mut folder = destination.directory.join(&committed.pack);
    folder.extend(&committed.song);
    let what =
        "was there before, and DeadSync can use no song in it. Delete the folder, and try again";
    Err(failed(problems::storage_failed(
        &folder.display().to_string(),
        what,
    )))
}

async fn succeed(app: &App, id: i64, committed: Committed) -> Result<(), Halt> {
    let save = move |tx: &Transaction<'_>, _: &mut _| {
        let Committed { pack, song } = committed;
        let song_pack = song.as_ref().map(|_| &pack);
        let sql = "UPDATE download SET state = 'SUCCEEDED', update_time = ?, pack_folder = ?, song_folder = ? WHERE id = ?";
        let changed = tx.execute(sql, params![time::now(), song_pack, song, id])?;
        if changed > 0 {
            let sql = "INSERT OR IGNORE INTO download_pack (download, pack_folder) VALUES (?, ?)";
            tx.execute(sql, params![id, pack])?;
        }
        Ok(changed)
    };
    if_changed(app.db.write(&Caller::server(), save).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_release_of_a_pack_is_complete() {
        for (kind, expected) in [(Type::PACK, Some(true)), (Type::SONG, Some(false))] {
            let release = Release {
                r#type: Some(kind.into()),
                ..Release::default()
            };
            assert_eq!(Origin::from(&release).is_complete, expected);
        }
    }

    #[test]
    fn a_song_keeps_its_page_off_the_pack() {
        let song = Release {
            r#type: Some(Type::SONG.into()),
            page_url: Some("song-page".to_owned()),
            ..Release::default()
        };
        let origin = Origin::from(&song);
        assert_eq!(origin.pack_page_url, None);
        assert_eq!(origin.song_page_url.as_deref(), Some("song-page"));
        let pack = Release {
            r#type: Some(Type::PACK.into()),
            page_url: Some("pack-page".to_owned()),
            ..Release::default()
        };
        let origin = Origin::from(&pack);
        assert_eq!(origin.pack_page_url.as_deref(), Some("pack-page"));
        assert_eq!(origin.song_page_url, None);
    }
}
