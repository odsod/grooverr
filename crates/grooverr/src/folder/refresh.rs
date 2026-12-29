//! Reads the folders: the directories say what must be in the index (ADR-0025).
//!
//! It always looks at all of them, because two folders can have the same pack. Without changes, that is only a look at
//! each directory.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use grooverr_core::id;
use grooverr_deadsync::{
    scan::{Count, PackFolder, Scan, SongFolder, scan},
    song::{ReadError, ReadSong, SongMedia, read_all},
};
use grooverr_proto::v1::{Problem, Song, folder::State, problem::Reason};
use rusqlite::{Connection, params};
use rustix::fs::{Access, access};
use tokio::sync::mpsc;

use crate::{
    app::{self, App},
    chart, pack,
    server::{
        caller::Caller,
        error::{self, Error},
        files::relative_in,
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
    let compared = app.db.write(&server, move |tx, _| compare(tx, found));
    let todo = compared.await?;
    if !read_and_save(app, todo).await? {
        return Ok(());
    }
    app.db.write(&server, |tx, _| finish(tx)).await?;
    Ok(())
}

/// From here on, a client that asks for a refresh gets one more.
fn begin(conn: &Connection) -> Result<Vec<Known>, Error> {
    conn.execute(
        "INSERT INTO folder_state (folder, state) SELECT path, ? FROM folder WHERE TRUE ON CONFLICT (folder) DO UPDATE
            SET must_refresh = 0, problems = '[]', state = iif(refresh_time IS NULL, ?, ?)",
        [State::CREATING, State::CREATING, State::UPDATING].map(row::name),
    )?;
    let sql = "SELECT path, directory, EXISTS (SELECT 1 FROM song WHERE song.folder = folder.path) FROM folder
        ORDER BY create_time, path";
    let mut known = conn.prepare(sql)?;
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
        let relative = |image: Option<PathBuf>| relative_in(at.directory, &image?);
        let banner = relative(banner);
        let background = relative(background);
        packs.push((
            pack::OnDisk {
                pack,
                folder: at.folder.to_owned(),
                place: at.place,
                folder_time: fs::metadata(&folder)
                    .map_or_else(|_| time::now(), |about| time::of_file(&about)),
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
    let found = song::OnDisk {
        path: format!("{pack}/songs/{}", id::from_name(&name)),
        pack_folder: pack_folder.to_owned(),
        folder: at.folder.to_owned(),
        directory: at.directory.to_str()?.to_owned(),
        place: at.place,
        simfile: relative,
        version: Version {
            simfile_size: i64::try_from(simfile.len()).ok()?,
            simfile_time: time::of_file(&simfile),
            folder_time: time::of_file(&folder),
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
fn compare(conn: &Connection, found: Found) -> Result<Vec<Todo>, Error> {
    problems::set(conn, PROBLEMS, &found.problems)?;
    let mut old = HashMap::new();
    let mut songs = conn.prepare(
        "SELECT path, folder, simfile, simfile_size, simfile_time, folder_time FROM song",
    )?;
    let mut songs = songs.query([])?;
    while let Some(row) = songs.next()? {
        let version = Version {
            simfile_size: row.get(3)?,
            simfile_time: row.get(4)?,
            folder_time: row.get(5)?,
        };
        let source = (row.get::<_, String>(1)?, row.get::<_, String>(2)?);
        old.insert(row.get::<_, String>(0)?, (source, version));
    }
    let mut todo = Vec::new();
    for (pack, songs) in found.packs {
        pack::insert(conn, &pack)?;
        pack::apply_edits(conn, pack.pack.folder_name.as_deref().unwrap_or_default())?;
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
    save_folders(conn, &found.folders, &todo)?;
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

/// Says if it came to the end. If the server stops, the next start goes on with the songs that are left.
async fn read_and_save(app: &App, todo: Vec<Todo>) -> Result<bool, Error> {
    // It keeps only as much in memory as two rounds of saving.
    let (send, mut receive) = mpsc::channel(BATCH);
    let reading = tokio::task::spawn_blocking(move || {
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
    });
    loop {
        let mut batch = Vec::new();
        if receive.recv_many(&mut batch, BATCH).await == 0 {
            break;
        }
        app.db
            .write(&Caller::server(), move |tx, _| save(tx, batch))
            .await?;
        if app.signals.stop.is_cancelled() {
            return Ok(false);
        }
    }
    reading.await.map_err(|error| error::internal(&error))?;
    Ok(true)
}

fn save(conn: &Connection, batch: Vec<(Todo, Result<ReadSong, ReadError>)>) -> Result<(), Error> {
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
        pack::apply_edits(conn, pack)?;
    }
    for (folder, count) in &done {
        conn.execute(
            "UPDATE folder_state SET pending_song_count = pending_song_count - ? WHERE folder = ?",
            params![count, folder],
        )?;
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
