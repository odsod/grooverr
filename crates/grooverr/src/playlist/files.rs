//! The files of the playlists, and their rows in the index.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

use grooverr_core::{
    conflict_copy,
    playlist::{Line, folders, parse, render},
};
use grooverr_proto::v1::Problem;
use rusqlite::{Connection, OptionalExtension, params};

use super::path_of;
use crate::{
    app::App,
    player,
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        files::{FilesLock, child, etag, list},
        problems,
        small_files::{self, Found},
        time,
        work::blocking,
    },
};

/// The folder in the one of a player, or of the game.
const FOLDER: &str = "playlists";
/// The key of the problems of the server with the playlists for everybody.
const PROBLEMS: &str = "playlists";

/// A playlist and its file.
#[derive(Debug, Clone)]
pub struct OnDisk {
    pub path: String,
    /// The path of the player. Not set for everybody.
    pub player: Option<String>,
    pub name: String,
    pub file: PathBuf,
    /// When the file last changed.
    file_time: String,
    pub etag: String,
    /// Empty if they were not read from the file yet.
    pub lines: Vec<Line>,
}

/// The folder for new playlists, for a player or for everybody.
pub fn folder(player_folder: Option<&str>, everybody: &Path) -> io::Result<PathBuf> {
    match player_folder {
        Some(folder) => folder_of(Path::new(folder)),
        None => Ok(everybody.to_owned()),
    }
}

fn folder_of(profile: &Path) -> io::Result<PathBuf> {
    Ok(child(profile, FOLDER)?.unwrap_or_else(|| profile.join(FOLDER)))
}

/// What the index has of one playlist, without its lines.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn known(conn: &Connection, path: &str) -> Result<OnDisk, Error> {
    let sql =
        "SELECT playlist.path, player.path, playlist.display_name, file, playlist.file_time, etag
        FROM playlist LEFT JOIN player ON player.id = playlist.player WHERE playlist.path = ?";
    let playlist = conn.query_row(sql, [path], |row| {
        Ok(OnDisk {
            path: row.get(0)?,
            player: row.get(1)?,
            name: row.get(2)?,
            file: PathBuf::from(row.get::<_, String>(3)?),
            file_time: row.get(4)?,
            etag: row.get(5)?,
            lines: Vec::new(),
        })
    });
    playlist.optional()?.ok_or_else(|| error::not_found(path))
}

fn read(file: &Path, player: Option<&str>, name: &str) -> io::Result<OnDisk> {
    let text = fs::read_to_string(file)?;
    Ok(OnDisk {
        path: path_of(player, name),
        player: player.map(ToOwned::to_owned),
        name: name.to_owned(),
        file_time: time::of_file(&fs::metadata(file)?),
        file: file.to_owned(),
        etag: etag(text.as_bytes()),
        lines: parse(&text),
    })
}

/// The playlist as its file is now.
pub fn read_again(known: &OnDisk) -> Result<OnDisk, Error> {
    read(&known.file, known.player.as_deref(), &known.name).map_err(|error| wrong(known, &error))
}

/// If somebody deleted the file a moment ago, the playlist is gone.
fn wrong(playlist: &OnDisk, error: &io::Error) -> Error {
    if error.kind() == io::ErrorKind::NotFound {
        return error::not_found(&playlist.path);
    }
    error::storage_failed(&playlist.file, error)
}

pub fn create(
    files: &FilesLock,
    folder: &Path,
    player: Option<&str>,
    name: &str,
    lines: &[Line],
) -> Result<OnDisk, Error> {
    let file = folder.join(format!("{name}.txt"));
    // It can be there for less than 30 seconds, and then the index does not have it.
    if file.exists() {
        return Err(error::already_exists(&path_of(player, name)));
    }
    let made = files
        .create_dir(folder)
        .and_then(|()| files.replace(&file, render(lines).as_bytes()))
        .and_then(|()| read(&file, player, name));
    made.map_err(|error| error::storage_failed(folder, &error))
}

/// Writes the lines, if they are other ones, and reads the file again.
pub fn write(files: &FilesLock, current: OnDisk, lines: &[Line]) -> Result<OnDisk, Error> {
    if lines == current.lines {
        return Ok(current);
    }
    let written = files.replace(&current.file, render(lines).as_bytes());
    written.map_err(|error| wrong(&current, &error))?;
    read_again(&current)
}

pub fn rename(files: &FilesLock, old: OnDisk, name: &str) -> Result<OnDisk, Error> {
    if name == old.name {
        return Ok(old);
    }
    let file = old.file.with_file_name(format!("{name}.txt"));
    let path = path_of(old.player.as_deref(), name);
    match files.rename(&old.file, &file) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            Err(error::already_exists(&path))
        }
        Err(error) => Err(wrong(&old, &error)),
        Ok(()) => Ok(OnDisk {
            path,
            name: name.to_owned(),
            file,
            ..old
        }),
    }
}

pub fn delete(files: &FilesLock, old: OnDisk) -> Result<OnDisk, Error> {
    files
        .delete(&old.file)
        .map_err(|error| wrong(&old, &error))?;
    Ok(old)
}

/// Writes a playlist to the index, new or changed.
pub fn save(conn: &Connection, playlist: &OnDisk) -> Result<(), Error> {
    let sql = "INSERT INTO playlist (path, player, display_name, file, file_time, etag, update_time)
        VALUES (?1, (SELECT id FROM player WHERE path = ?2), ?3, ?4, ?5, ?6, ?5)
        ON CONFLICT (path) DO UPDATE SET file = ?4, file_time = ?5, etag = ?6, update_time = ?5 RETURNING id";
    let id = conn.query_row(
        sql,
        params![
            playlist.path,
            playlist.player,
            playlist.name,
            playlist.file.to_str(),
            playlist.file_time,
            playlist.etag
        ],
        |row| row.get::<_, i64>(0),
    )?;
    conn.execute("DELETE FROM playlist_entry WHERE playlist = ?", [id])?;
    let sql =
        "INSERT INTO playlist_entry (playlist, position, section, line, pack_folder, song_folder)
        VALUES (?, ?, ?, ?, ?, ?)";
    let mut insert = conn.prepare_cached(sql)?;
    for (position, line) in (0_i64..).zip(&playlist.lines) {
        match line {
            Line::Section(name) => insert.execute(params![
                id,
                position,
                name,
                None::<&str>,
                None::<&str>,
                None::<&str>
            ])?,
            Line::Song(line) => {
                let (pack, song) = folders(line).unzip();
                insert.execute(params![id, position, None::<&str>, line, pack, song])?
            }
        };
    }
    Ok(())
}

/// Gives a playlist its new name in the index.
pub fn set_name(conn: &Connection, old_path: &str, new: &OnDisk) -> Result<(), Error> {
    conn.execute(
        "UPDATE playlist SET path = ?, display_name = ?, file = ? WHERE path = ?",
        params![new.path, new.name, new.file.to_str(), old_path],
    )?;
    Ok(())
}

/// Takes a playlist out of the index.
pub fn forget(conn: &Connection, path: &str) -> Result<(), Error> {
    conn.execute("DELETE FROM playlist WHERE path = ?", [path])?;
    created::remove(conn, path)
}

/// A folder of playlists.
struct Folder {
    /// The path of the player. Not set for everybody.
    player: Option<String>,
    /// That of the profile, if it is of a player.
    folder: PathBuf,
}

/// The times of the files, by path.
type Known = HashMap<String, (PathBuf, String)>;

/// What is different in the files.
#[derive(Default)]
struct Read {
    /// New or changed.
    changed: Vec<OnDisk>,
    /// All that are there or cannot be read now, so the others are gone.
    present: HashSet<String>,
    player_problems: Vec<(String, Problem)>,
    server_problems: Vec<Problem>,
}

/// Brings the playlists up to date with their files. The players must be up to date before.
///
/// Without `players`, their folder is gone. Then only the playlists for everybody are read, and the index keeps the others.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(
    app: &App,
    _: &FilesLock,
    players: Option<&[player::Folder]>,
) -> Result<Found, Error> {
    let players_there = players.is_some();
    let read = move |conn: &Connection| known_and_made(conn, players_there);
    let (known, made) = app.db.read(read).await?;
    let theirs = players.unwrap_or_default().iter().map(|player| Folder {
        player: Some(player.path.clone()),
        folder: player.folder.clone(),
    });
    let everybody = Folder {
        player: None,
        folder: app.config.playlists_dir.clone(),
    };
    let folders = theirs.chain([everybody]).collect::<Vec<_>>();
    let read = blocking(move || Ok(read_all(&folders, &known, &made))).await?;
    let write = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        small_files::set_problems(tx, PROBLEMS, &read.server_problems)?;
        let mut paths = tx.prepare_cached("SELECT path FROM playlist WHERE player IS NULL OR ?")?;
        let paths = paths.query_map([players_there], |row| row.get::<_, String>(0))?;
        let paths = paths.collect::<Result<Vec<_>, _>>()?.into_iter();
        let gone = paths.filter(|path| !read.present.contains(path));
        let gone = gone.collect::<Vec<_>>();
        for path in &gone {
            forget(tx, path)?;
        }
        for playlist in &read.changed {
            save(tx, playlist)?;
        }
        Ok(Found {
            player_problems: read.player_problems,
        })
    };
    app.db.write(&Caller::server(), write).await
}

fn known_and_made(conn: &Connection, players_there: bool) -> Result<(Known, Vec<String>), Error> {
    let mut known = conn
        .prepare_cached("SELECT path, file, file_time FROM playlist WHERE player IS NULL OR ?")?;
    let known = known.query_map([players_there], |row| {
        let file = PathBuf::from(row.get::<_, String>(1)?);
        Ok((row.get(0)?, (file, row.get(2)?)))
    })?;
    // Without the players, nobody knows which of them are theirs.
    let made = if players_there {
        created::list(conn, "playlists")?
    } else {
        Vec::new()
    };
    Ok((known.collect::<Result<_, _>>()?, made))
}

/// `made` are the playlists that calls made. The index can lack them after an upgrade.
fn read_all(folders: &[Folder], known: &Known, made: &[String]) -> Read {
    let mut read = Read::default();
    for folder in folders {
        if let Err(what) = read_folder(folder, known, made, &mut read) {
            let problem = problems::storage_failed(&folder.folder.display().to_string(), &what);
            read.keep(folder, known);
            read.add_problem(folder, problem);
        }
    }
    read
}

impl Read {
    /// Nobody knows what is in the folder now, so the index keeps what it has.
    fn keep(&mut self, folder: &Folder, known: &Known) {
        let theirs = known
            .iter()
            .filter(|(_, (file, _))| file.starts_with(&folder.folder));
        self.present.extend(theirs.map(|(path, _)| path.clone()));
    }

    fn add_problem(&mut self, folder: &Folder, problem: Problem) {
        match &folder.player {
            Some(player) => self.player_problems.push((player.clone(), problem)),
            None => self.server_problems.push(problem),
        }
    }
}

fn read_folder(
    folder: &Folder,
    known: &Known,
    made: &[String],
    read_so_far: &mut Read,
) -> Result<(), String> {
    let cannot = |error: io::Error| format!("cannot be read: {error}");
    let playlists = match &folder.player {
        Some(_) => folder_of(&folder.folder).map_err(cannot)?,
        None => folder.folder.clone(),
    };
    let files = list(&playlists).map_err(cannot)?;
    for file in files.unwrap_or_default() {
        let is_text = file
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"));
        if !is_text || !file.is_file() {
            continue;
        }
        let name = file.file_name().and_then(|name| name.to_str());
        if let Some(original) = name.and_then(conflict_copy::original) {
            let what = format!("It is a copy of the playlist file `{original}`.");
            read_so_far.add_problem(folder, problems::conflict_copy(&file, &what));
            continue;
        }
        if let Err(what) = read_file(folder, &file, known, read_so_far) {
            let problem = problems::invalid_file(&file.display().to_string(), &what);
            read_so_far.add_problem(folder, problem);
        }
    }
    // Only now, because a disk can go away in the middle, and then its files look deleted.
    if folder.folder.is_dir() {
        return Ok(());
    }
    if folder.player.is_some() {
        // The next look at the players says what is wrong.
        read_so_far.keep(folder, known);
        return Ok(());
    }
    // The folder for everybody is the last one, so the playlists of all players are known here.
    let had_some = known
        .values()
        .any(|(file, _)| file.starts_with(&folder.folder))
        || made.iter().any(|path| !read_so_far.present.contains(path));
    if had_some {
        return Err("is gone, but had playlists before. Is its disk there".to_owned());
    }
    Ok(())
}

fn read_file(
    folder: &Folder,
    file: &Path,
    known: &Known,
    read_so_far: &mut Read,
) -> Result<(), String> {
    let name = file.file_stem().and_then(|name| name.to_str());
    let name = name.map(str::trim).filter(|name| !name.is_empty());
    let name = name.ok_or("has a name that is not UTF-8")?;
    let player = folder.player.as_deref();
    let path = path_of(player, name);
    if read_so_far.present.contains(&path) {
        return Err("has the same name as another one, so only that one is used".to_owned());
    }
    // Also if it cannot be read, because then nobody knows what is in it now.
    read_so_far.present.insert(path.clone());
    let cannot = |error: io::Error| format!("cannot be read: {error}");
    let time = time::of_file(&fs::metadata(file).map_err(cannot)?);
    let same = known
        .get(&path)
        .is_some_and(|(known_file, known_time)| known_file == file && *known_time == time);
    if !same {
        read_so_far
            .changed
            .push(read(file, player, name).map_err(cannot)?);
    }
    Ok(())
}
