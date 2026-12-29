//! Reads the folders: the directories say what must be in the index (ADR-0025).
//!
//! It always looks at all of them, because two folders can have the same pack. Without changes, that is only a look at
//! each directory.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use grooverr_core::id;
use grooverr_deadsync::{
    scan::{Count, PackFolder, Scan, SongFolder, scan, scan_packs},
    song::{ReadError, ReadSong, SongMedia, read_all},
};
use grooverr_proto::v1::{Pack, Problem, Song, folder::State, problem::Reason};
use rusqlite::{Connection, params};
use rustix::fs::{Access, access};
use tokio::sync::mpsc;

use crate::{
    app::{self, App},
    chart, pack,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        files::{child, relative_in},
        problems, row, time,
        work::blocking,
    },
    song::{self, Version},
};

/// Songs that are saved at once. In between, others can write.
const BATCH: usize = 500;
/// The key of the problems of the server that a refresh finds.
const PROBLEMS: &str = "refresh";

/// A folder as the last refresh left it.
struct Known {
    path: String,
    directory: String,
    has_songs: bool,
}

/// A folder as it is now.
struct Looked {
    path: String,
    directory: PathBuf,
    /// Why it cannot be read.
    problem: Option<Problem>,
    writable: bool,
    count: Count,
}

/// All that is in the folders, without the content of the simfiles.
struct Found {
    folders: Vec<Looked>,
    packs: Vec<(pack::OnDisk, Vec<(song::OnDisk, String)>)>,
    /// Directories that are there but could not be read. The songs in them are not gone.
    unread: Vec<PathBuf>,
    /// What cannot be in the index.
    problems: Vec<Problem>,
}

/// A song to read, with the name of its folder.
type Todo = (song::OnDisk, String);

/// Brings the index up to date with all folders. Only one runs at a time, and another waits for it.
///
/// It ends early, and without an error, when the server stops.
///
/// # Errors
///
/// If the database cannot be written, or there is a fault of ours. The folders are `FAILED` then.
pub async fn run(app: &App) -> Result<(), Error> {
    let _only_one = app.refreshing.lock().await;
    let done = refresh(app).await;
    if done.is_err() {
        let fail = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
            let what = "Grooverr had a fault while it read the folders. The log has more.";
            let problem = problems::new(Reason::UNEXPECTED, what);
            tx.execute(
                "UPDATE folder_state SET state = ?, problems = ?",
                [row::name(State::FAILED), &problems::to_json(&[problem])?],
            )?;
            Ok(())
        };
        app.db.write(&Caller::server(), fail).await?;
    }
    done
}

async fn refresh(app: &App) -> Result<(), Error> {
    let server = Caller::server();
    let known = app.db.write(&server, |tx, _| begin(tx)).await?;
    let found = blocking(move || Ok(look(known))).await?;
    let compared = app.db.write(&server, move |tx, _| compare(tx, found, None));
    let todo = compared.await?;
    if !read_and_save(app, todo).await? {
        return Ok(());
    }
    app.db.write(&server, |tx, _| finish(tx)).await?;
    Ok(())
}

/// All folders, in the order in which the scan reads them.
const FOLDERS: &str = "SELECT path, directory, EXISTS (SELECT 1 FROM song WHERE song.folder = folder.path) FROM folder
    ORDER BY create_time, path";

/// From here on, a client that asks for a refresh gets one more.
fn begin(conn: &Connection) -> Result<Vec<Known>, Error> {
    conn.execute(
        "INSERT INTO folder_state (folder, state) SELECT path, ? FROM folder WHERE TRUE ON CONFLICT (folder) DO UPDATE
            SET must_refresh = 0, problems = '[]', state = iif(refresh_time IS NULL, ?, ?)",
        [State::CREATING, State::CREATING, State::UPDATING].map(row::name),
    )?;
    let mut known = conn.prepare(FOLDERS)?;
    let known = known.query_map([], |row| {
        Ok(Known {
            path: row.get(0)?,
            directory: row.get(1)?,
            has_songs: row.get(2)?,
        })
    })?;
    Ok(known.collect::<Result<_, _>>()?)
}

/// Looks at the directories. A folder that cannot be read, or is empty but had songs, is a problem and not a change: a
/// disk that is not mounted looks the same.
fn look(known: Vec<Known>) -> Found {
    let mut folders = Vec::new();
    let mut healthy = Vec::new();
    for known in known {
        let directory = PathBuf::from(&known.directory);
        let first = fs::read_dir(&directory).map(|mut entries| entries.next());
        let problem = match first {
            Err(error) => Some(problems::storage_failed(
                &known.directory,
                &format!("cannot be read: {error}"),
            )),
            Ok(None) if known.has_songs => Some(problems::storage_failed(
                &known.directory,
                "is empty, but had songs before",
            )),
            Ok(_) => None,
        };
        if problem.is_none() {
            healthy.push((directory.clone(), known.has_songs));
        }
        folders.push(Looked {
            writable: access(&known.directory, Access::WRITE_OK).is_ok(),
            path: known.path,
            directory,
            problem,
            count: Count { packs: 0, songs: 0 },
        });
    }
    let directories = healthy
        .iter()
        .map(|(directory, _)| directory.clone())
        .collect::<Vec<_>>();
    let scanned = scan(&directories);
    let mut paths = Vec::new();
    let looked = folders.iter_mut().filter(|folder| folder.problem.is_none());
    for ((folder, (directory, had_songs)), count) in looked.zip(healthy).zip(&scanned.counts) {
        folder.count = *count;
        if count.songs == 0 && had_songs {
            let directory = directory.display().to_string();
            folder.problem = Some(problems::storage_failed(
                &directory,
                "has no songs, but had some before",
            ));
        }
        paths.push((folder.path.clone(), directory));
    }
    on_disk(folders, scanned, &paths)
}

/// Turns what the scan found into rows, and leaves out what cannot have a path of its own.
fn on_disk(looked: Vec<Looked>, scanned: Scan, folders: &[(String, PathBuf)]) -> Found {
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
        let Some(at) = place(&folder, folders) else {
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
            let Some(found) = song_on_disk(&song, &path, &name, folders) else {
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
        let banner = banner.and_then(|file| place(&file, folders));
        let banner = banner.map(|at| (at.folder.to_owned(), at.place));
        let background = background.and_then(|file| relative_in(at.directory, &file));
        packs.push((
            pack::OnDisk {
                pack,
                folder: at.folder.to_owned(),
                place: at.place,
                folder_time: fs::metadata(&folder)
                    .map_or_else(|_| time::now(), |about| time::of_file(&about)),
                ini_time,
                banner,
                background,
            },
            found,
        ));
    }
    Found {
        folders: looked,
        packs,
        unread,
        problems,
    }
}

const NO_NAME: &str = "cannot be read, or has a name that is not UTF-8";

fn song_on_disk(
    song: &SongFolder,
    pack: &str,
    pack_folder: &str,
    folders: &[(String, PathBuf)],
) -> Option<Todo> {
    let at = place(&song.folder, folders)?;
    let name = song.folder.file_name()?.to_str()?.to_owned();
    let simfile = fs::metadata(&song.simfile).ok()?;
    let folder = fs::metadata(&song.folder).ok()?;
    let relative = relative_in(at.directory, &song.simfile)?;
    let pack_dir = song.folder.parent()?;
    let relative_in_pack = song.simfile.strip_prefix(pack_dir).ok()?;
    let (original, corrected) =
        pack::originals::song_state(pack_dir, relative_in_pack, &song.simfile);
    let found = song::OnDisk {
        path: format!("{pack}/songs/{}", id::from_name(&name)),
        pack_folder: pack_folder.to_owned(),
        folder: at.folder.to_owned(),
        directory: at.directory.to_str()?.to_owned(),
        place: at.place,
        simfile: relative,
        corrected,
        version: Version {
            simfile_size: i64::try_from(simfile.len()).ok()?,
            simfile_time: time::of_file(&simfile),
            folder_time: time::of_file(&folder),
            original,
        },
    };
    Some((found, name))
}

struct Location<'a> {
    folder: &'a str,
    directory: &'a Path,
    place: String,
}

/// The folder of a directory. No folder is in another one, so there is only one.
fn place<'a>(folder: &Path, folders: &'a [(String, PathBuf)]) -> Option<Location<'a>> {
    folders.iter().find_map(|(folder_path, directory)| {
        Some(Location {
            folder: folder_path,
            directory,
            place: relative_in(directory, folder)?,
        })
    })
}

/// Such as two names that differ only in how an accent is saved.
fn same_path(folder: &Path, other: &Path) -> Problem {
    let what = format!(
        "gets the same path as `{}`, so only that one is used. Give one of them another name",
        other.display()
    );
    problems::storage_failed(&folder.display().to_string(), &what)
}

/// Saves all but the content of the simfiles, and gives the songs that are new or have changed.
fn compare(conn: &Connection, found: Found, scope: Option<&str>) -> Result<Vec<Todo>, Error> {
    if scope.is_none() {
        problems::set(conn, PROBLEMS, &found.problems)?;
    }
    let mut old = HashMap::new();
    let mut sql = String::from(
        "SELECT path, folder, simfile, simfile_size, simfile_time, folder_time, original FROM song",
    );
    if scope.is_some() {
        sql.push_str(" WHERE pack = (SELECT id FROM pack WHERE path = ?)");
    }
    let mut songs = conn.prepare(&sql)?;
    let values = scope.into_iter().collect::<Vec<_>>();
    let mut songs = songs.query(rusqlite::params_from_iter(values))?;
    while let Some(row) = songs.next()? {
        let version = Version {
            simfile_size: row.get(3)?,
            simfile_time: row.get(4)?,
            folder_time: row.get(5)?,
            original: row.get(6)?,
        };
        let source = (row.get::<_, String>(1)?, row.get::<_, String>(2)?);
        old.insert(row.get::<_, String>(0)?, (source, version));
    }
    let mut todo = Vec::new();
    for (pack, songs) in found.packs {
        pack::insert(conn, &pack)?;
        pack::apply_origin_and_sync(conn, pack.pack.folder_name.as_deref().unwrap_or_default())?;
        for (song, name) in songs {
            let before = old.remove(&song.path);
            let same = before.is_some_and(|((folder, simfile), version)| {
                folder == song.folder && simfile == song.simfile && version == song.version
            });
            if !same {
                todo.push((song, name));
            }
        }
    }
    // Those that are left are gone, but only where all could be read.
    let folders = found
        .folders
        .iter()
        .map(|folder| (folder.path.as_str(), folder))
        .collect::<HashMap<_, _>>();
    for (path, ((folder, simfile), _)) in &old {
        let is_unread = folders.get(folder.as_str()).is_some_and(|folder| {
            let simfile = folder.directory.join(simfile);
            folder.problem.is_some() || found.unread.iter().any(|at| simfile.starts_with(at))
        });
        if !is_unread {
            song::delete(conn, path)?;
        }
    }
    if scope.is_none() {
        save_folders(conn, &found.folders, &todo)?;
    }
    Ok(todo)
}

fn save_folders(conn: &Connection, folders: &[Looked], todo: &[Todo]) -> Result<(), Error> {
    for folder in folders {
        if let Some(problem) = &folder.problem {
            conn.execute(
                "UPDATE folder_state SET state = ?, problems = ?, writable = ? WHERE folder = ?",
                params![
                    row::name(State::FAILED),
                    problems::to_json(std::slice::from_ref(problem))?,
                    folder.writable,
                    folder.path
                ],
            )?;
            continue;
        }
        let pending = todo.iter().filter(|(song, _)| song.folder == folder.path);
        conn.execute(
            "UPDATE folder_state SET writable = ?, pack_count = ?, song_count = ?,
                pending_song_count = ? WHERE folder = ?",
            params![
                folder.writable,
                i64::try_from(folder.count.packs).unwrap_or(i64::MAX),
                i64::try_from(folder.count.songs).unwrap_or(i64::MAX),
                i64::try_from(pending.count()).unwrap_or(i64::MAX),
                folder.path
            ],
        )?;
    }
    Ok(())
}

type Read = (Todo, Result<ReadSong, ReadError>);

fn spawn_reader(todo: Vec<Todo>, send: mpsc::Sender<Read>) -> tokio::task::JoinHandle<()> {
    tokio::task::spawn_blocking(move || {
        let simfiles = todo
            .iter()
            .map(|(song, _)| Path::new(&song.directory).join(&song.simfile))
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
async fn read_and_save(app: &App, todo: Vec<Todo>) -> Result<bool, Error> {
    // It keeps only as much in memory as two rounds of saving.
    let (send, mut receive) = mpsc::channel(BATCH);
    let reading = spawn_reader(todo, send);
    loop {
        let mut batch = Vec::new();
        if receive.recv_many(&mut batch, BATCH).await == 0 {
            break;
        }
        app.db
            .write(&Caller::server(), move |tx, _| save(tx, batch, true))
            .await?;
        if app.signals.stop.is_cancelled() {
            return Ok(false);
        }
    }
    reading.await.map_err(|error| error::internal(&error))?;
    Ok(true)
}

fn save(
    conn: &Connection,
    batch: Vec<(Todo, Result<ReadSong, ReadError>)>,
    update_pending: bool,
) -> Result<(), Error> {
    let mut packs = HashSet::new();
    let mut done = HashMap::new();
    for ((found, folder_name), read) in batch {
        let simfile = Path::new(&found.directory).join(&found.simfile);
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
        let id = song::insert(conn, &found, &song, &read.media)?;
        chart::insert(conn, id, &read.charts)?;
        song::write_text(conn, id)?;
        packs.insert(found.pack_folder);
        *done.entry(found.folder).or_insert(0) += 1;
    }
    for pack in &packs {
        pack::apply_origin_and_sync(conn, pack)?;
    }
    if update_pending {
        for (folder, count) in &done {
            conn.execute(
                "UPDATE folder_state SET pending_song_count = pending_song_count - ? WHERE folder = ?",
                params![count, folder],
            )?;
        }
    }
    Ok(())
}

/// Reads only one pack again, after a correction, and writes the activity of the change.
pub(crate) async fn reload_pack(
    app: &App,
    pack_path: &str,
    caller: &Caller,
) -> Result<Pack, Error> {
    let wanted = pack_path.to_owned();
    let (folders, pack_dirs, old_pack, old_songs) = app
        .db
        .read(move |conn| {
            let old_pack = pack::get(conn, &wanted)?;
            // In the order of a refresh, because the last one counts. The pack can also be in a folder that has none of the
            // songs that are used.
            let mut folders = conn.prepare(FOLDERS)?;
            let folders = folders.query_map([], |row| {
                Ok((row.get(0)?, PathBuf::from(row.get::<_, String>(1)?)))
            })?;
            let folders = folders.collect::<Result<Vec<(String, PathBuf)>, _>>()?;
            let place = "SELECT place FROM pack WHERE path = ?";
            let mut places =
                BTreeSet::from([conn.query_row(place, [&wanted], |row| row.get::<_, String>(0))?]);
            let mut songs = conn.prepare(
                "SELECT path, place, sync, corrected FROM song
                    WHERE pack = (SELECT id FROM pack WHERE path = ?)",
            )?;
            let mut songs = songs.query([&wanted])?;
            let mut old_songs = HashMap::new();
            while let Some(song) = songs.next()? {
                let place = song.get::<_, String>("place")?;
                let pack = Path::new(&place).parent().and_then(Path::to_str);
                places.extend(pack.map(ToOwned::to_owned));
                old_songs.insert(
                    song.get("path")?,
                    (song.get("sync")?, song.get("corrected")?),
                );
            }
            let pack_dirs = folders
                .iter()
                .flat_map(|(_, directory)| places.iter().map(|place| directory.join(place)))
                .filter(|directory| directory.is_dir())
                .collect::<Vec<_>>();
            Ok((folders, pack_dirs, old_pack, old_songs))
        })
        .await?;
    let folder_dirs = folders
        .iter()
        .map(|(_, directory)| directory.clone())
        .collect::<Vec<_>>();
    let scanned = blocking(move || Ok(scan_packs(&folder_dirs, &pack_dirs))).await?;
    let found = on_disk(Vec::new(), scanned, &folders);
    let wanted = pack_path.to_owned();
    let todo = app
        .db
        .write(&Caller::server(), move |tx, _| {
            compare(tx, found, Some(&wanted))
        })
        .await?;
    let batch = read_batch(todo).await?;
    let wanted = pack_path.to_owned();
    let caller = caller.clone();
    let pack = app
        .db
        .write(&caller, move |tx, changes| {
            if !batch.is_empty() {
                save(tx, batch, false)?;
            }
            app::settle(tx)?;
            let new_pack = pack::get(tx, &wanted)?;
            record_pack_changes(changes, tx, &wanted, &old_pack, &new_pack, &old_songs)?;
            Ok(new_pack)
        })
        .await?;
    Ok(pack)
}

async fn read_batch(todo: Vec<Todo>) -> Result<Vec<Read>, Error> {
    blocking(move || {
        let files = todo
            .iter()
            .map(|(song, _)| Path::new(&song.directory).join(&song.simfile))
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
    pack_path: &str,
    old: &Pack,
    new: &Pack,
    old_songs: &HashMap<String, (Option<String>, bool)>,
) -> Result<(), Error> {
    let mut fields = Vec::new();
    if old.display_name != new.display_name {
        fields.push("display_name");
    }
    if old.series_display_name != new.series_display_name {
        fields.push("series_display_name");
    }
    if old.year != new.year {
        fields.push("year");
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
        "SELECT path, display_name, sync, corrected FROM song
            WHERE pack = (SELECT id FROM pack WHERE path = ?) ORDER BY path",
    )?;
    let songs = songs.query_map([pack_path], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, bool>(3)?,
        ))
    })?;
    for song in songs {
        let (path, display_name, sync, corrected) = song?;
        let Some((old_sync, old_corrected)) = old_songs.get(&path) else {
            continue;
        };
        let mut fields = Vec::new();
        if old_sync != &sync {
            fields.push("sync");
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
        "UPDATE folder_state SET state = ?, refresh_time = ? WHERE state <> ?",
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
    use std::sync::Arc;

    use super::*;
    use crate::{
        folder,
        server::{database::Db, schema::Schema},
    };

    #[tokio::test]
    async fn nobody_knows_if_a_folder_is_writable_before_the_first_look() {
        let data = tempfile::tempdir().unwrap();
        let db = Db::open(data.path(), Arc::new(Schema::load().unwrap())).unwrap();
        let directory = data.path().to_str().unwrap().to_owned();
        let check = move |tx: &rusqlite::Transaction<'_>, _: &mut Changes| {
            tx.execute(
                "INSERT INTO folder (path, directory, create_time) VALUES ('folders/a', ?, ?)",
                [directory, time::now()],
            )?;
            let known = begin(tx)?;
            assert_eq!(folder::get(tx, "folders/a")?.writable, None);
            compare(tx, look(known), None)?;
            assert_eq!(folder::get(tx, "folders/a")?.writable, Some(true));
            Ok(())
        };
        db.write(&Caller::server(), check).await.unwrap();
    }
}
