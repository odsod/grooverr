//! Reads a song folder: its directory says what must be in the index (ADR-0025).
//!
//! It always looks at all of it. Without changes, that is only a look at each folder.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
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
use grooverr_proto::v1::{Pack, Problem, Song, problem::Reason, song_folder::State};
use rusqlite::{Connection, OptionalExtension, params};
use tokio::sync::mpsc;

use crate::{
    app::{self, App},
    chart, pack,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        files::{NotWritable, check_writable, child, relative_in},
        problems, row, time,
        work::{End, Outcome, Progress, Songs, blocking},
    },
    song::{self, Version},
    song_folder::{self, misplaced, space},
};

/// Songs that are saved at once. In between, others can write.
const BATCH: usize = 500;
/// A song folder while it is read.
#[derive(Debug, Clone)]
struct Root {
    /// Its path in the API.
    path: String,
    directory: PathBuf,
}

impl Root {
    /// If it is still there, with the same directory. Else what was found is about nothing any more.
    fn is_current(&self, conn: &Connection) -> Result<bool, Error> {
        let sql = "SELECT EXISTS (SELECT 1 FROM song_folder WHERE path = ? AND directory = ?)";
        let values = [&self.path, &self.directory.display().to_string()];
        Ok(conn.query_row(sql, values, |row| row.get(0))?)
    }
}

/// A song folder as it is now, without the content of the simfiles.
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

/// Brings the index up to date with a song folder. Only one runs at a time, and another waits for it.
///
/// It ends early when the server stops, or when somebody takes the song folder away or gives it another directory.
///
/// # Errors
///
/// If the database cannot be written, or there is a fault of ours. The song folder is `FAILED` then.
pub async fn run(app: &App, song_folder: &str, progress: &Progress) -> Result<Outcome, Error> {
    let _only_one = app.refreshing.lock().await;
    let done = refresh(app, song_folder, progress).await;
    if done.is_err() {
        let path = song_folder.to_owned();
        let fail = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
            let what = "Grooverr had a fault while it read the song folder. The log has more.";
            let problem = problems::new(Reason::UNEXPECTED, what);
            tx.execute(
                "UPDATE song_folder_state SET state = ?, problems = ? WHERE song_folder = ?",
                [
                    row::name(State::FAILED),
                    &problems::to_json(&[problem])?,
                    &path,
                ],
            )?;
            Ok(())
        };
        app.db.write(&Caller::server(), fail).await?;
    }
    let (end, songs) = done?;
    Ok(Outcome {
        end,
        songs: Some(songs),
        next: None,
    })
}

async fn refresh(app: &App, song_folder: &str, progress: &Progress) -> Result<(End, Songs), Error> {
    let server = Caller::server();
    let mut songs = Songs::default();
    let path = song_folder.to_owned();
    let begun = app.db.write(&server, move |tx, _| begin(tx, &path)).await?;
    let Some((root, had_songs, requested)) = begun else {
        return Ok((End::Stopped, songs));
    };
    progress.start(requested);
    let found = {
        let root = root.clone();
        let not_kept = app.config.mounts.problem(&root.directory);
        blocking(move || Ok(look(&root, had_songs, not_kept))).await?
    };
    let failure = found.failure.clone();
    let compared = {
        let (root, failure) = (root.clone(), failure.clone());
        let compare = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
            if !root.is_current(tx)? {
                return Ok(None);
            }
            let writable = found.writable;
            let warnings = found.warnings.clone();
            let compared = compare(tx, &root, found, None)?;
            let pending = compared.todo.len();
            save_state(
                tx,
                &root.path,
                failure.as_ref(),
                &warnings,
                writable,
                pending,
            )?;
            Ok(Some(compared))
        };
        app.db.write(&server, compare).await?
    };
    let Some(compared) = compared else {
        return Ok((End::Stopped, songs));
    };
    progress.set_total(compared.todo.len());
    songs.deleted = compared.deleted;
    if !read_and_save(app, &root, compared.todo, progress, &mut songs).await? {
        return Ok((End::Stopped, songs));
    }
    app.db
        .write(&server, move |tx, _| finish(tx, &root.path))
        .await?;
    app.signals.measurement.wake();
    let end = failure.map_or(End::Done, |problem| End::Failed(vec![problem]));
    Ok((end, songs))
}

/// From here on, a client that asks for a refresh gets one more. Gives the song folder if it is there, and says if it had songs in
/// this directory, and if somebody asked for this refresh. The older problems stay until [`save_state`], because nobody knows yet if
/// they are gone.
fn begin(conn: &Connection, path: &str) -> Result<Option<(Root, bool, bool)>, Error> {
    let sql = "SELECT song_folder.directory, state.song_folder IS NOT NULL
                AND EXISTS (SELECT 1 FROM song JOIN pack ON pack.id = song.pack WHERE pack.song_folder = song_folder.path),
            ifnull(state.must_refresh, 0)
        FROM song_folder LEFT JOIN song_folder_state state ON state.song_folder = song_folder.path
        WHERE song_folder.path = ?";
    let begun = conn.query_row(sql, [path], |row| {
        let root = Root {
            path: path.to_owned(),
            directory: row.get::<_, String>(0)?.into(),
        };
        Ok((root, row.get(1)?, row.get(2)?))
    });
    let begun = begun.optional()?;
    if begun.is_some() {
        let sql = "INSERT INTO song_folder_state (song_folder, state) VALUES (?1, ?2) ON CONFLICT DO UPDATE
            SET must_refresh = 0, state = iif(refresh_time IS NULL, ?2, ?3)";
        let states = [State::INITIALIZING, State::UPDATING].map(row::name);
        conn.execute(sql, [path, states[0], states[1]])?;
    }
    Ok(begun)
}

/// Looks at the directory. If it cannot be read, or has no songs but had some, that is a problem and not a change.
fn look(root: &Root, had_songs: bool, not_kept: Option<Problem>) -> Found {
    let directory = root.directory.as_path();
    let writable = check_writable(directory);
    let failed = |problem: Problem| Found {
        failure: Some(problem),
        writable: check_writable(directory).is_ok(),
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
        writable: writable.is_ok(),
        warnings: [
            not_kept,
            writable.err().and_then(NotWritable::fault),
            misplaced::find(directory, &scanned),
            space::problem(directory),
        ]
        .into_iter()
        .flatten()
        .collect(),
        ..on_disk(root, scanned)
    }
}

/// Turns what the scan found into rows, and leaves out what cannot have a path of its own.
fn on_disk(root: &Root, scanned: Scan) -> Found {
    let directory = root.directory.as_path();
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
        let id = id::from_name_and(&name, &format!("{}/{name}", root.path));
        let path = format!("packs/{id}");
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
        pack.song_folder = Some(root.path.clone());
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
    root: &Root,
    found: Found,
    scope: Option<&[String]>,
) -> Result<Compared, Error> {
    if scope.is_none() {
        problems::set(conn, &root.path, &found.problems)?;
    }
    let mut old = HashMap::new();
    let mut sql = String::from(
        "SELECT song.path, simfile, simfile_size, simfile_time, song.folder_time, original
            FROM song JOIN pack ON pack.id = song.pack WHERE pack.song_folder = ?1",
    );
    if scope.is_some() {
        sql.push_str(" AND pack.path IN (SELECT value FROM json_each(?2))");
    }
    let mut songs = conn.prepare(&sql)?;
    let scope = scope.map(|paths| serde_json::json!(paths).to_string());
    let values = [Some(root.path.clone()), scope].into_iter().flatten();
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
        let simfile = root.directory.join(simfile);
        let is_unread =
            found.failure.is_some() || found.unread.iter().any(|at| simfile.starts_with(at));
        if !is_unread {
            song::delete(conn, path)?;
            deleted += 1;
        }
    }
    // So that a playlist finds one of each from now on.
    song_folder::settle(conn)?;
    Ok(Compared { todo, deleted })
}

fn save_state(
    conn: &Connection,
    song_folder: &str,
    failure: Option<&Problem>,
    warnings: &[Problem],
    writable: bool,
    pending: usize,
) -> Result<(), Error> {
    conn.execute(
        "UPDATE song_folder_state SET state = iif(?1, ?2, state), problems = ?3, writable = ?4, pending_song_count = ?5
            WHERE song_folder = ?6",
        params![
            failure.is_some(),
            row::name(State::FAILED),
            problems::to_json(failure.map_or(warnings, std::slice::from_ref))?,
            writable,
            i64::try_from(pending).unwrap_or(i64::MAX),
            song_folder,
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
    root: &Root,
    todo: Vec<Todo>,
    progress: &Progress,
    songs: &mut Songs,
) -> Result<bool, Error> {
    // It keeps only as much in memory as two rounds of saving.
    let (send, mut receive) = mpsc::channel(BATCH);
    let reading = spawn_reader(root.directory.clone(), todo, send);
    loop {
        let mut batch = Vec::new();
        if receive.recv_many(&mut batch, BATCH).await == 0 {
            break;
        }
        let root = root.clone();
        let count = batch.len();
        let new = batch.iter().filter(|(todo, _)| todo.is_new).count();
        let save = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
            if !root.is_current(tx)? {
                return Ok(false);
            }
            save(tx, &root.directory, batch)?;
            let sql = "UPDATE song_folder_state SET pending_song_count = pending_song_count - ? WHERE song_folder = ?";
            let count = i64::try_from(count).unwrap_or(i64::MAX);
            tx.execute(sql, params![count, root.path])?;
            Ok(true)
        };
        if !app.db.write(&Caller::server(), save).await? {
            return Ok(false);
        }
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

/// The packs of one song folder that are read again.
struct Group {
    root: Root,
    paths: Vec<String>,
    /// Their folders, relative to the directory.
    places: BTreeSet<String>,
}

/// Reads only some packs again, after a correction, and writes the activity of the change.
pub(crate) async fn reload_packs(
    app: &App,
    paths: Vec<String>,
    caller: &Caller,
) -> Result<Vec<Pack>, Error> {
    let paths = Arc::new(paths);
    let wanted = Arc::clone(&paths);
    let (groups, before) = app
        .db
        .read(move |conn| {
            let mut groups = BTreeMap::<String, Group>::new();
            let mut before = Vec::with_capacity(wanted.len());
            for path in wanted.iter() {
                let pack = pack::get(conn, path)?;
                let song_folder = pack.song_folder.clone().unwrap_or_default();
                let directory = song_folder::directory_of(conn, &song_folder)?;
                let group = groups.entry(song_folder.clone()).or_insert_with(|| Group {
                    root: Root {
                        path: song_folder,
                        directory,
                    },
                    paths: Vec::new(),
                    places: BTreeSet::new(),
                });
                group.paths.push(path.clone());
                before.push((
                    pack,
                    conn.query_row(BANNER_FILE, [path], |row| row.get::<_, Option<String>>(0))?,
                    before_change(conn, path, &mut group.places)?,
                ));
            }
            Ok((groups, before))
        })
        .await?;
    let mut batches = Vec::with_capacity(groups.len());
    for group in groups.into_values() {
        let directory = group.root.directory.clone();
        let old = before.iter().map(|(old, ..)| old);
        batches.push((directory, read_group(app, group, old).await?));
    }
    let packs = app
        .db
        .write(caller, move |tx, changes| {
            for (directory, batch) in batches {
                if !batch.is_empty() {
                    save(tx, &directory, batch)?;
                }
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

/// Saves what the folders of these packs say now, and reads the songs that are not as before.
async fn read_group<'a>(
    app: &App,
    group: Group,
    old: impl Iterator<Item = &'a Pack> + Clone,
) -> Result<Vec<Read>, Error> {
    let Group {
        root,
        paths,
        places,
    } = group;
    let mut found = {
        let root = root.clone();
        blocking(move || {
            let folders = places.iter().map(|place| root.directory.join(place));
            let folders = folders.filter(|folder| folder.is_dir()).collect::<Vec<_>>();
            Ok(on_disk(&root, scan_packs(&root.directory, &folders)))
        })
        .await?
    };
    // Only a look at the whole song folder finds the songs that are too deep, and a correction moves none.
    for (found, _) in &mut found.packs {
        if let Some(old) = old.clone().find(|old| old.path == found.pack.path) {
            found.pack.problems.clone_from(&old.problems);
        }
    }
    let directory = root.directory.clone();
    let compare =
        move |tx: &rusqlite::Transaction<'_>, _: &mut _| compare(tx, &root, found, Some(&paths));
    let compared = app.db.write(&Caller::server(), compare).await?;
    read_batch(directory, compared.todo).await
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

/// If somebody took the song folder away, or gave it another directory, it has no row.
fn finish(conn: &Connection, song_folder: &str) -> Result<(), Error> {
    app::settle(conn)?;
    conn.execute(
        "UPDATE song_folder_state SET state = ?, refresh_time = ? WHERE song_folder = ? AND state <> ?",
        [
            row::name(State::ACTIVE),
            &time::now(),
            song_folder,
            row::name(State::FAILED),
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::{database::Db, schema::Schema};

    /// A database with one song folder in this directory.
    async fn with_folder(data: &Path, check: impl FnOnce(&Connection) + Send + 'static) {
        let db = Db::open(data, Arc::new(Schema::load().unwrap())).unwrap();
        let directory = data.display().to_string();
        let check = move |tx: &rusqlite::Transaction<'_>, _: &mut Changes| {
            let sql = "INSERT INTO song_folder VALUES ('song-folders/a', 'A', ?, 1, '', '')";
            tx.execute(sql, [directory])?;
            check(tx);
            Ok(())
        };
        db.write(&Caller::server(), check).await.unwrap();
    }

    const PATH: &str = "song-folders/a";

    #[tokio::test]
    async fn nobody_knows_if_it_is_writable_before_the_first_look() {
        let data = tempfile::tempdir().unwrap();
        let check = |tx: &Connection| {
            let sql = "UPDATE song_folder SET create_time = ?1, update_time = ?1";
            tx.execute(sql, [time::now()]).unwrap();
            let writable = || song_folder::get(tx, PATH).unwrap().writable;
            let (root, ..) = begin(tx, PATH).unwrap().unwrap();
            assert_eq!(writable(), None);
            let found = look(&root, false, None);
            save_state(tx, PATH, found.failure.as_ref(), &[], found.writable, 0).unwrap();
            assert_eq!(writable(), Some(true));
        };
        with_folder(data.path(), check).await;
    }

    #[tokio::test]
    async fn a_problem_stays_until_the_next_look() {
        let data = tempfile::tempdir().unwrap();
        let check = |tx: &Connection| {
            // What the health issues read.
            let problems = || {
                let sql = "SELECT * FROM song_folder_state";
                tx.query_row(sql, [], row::problems).unwrap()
            };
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
                begin(tx, PATH).unwrap();
                save_state(tx, PATH, failure, &warnings, true, 0).unwrap();
                finish(tx, PATH).unwrap();
                begin(tx, PATH).unwrap();
                assert_eq!(problems(), expected);
            }
            save_state(tx, PATH, None, &[], true, 0).unwrap();
            assert_eq!(problems(), []);
        };
        with_folder(data.path(), check).await;
    }
}
