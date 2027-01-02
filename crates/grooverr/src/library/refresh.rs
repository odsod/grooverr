//! Reads the library: its directory says what must be in the index (ADR-0025).
//!
//! It always looks at all of it. Without changes, that is only a look at each folder.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::Arc,
};

use grooverr_core::id;
use grooverr_deadsync::{
    scan::{PackFolder, Scan, SongFolder, scan, scan_packs},
    song::{ReadError, ReadSong, SongMedia, read_all},
};
use grooverr_proto::v1::{Pack, Problem, Song, library::State, problem::Reason};
use rusqlite::{Connection, params};
use tokio::sync::mpsc;

use super::{misplaced, space};
use crate::{
    app::{self, App},
    chart, pack,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        files::{check_writable, child, relative_in},
        problems, row, time,
        work::{End, Outcome, Progress, Songs, blocking},
    },
    song::{self, Version},
};

/// Songs that are saved at once. In between, others can write.
const BATCH: usize = 500;
/// The key of the problems of the server that a refresh finds.
const PROBLEMS: &str = "refresh";

/// The library as it is now, without the content of the simfiles.
#[derive(Default)]
struct Found {
    /// Why it cannot be read.
    failure: Option<Problem>,
    /// What a person must correct, while it can be read.
    warnings: Vec<Problem>,
    writable: bool,
    packs: Vec<(pack::OnDisk, Vec<(song::OnDisk, String)>)>,
    /// Directories that are there but could not be read. The songs in them are not gone.
    unread: Vec<PathBuf>,
    /// What cannot be in the index.
    problems: Vec<Problem>,
}

/// A song to read.
struct Todo {
    song: song::OnDisk,
    folder_name: String,
    /// It was not in the library before.
    is_new: bool,
}

/// What is different on the disk.
struct Compared {
    /// The songs that are new or have changed.
    todo: Vec<Todo>,
    /// How many songs are gone.
    deleted: usize,
}

/// Brings the index up to date with the library. Only one runs at a time, and another waits for it.
///
/// It ends early when the server stops.
///
/// # Errors
///
/// If the database cannot be written, or there is a fault of ours. The library is `FAILED` then.
pub async fn run(app: &App, progress: &Progress) -> Result<Outcome, Error> {
    let _only_one = app.refreshing.lock().await;
    let done = refresh(app, progress).await;
    if done.is_err() {
        let fail = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
            let what = "Grooverr had a fault while it read the library. The log has more.";
            let problem = problems::new(Reason::UNEXPECTED, what);
            tx.execute(
                "UPDATE library SET state = ?, problems = ?",
                [row::name(State::FAILED), &problems::to_json(&[problem])?],
            )?;
            Ok(())
        };
        app.db.write(&Caller::server(), fail).await?;
    }
    let (end, songs) = done?;
    Ok(Outcome {
        end,
        songs: Some(songs),
        next: Some(time::until_night()),
    })
}

async fn refresh(app: &App, progress: &Progress) -> Result<(End, Songs), Error> {
    let server = Caller::server();
    let directory = app.config.packs_dir.clone();
    let (had_songs, requested) = app.db.write(&server, |tx, _| begin(tx)).await?;
    progress.start(requested);
    let found = {
        let directory = directory.clone();
        blocking(move || Ok(look(&directory, had_songs))).await?
    };
    let failure = found.failure.clone();
    let compared = {
        let directory = directory.clone();
        let failure = failure.clone();
        let compare = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
            let writable = found.writable;
            let warnings = found.warnings.clone();
            let compared = compare(tx, &directory, found, None)?;
            save_state(
                tx,
                failure.as_ref(),
                &warnings,
                writable,
                compared.todo.len(),
            )?;
            Ok(compared)
        };
        app.db.write(&server, compare).await?
    };
    progress.set_total(compared.todo.len());
    let mut songs = Songs {
        deleted: compared.deleted,
        ..Songs::default()
    };
    if !read_and_save(app, directory, compared.todo, progress, &mut songs).await? {
        return Ok((End::Stopped, songs));
    }
    app.db.write(&server, |tx, _| finish(tx)).await?;
    app.signals.measurement.wake();
    let end = failure.map_or(End::Done, |problem| End::Failed(vec![problem]));
    Ok((end, songs))
}

/// From here on, a client that asks for a refresh gets one more. Says if the library has songs, and if somebody asked for this
/// refresh. The older problems stay until [`save_state`], because nobody knows yet if they are gone.
fn begin(conn: &Connection) -> Result<(bool, bool), Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM library WHERE must_refresh)";
    let requested = conn.query_row(sql, [], |row| row.get(0))?;
    conn.execute(
        "INSERT INTO library (id, state) VALUES (1, ?) ON CONFLICT DO UPDATE
            SET must_refresh = 0, state = iif(refresh_time IS NULL, ?, ?)",
        [State::CREATING, State::CREATING, State::UPDATING].map(row::name),
    )?;
    let sql = "SELECT EXISTS (SELECT 1 FROM song)";
    Ok((conn.query_row(sql, [], |row| row.get(0))?, requested))
}

/// Looks at the directory. If it cannot be read, or has no songs but had some, that is a problem and not a change.
fn look(directory: &Path, had_songs: bool) -> Found {
    let writable = check_writable(directory).is_ok();
    let failed = |problem: Problem| Found {
        failure: Some(problem),
        writable,
        ..Found::default()
    };
    if let Err(error) = fs::read_dir(directory) {
        let what = format!("cannot be read: {error}");
        return failed(problems::storage_failed(
            &directory.display().to_string(),
            &what,
        ));
    }
    let scanned = scan(directory);
    let now = scanned.packs.iter().any(|pack| !pack.songs.is_empty());
    if let Some(problem) = problems::nothing_left(directory, "songs", had_songs, now) {
        return failed(problem);
    }
    Found {
        writable,
        warnings: [
            misplaced::find(directory, &scanned),
            space::problem(directory),
        ]
        .into_iter()
        .flatten()
        .collect(),
        ..on_disk(directory, scanned)
    }
}

/// Turns what the scan found into rows, and leaves out what cannot have a path of its own.
fn on_disk(directory: &Path, scanned: Scan) -> Found {
    let mut problems = Vec::new();
    let mut unread = Vec::new();
    for refused in scanned.refused {
        let folder = refused.folder.display().to_string();
        if fs::read_dir(&refused.folder).is_err_and(|error| error.kind() != ErrorKind::NotFound) {
            unread.push(refused.folder);
        }
        problems.push(problems::storage_failed(
            &folder,
            &format!("is not used by DeadSync: {}", refused.reason),
        ));
    }
    let mut packs = Vec::new();
    let mut paths = HashMap::new();
    for folder in scanned.packs {
        let PackFolder {
            mut pack,
            folder,
            banner,
            background,
            songs,
            ignored,
        } = folder;
        pack.problems = ignored
            .iter()
            .map(|ignored| {
                let folder = ignored.folder.display().to_string();
                problems::songs_ignored(&folder, &ignored.reason)
            })
            .collect();
        let name = pack.folder_name.clone().unwrap_or_default();
        let path = format!("packs/{}", id::from_name(&name));
        let Some(place) = relative_in(directory, &folder) else {
            problems.push(problems::storage_failed(
                &folder.display().to_string(),
                NO_NAME,
            ));
            continue;
        };
        if let Some(other) = paths.insert(path.clone(), folder.clone()) {
            problems.push(same_path(&folder, &other));
            continue;
        }
        let found = songs.into_iter().filter_map(|song| {
            let folder = song.folder.clone();
            let Some(found) = song_on_disk(directory, &song, &path, &name) else {
                unread.push(folder.clone());
                problems.push(problems::storage_failed(
                    &folder.display().to_string(),
                    NO_NAME,
                ));
                return None;
            };
            if let Some(other) = paths.insert(found.0.path.clone(), folder.clone()) {
                problems.push(same_path(&folder, &other));
                return None;
            }
            Some(found)
        });
        let found = found.collect();
        pack.path = Some(path);
        pack.corrected = Some(pack::originals::pack_corrected(&folder));
        let ini_time = child(&folder, "Pack.ini")
            .ok()
            .flatten()
            .and_then(|file| fs::metadata(file).ok())
            .map(|about| time::of_file(&about));
        packs.push((
            pack::OnDisk {
                pack,
                place,
                folder_time: fs::metadata(&folder)
                    .map_or_else(|_| time::now(), |about| time::of_file(&about)),
                ini_time,
                banner: banner.and_then(|file| relative_in(directory, &file)),
                background: background.and_then(|file| relative_in(directory, &file)),
                size_bytes: size_of(&folder)
                    .ok()
                    .and_then(|size| i64::try_from(size).ok()),
            },
            found,
        ));
    }
    Found {
        packs,
        unread,
        problems,
        ..Found::default()
    }
}

/// The size of all files in a folder, at any depth. A link counts as itself, because to delete it frees no more.
fn size_of(folder: &Path) -> io::Result<u64> {
    let mut size = 0;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let about = entry.metadata()?;
        size += if about.is_dir() {
            size_of(&entry.path())?
        } else {
            about.len()
        };
    }
    Ok(size)
}

const NO_NAME: &str = "cannot be read, or has a name that is not UTF-8";

fn song_on_disk(
    directory: &Path,
    song: &SongFolder,
    pack: &str,
    pack_folder: &str,
) -> Option<(song::OnDisk, String)> {
    let name = song.folder.file_name()?.to_str()?.to_owned();
    let simfile = fs::metadata(&song.simfile).ok()?;
    let folder = fs::metadata(&song.folder).ok()?;
    let pack_dir = song.folder.parent()?;
    let relative_in_pack = song.simfile.strip_prefix(pack_dir).ok()?;
    let state = pack::originals::song_state(pack_dir, relative_in_pack, &song.simfile);
    let found = song::OnDisk {
        path: format!("{pack}/songs/{}", id::from_name(&name)),
        pack_folder: pack_folder.to_owned(),
        place: relative_in(directory, &song.folder)?,
        simfile: relative_in(directory, &song.simfile)?,
        corrected: state.corrected,
        version: Version {
            simfile_size: i64::try_from(simfile.len()).ok()?,
            simfile_time: time::of_file(&simfile),
            folder_time: time::of_file(&folder),
            original: state.original,
        },
    };
    Some((found, name))
}

/// Such as two names that differ only in how an accent is saved.
fn same_path(folder: &Path, other: &Path) -> Problem {
    let what = format!(
        "gets the same path as `{}`, so only that one is used. Give one of them another name",
        other.display()
    );
    problems::storage_failed(&folder.display().to_string(), &what)
}

/// Saves all but the content of the simfiles, and gives what is left to read.
fn compare(
    conn: &Connection,
    directory: &Path,
    found: Found,
    scope: Option<&[String]>,
) -> Result<Compared, Error> {
    if scope.is_none() {
        problems::set(conn, PROBLEMS, &found.problems)?;
    }
    let mut old = HashMap::new();
    let mut sql = String::from(
        "SELECT path, simfile, simfile_size, simfile_time, folder_time, original FROM song",
    );
    if scope.is_some() {
        sql.push_str(
            " WHERE pack IN (SELECT id FROM pack WHERE path IN (SELECT value FROM json_each(?)))",
        );
    }
    let mut songs = conn.prepare(&sql)?;
    let values = scope.map(|paths| serde_json::json!(paths).to_string());
    let mut songs = songs.query(rusqlite::params_from_iter(values))?;
    while let Some(row) = songs.next()? {
        let version = Version {
            simfile_size: row.get(2)?,
            simfile_time: row.get(3)?,
            folder_time: row.get(4)?,
            original: row.get(5)?,
        };
        old.insert(
            row.get::<_, String>(0)?,
            (row.get::<_, String>(1)?, version),
        );
    }
    let mut todo = Vec::new();
    for (pack, songs) in found.packs {
        pack::insert(conn, &pack)?;
        pack::apply_origin(conn, pack.pack.folder_name.as_deref().unwrap_or_default())?;
        for (song, folder_name) in songs {
            let before = old.remove(&song.path);
            let is_new = before.is_none();
            let same = before.is_some_and(|(simfile, version)| {
                simfile == song.simfile && version == song.version
            });
            if !same {
                todo.push(Todo {
                    song,
                    folder_name,
                    is_new,
                });
            }
        }
    }
    let mut deleted = 0;
    // Those that are left are gone, but only where all could be read.
    for (path, (simfile, _)) in &old {
        let simfile = directory.join(simfile);
        let is_unread =
            found.failure.is_some() || found.unread.iter().any(|at| simfile.starts_with(at));
        if !is_unread {
            song::delete(conn, path)?;
            deleted += 1;
        }
    }
    Ok(Compared { todo, deleted })
}

fn save_state(
    conn: &Connection,
    failure: Option<&Problem>,
    warnings: &[Problem],
    writable: bool,
    pending: usize,
) -> Result<(), Error> {
    conn.execute(
        "UPDATE library SET state = iif(?1, ?2, state), problems = ?3, writable = ?4, pending_song_count = ?5",
        params![
            failure.is_some(),
            row::name(State::FAILED),
            problems::to_json(failure.map_or(warnings, std::slice::from_ref))?,
            writable,
            i64::try_from(pending).unwrap_or(i64::MAX),
        ],
    )?;
    Ok(())
}

type Read = (Todo, Result<ReadSong, ReadError>);

fn spawn_reader(
    directory: PathBuf,
    todo: Vec<Todo>,
    send: mpsc::Sender<Read>,
) -> tokio::task::JoinHandle<()> {
    tokio::task::spawn_blocking(move || {
        let simfiles = todo
            .iter()
            .map(|Todo { song, .. }| directory.join(&song.simfile))
            .collect::<Vec<_>>();
        let simfiles = simfiles.iter().map(PathBuf::as_path).collect::<Vec<_>>();
        let todo = todo
            .into_iter()
            .map(|song| std::sync::Mutex::new(Some(song)))
            .collect::<Vec<_>>();
        read_all(&simfiles, |place, read| {
            let song = todo[place]
                .lock()
                .ok()
                .and_then(|mut song| song.take())
                .expect("each is read once");
            // It fails when the server stops and nobody listens any more.
            send.blocking_send((song, read)).is_ok()
        });
    })
}

/// Says if it came to the end. If the server stops, the next start goes on with the songs that are left.
async fn read_and_save(
    app: &App,
    directory: PathBuf,
    todo: Vec<Todo>,
    progress: &Progress,
    songs: &mut Songs,
) -> Result<bool, Error> {
    // It keeps only as much in memory as two rounds of saving.
    let (send, mut receive) = mpsc::channel(BATCH);
    let reading = spawn_reader(directory.clone(), todo, send);
    loop {
        let mut batch = Vec::new();
        if receive.recv_many(&mut batch, BATCH).await == 0 {
            break;
        }
        let directory = directory.clone();
        let count = batch.len();
        let new = batch.iter().filter(|(todo, _)| todo.is_new).count();
        let save = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
            save(tx, &directory, batch)?;
            let sql = "UPDATE library SET pending_song_count = pending_song_count - ?";
            tx.execute(sql, [i64::try_from(count).unwrap_or(i64::MAX)])?;
            Ok(())
        };
        app.db.write(&Caller::server(), save).await?;
        songs.new += new;
        songs.changed += count - new;
        progress.add(count);
        if app.signals.stop.is_cancelled() {
            return Ok(false);
        }
    }
    reading.await.map_err(|error| error::internal(&error))?;
    Ok(true)
}

fn save(conn: &Connection, directory: &Path, batch: Vec<Read>) -> Result<(), Error> {
    let mut packs = HashSet::new();
    for (todo, read) in batch {
        let (found, folder_name) = (todo.song, todo.folder_name);
        let simfile = directory.join(&found.simfile);
        let read = read.unwrap_or_else(|error| ReadSong {
            song: Song {
                problems: vec![Problem {
                    file: Some(simfile.display().to_string()),
                    ..problems::new(Reason::INVALID_FILE, format!("{error}."))
                }],
                ..Song::default()
            },
            charts: Vec::new(),
            media: SongMedia::default(),
        });
        let song = Song {
            folder_name: Some(folder_name),
            ..read.song
        };
        let id = song::insert(conn, directory, &found, &song, &read.media)?;
        chart::insert(conn, id, &read.charts)?;
        song::write_text(conn, id)?;
        packs.insert(found.pack_folder);
    }
    for pack in &packs {
        pack::apply_origin(conn, pack)?;
    }
    Ok(())
}

/// Songs by their path, with the offset and if they are corrected.
type OldSongs = HashMap<String, (Option<f64>, bool)>;

/// The file of its banner. Its address is the same for each image.
const BANNER_FILE: &str = "SELECT banner FROM pack WHERE path = ?";

/// Reads only some packs again, after a correction, and writes the activity of the change.
pub(crate) async fn reload_packs(
    app: &App,
    paths: Vec<String>,
    caller: &Caller,
) -> Result<Vec<Pack>, Error> {
    let paths = Arc::new(paths);
    let wanted = Arc::clone(&paths);
    let directory = app.config.packs_dir.clone();
    let root = directory.clone();
    let (pack_dirs, before) = app
        .db
        .read(move |conn| {
            let mut places = BTreeSet::new();
            let mut before = Vec::with_capacity(wanted.len());
            for path in wanted.iter() {
                before.push((
                    pack::get(conn, path)?,
                    conn.query_row(BANNER_FILE, [path], |row| row.get::<_, Option<String>>(0))?,
                    before_change(conn, path, &mut places)?,
                ));
            }
            let pack_dirs = places
                .iter()
                .map(|place| root.join(place))
                .filter(|directory| directory.is_dir())
                .collect::<Vec<_>>();
            Ok((pack_dirs, before))
        })
        .await?;
    let mut found = {
        let directory = directory.clone();
        blocking(move || Ok(on_disk(&directory, scan_packs(&directory, &pack_dirs)))).await?
    };
    // Only a look at the whole library finds the songs that are too deep, and a correction moves none.
    for (found, _) in &mut found.packs {
        let old = before.iter().find(|(old, ..)| old.path == found.pack.path);
        if let Some((old, ..)) = old {
            found.pack.problems.clone_from(&old.problems);
        }
    }
    let wanted = Arc::clone(&paths);
    let root = directory.clone();
    let compare =
        move |tx: &rusqlite::Transaction<'_>, _: &mut _| compare(tx, &root, found, Some(&wanted));
    let compared = app.db.write(&Caller::server(), compare).await?;
    let batch = read_batch(directory.clone(), compared.todo).await?;
    let packs = app
        .db
        .write(caller, move |tx, changes| {
            if !batch.is_empty() {
                save(tx, &directory, batch)?;
            }
            app::settle(tx)?;
            let packs = pack::get_all(tx, &paths)?;
            for (new, (old, old_banner, old_songs)) in packs.iter().zip(&before) {
                record_pack_changes(changes, tx, new, old, old_banner.as_deref(), old_songs)?;
            }
            Ok(packs)
        })
        .await?;
    app.signals.measurement.wake();
    Ok(packs)
}

/// The songs of a pack as they are. Adds its folders to `places`: two folders can be one pack, if their names differ only in
/// capitals.
fn before_change(
    conn: &Connection,
    path: &str,
    places: &mut BTreeSet<String>,
) -> Result<OldSongs, Error> {
    let place = "SELECT place FROM pack WHERE path = ?";
    places.insert(conn.query_row(place, [path], |row| row.get(0))?);
    let mut songs = conn.prepare_cached(
        "SELECT path, place, offset_seconds, corrected FROM song
            WHERE pack = (SELECT id FROM pack WHERE path = ?)",
    )?;
    let mut songs = songs.query([path])?;
    let mut old_songs = HashMap::new();
    while let Some(song) = songs.next()? {
        let place = song.get::<_, String>("place")?;
        let pack = Path::new(&place).parent().and_then(Path::to_str);
        places.extend(pack.map(ToOwned::to_owned));
        old_songs.insert(
            song.get("path")?,
            (song.get("offset_seconds")?, song.get("corrected")?),
        );
    }
    Ok(old_songs)
}

async fn read_batch(directory: PathBuf, todo: Vec<Todo>) -> Result<Vec<Read>, Error> {
    blocking(move || {
        let files = todo
            .iter()
            .map(|Todo { song, .. }| directory.join(&song.simfile))
            .collect::<Vec<_>>();
        let files = files.iter().map(PathBuf::as_path).collect::<Vec<_>>();
        let found = std::sync::Mutex::new((
            todo.into_iter().map(Some).collect::<Vec<_>>(),
            Vec::with_capacity(files.len()),
        ));
        read_all(&files, |place, read| {
            let mut found = found.lock().expect("reading songs");
            let song = found.0[place].take().expect("each is read once");
            found.1.push((song, read));
            true
        });
        Ok(found.into_inner().expect("reading songs").1)
    })
    .await
}

fn record_pack_changes(
    changes: &mut Changes,
    tx: &Connection,
    new: &Pack,
    old: &Pack,
    old_banner: Option<&str>,
    old_songs: &OldSongs,
) -> Result<(), Error> {
    let pack_path = new.path.as_deref().unwrap_or_default();
    let mut fields = Vec::new();
    if old.display_name != new.display_name {
        fields.push("display_name");
    }
    if old.series_display_name != new.series_display_name {
        fields.push("series_display_name");
    }
    if old.sort_title != new.sort_title {
        fields.push("sort_title");
    }
    if old.year != new.year {
        fields.push("year");
    }
    let banner = tx.query_row(BANNER_FILE, [pack_path], |row| {
        row.get::<_, Option<String>>(0)
    })?;
    if old_banner != banner.as_deref() {
        fields.push("banner_url");
    }
    if old.sync != new.sync {
        fields.push("sync");
    }
    if old.corrected != new.corrected {
        fields.push("corrected");
    }
    if !fields.is_empty() {
        changes.update(
            pack_path,
            new.display_name.as_deref().unwrap_or_default(),
            fields.into_iter().map(ToOwned::to_owned).collect(),
        );
    }
    let mut songs = tx.prepare(
        "SELECT path, display_name, offset_seconds, corrected FROM song
            WHERE pack = (SELECT id FROM pack WHERE path = ?) ORDER BY path",
    )?;
    let songs = songs.query_map([pack_path], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<f64>>(2)?,
            row.get::<_, bool>(3)?,
        ))
    })?;
    for song in songs {
        let (path, display_name, offset, corrected) = song?;
        let Some((old_offset, old_corrected)) = old_songs.get(&path) else {
            continue;
        };
        let mut fields = Vec::new();
        if old_offset != &offset {
            fields.push("offset_seconds");
        }
        if old_corrected != &corrected {
            fields.push("corrected");
        }
        if !fields.is_empty() {
            changes.update(
                &path,
                display_name.as_deref().unwrap_or_default(),
                fields.into_iter().map(ToOwned::to_owned).collect(),
            );
        }
    }
    Ok(())
}

fn finish(conn: &Connection) -> Result<(), Error> {
    app::settle(conn)?;
    conn.execute(
        "UPDATE library SET state = ?, refresh_time = ? WHERE state <> ?",
        [
            row::name(State::ACTIVE),
            &time::now(),
            row::name(State::FAILED),
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        library,
        server::{database::Db, schema::Schema},
    };

    #[tokio::test]
    async fn nobody_knows_if_the_library_is_writable_before_the_first_look() {
        let data = tempfile::tempdir().unwrap();
        let db = Db::open(data.path(), Arc::new(Schema::load().unwrap())).unwrap();
        let directory = data.path().to_owned();
        let check = move |tx: &rusqlite::Transaction<'_>, _: &mut Changes| {
            begin(tx)?;
            assert_eq!(library::get(tx, &directory)?.writable, None);
            let found = look(&directory, false);
            save_state(tx, found.failure.as_ref(), &[], found.writable, 0)?;
            assert_eq!(library::get(tx, &directory)?.writable, Some(true));
            Ok(())
        };
        db.write(&Caller::server(), check).await.unwrap();
    }

    #[tokio::test]
    async fn a_problem_stays_until_the_next_look() {
        let data = tempfile::tempdir().unwrap();
        let db = Db::open(data.path(), Arc::new(Schema::load().unwrap())).unwrap();
        let check = |tx: &rusqlite::Transaction<'_>, _: &mut Changes| {
            // What the health issues read.
            let problems = || tx.query_row("SELECT * FROM library", [], row::problems);
            let wrong = problems::new(Reason::WRONG_DIRECTORY, "It is too high.");
            let gone = problems::storage_failed("/packs", "is empty");
            let warnings = [
                wrong,
                space::low("/packs", 1_000_000_000, 100_000_000_000).unwrap(),
            ];
            for (failure, expected) in [
                (None, &warnings[..]),
                (Some(&gone), std::slice::from_ref(&gone)),
            ] {
                begin(tx)?;
                save_state(tx, failure, &warnings, true, 0)?;
                finish(tx)?;
                begin(tx)?;
                assert_eq!(problems()?, expected);
            }
            save_state(tx, None, &[], true, 0)?;
            assert_eq!(problems()?, []);
            Ok(())
        };
        db.write(&Caller::server(), check).await.unwrap();
    }
}
