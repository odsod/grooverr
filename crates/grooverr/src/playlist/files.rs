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
use grooverr_proto::v1::{Problem, game::Type};
use rusqlite::{Connection, OptionalExtension, params};

use super::path_of;
use crate::{
    app::App,
    game::{self, Folders},
    player::Profile,
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        files::{FilesLock, child, etag, list},
        problems, row,
        small_files::Found,
        time,
        work::blocking,
    },
};

/// The folder in the one of a profile.
const FOLDER: &str = "playlists";

/// Whose a playlist is.
#[derive(Debug, Clone)]
pub struct Owner {
    /// The path of the game.
    pub game: String,
    /// Which game it is.
    pub kind: Type,
    /// The path of the profile. Not set for everybody.
    pub profile: Option<String>,
}

impl Owner {
    /// The owner of the playlists of a profile.
    pub fn of(profile: &Profile) -> Self {
        Self {
            game: profile.game.clone(),
            kind: profile.kind,
            profile: Some(profile.path.clone()),
        }
    }
}

/// A playlist and its file.
#[derive(Debug, Clone)]
pub struct OnDisk {
    pub path: String,
    pub owner: Owner,
    pub name: String,
    pub file: PathBuf,
    /// When the file last changed.
    file_time: String,
    pub etag: String,
    /// Empty if they were not read from the file yet.
    pub lines: Vec<Line>,
}

/// The folder with the playlists of a profile.
pub fn folder_of(profile: &Path) -> io::Result<PathBuf> {
    Ok(child(profile, FOLDER)?.unwrap_or_else(|| profile.join(FOLDER)))
}

/// What the index has of one playlist, without its lines.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn known(conn: &Connection, path: &str) -> Result<OnDisk, Error> {
    let sql =
        "SELECT playlist.path, playlist.game, game.type, profile.path AS profile, playlist.display_name, file,
            playlist.file_time, etag
        FROM playlist JOIN game ON game.path = playlist.game
            LEFT JOIN game_profile profile ON profile.id = playlist.profile
        WHERE playlist.path = ?";
    let playlist = conn.query_row(sql, [path], |row| {
        Ok(OnDisk {
            path: row.get("path")?,
            owner: Owner {
                game: row.get("game")?,
                kind: row::known(row, "type")?,
                profile: row.get("profile")?,
            },
            name: row.get("display_name")?,
            file: PathBuf::from(row.get::<_, String>("file")?),
            file_time: row.get("file_time")?,
            etag: row.get("etag")?,
            lines: Vec::new(),
        })
    });
    playlist.optional()?.ok_or_else(|| error::not_found(path))
}

fn read(file: &Path, owner: &Owner, name: &str) -> io::Result<OnDisk> {
    let text = fs::read_to_string(file)?;
    Ok(OnDisk {
        path: path_of(owner, name),
        owner: owner.clone(),
        name: name.to_owned(),
        file_time: time::of_file(&fs::metadata(file)?),
        file: file.to_owned(),
        etag: etag(text.as_bytes()),
        lines: parse(&text),
    })
}

/// The playlist as its file is now.
pub fn read_again(known: &OnDisk) -> Result<OnDisk, Error> {
    read(&known.file, &known.owner, &known.name).map_err(|error| wrong(known, &error))
}

/// If somebody deleted the file a moment ago, the playlist is gone.
fn wrong(playlist: &OnDisk, error: &io::Error) -> Error {
    if error.kind() == io::ErrorKind::NotFound {
        return error::not_found(&playlist.path);
    }
    error::storage_failed(&playlist.file, error)
}

fn check_writable(playlist: &OnDisk) -> Result<(), Error> {
    let folder = playlist.file.parent().unwrap_or(&playlist.file);
    Ok(game::check_writable(playlist.owner.kind, folder)?)
}

pub fn create(
    files: &FilesLock,
    folder: &Path,
    owner: &Owner,
    name: &str,
    lines: &[Line],
) -> Result<OnDisk, Error> {
    let file = folder.join(format!("{name}.txt"));
    // It can be there for less than 30 seconds, and then the index does not have it.
    if file.exists() {
        return Err(error::already_exists(&path_of(owner, name)));
    }
    let made = files
        .create_dir(folder)
        .and_then(|()| files.replace(&file, render(lines).as_bytes()))
        .and_then(|()| read(&file, owner, name));
    made.map_err(|error| error::storage_failed(folder, &error))
}

/// Writes the lines, if they are other ones, and reads the file again.
pub fn write(files: &FilesLock, current: OnDisk, lines: &[Line]) -> Result<OnDisk, Error> {
    if lines == current.lines {
        return Ok(current);
    }
    check_writable(&current)?;
    let written = files.replace(&current.file, render(lines).as_bytes());
    written.map_err(|error| wrong(&current, &error))?;
    read_again(&current)
}

pub fn rename(files: &FilesLock, old: OnDisk, name: &str) -> Result<OnDisk, Error> {
    if name == old.name {
        return Ok(old);
    }
    check_writable(&old)?;
    let file = old.file.with_file_name(format!("{name}.txt"));
    let path = path_of(&old.owner, name);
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
    check_writable(&old)?;
    files
        .delete(&old.file)
        .map_err(|error| wrong(&old, &error))?;
    Ok(old)
}

/// Writes a playlist to the index, new or changed.
pub fn save(conn: &Connection, playlist: &OnDisk) -> Result<(), Error> {
    let sql = "INSERT INTO playlist (path, game, profile, display_name, file, file_time, etag, update_time)
        VALUES (?1, ?7, (SELECT id FROM game_profile WHERE path = ?2), ?3, ?4, ?5, ?6, ?5)
        ON CONFLICT (path) DO UPDATE SET file = ?4, file_time = ?5, etag = ?6, update_time = ?5 RETURNING id";
    let id = conn.query_row(
        sql,
        params![
            playlist.path,
            playlist.owner.profile,
            playlist.name,
            playlist.file.to_str(),
            playlist.file_time,
            playlist.etag,
            playlist.owner.game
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
    owner: Owner,
    /// That of the profile, if it has one.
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
    found: Found,
}

/// Brings the playlists of a game up to date with their files. The profiles must be up to date before.
///
/// Without `profiles`, their folder is gone. Then only the playlists for everybody are read, and the index keeps the others.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(
    app: &App,
    _: &FilesLock,
    game: &str,
    folders: &Folders,
    profiles: Option<&[Profile]>,
) -> Result<Found, Error> {
    let profiles_there = profiles.is_some();
    let of_game = game.to_owned();
    let known = move |conn: &Connection| known_all(conn, &of_game, profiles_there);
    let known = app.db.read(known).await?;
    let theirs = profiles.unwrap_or_default().iter().map(|profile| Folder {
        owner: Owner::of(profile),
        folder: profile.folder.clone(),
    });
    let everybody = Folder {
        owner: Owner {
            game: game.to_owned(),
            kind: folders.kind,
            profile: None,
        },
        folder: folders.playlists.clone(),
    };
    let folders = theirs.chain([everybody]).collect::<Vec<_>>();
    let (read, known) = blocking(move || Ok((read_all(&folders, &known), known))).await?;
    let write = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        for path in known.keys().filter(|path| !read.present.contains(*path)) {
            forget(tx, path)?;
        }
        for playlist in &read.changed {
            save(tx, playlist)?;
        }
        Ok(read.found)
    };
    app.db.write(&Caller::server(), write).await
}

fn known_all(conn: &Connection, game: &str, profiles_there: bool) -> Result<Known, Error> {
    let sql =
        "SELECT path, file, file_time FROM playlist WHERE game = ? AND (profile IS NULL OR ?)";
    let mut known = conn.prepare_cached(sql)?;
    let known = known.query_map(params![game, profiles_there], |row| {
        let file = PathBuf::from(row.get::<_, String>(1)?);
        Ok((row.get(0)?, (file, row.get(2)?)))
    })?;
    Ok(known.collect::<Result<_, _>>()?)
}

fn read_all(folders: &[Folder], known: &Known) -> Read {
    let mut read = Read::default();
    for folder in folders {
        if let Err(problem) = read_folder(folder, known, &mut read) {
            read.keep(folder, known);
            read.add_problem(folder, problem);
        }
    }
    read
}

impl Read {
    /// Nobody knows what is in the folder now, so the index keeps what it has.
    fn keep(&mut self, folder: &Folder, known: &Known) {
        self.present.extend(known_in(folder, known).cloned());
    }

    fn add_problem(&mut self, folder: &Folder, problem: Problem) {
        match &folder.owner.profile {
            Some(profile) => {
                let problem = (profile.clone(), problem);
                self.found.profile_problems.push(problem);
            }
            None => self.found.game_problems.push(problem),
        }
    }
}

/// The paths of the playlists that the index has of the folder.
fn known_in<'a>(folder: &'a Folder, known: &'a Known) -> impl Iterator<Item = &'a String> {
    let theirs = known
        .iter()
        .filter(|(_, (file, _))| file.starts_with(&folder.folder));
    theirs.map(|(path, _)| path)
}

fn read_folder(folder: &Folder, known: &Known, read_so_far: &mut Read) -> Result<(), Problem> {
    let cannot = |error: io::Error| {
        let what = format!("cannot be read: {error}");
        problems::storage_failed(&folder.folder.display().to_string(), &what)
    };
    let others = read_so_far.present.len();
    let playlists = match &folder.owner.profile {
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
    if folder.owner.profile.is_none() {
        let before = known_in(folder, known).next().is_some();
        let now = read_so_far.present.len() > others;
        let nothing_left = problems::nothing_left(&folder.folder, "playlists", before, now);
        return nothing_left.map_or(Ok(()), Err);
    }
    // A player can delete the last one in the game. But if the profile is gone, the next look at the players says what is wrong.
    if !folder.folder.is_dir() {
        read_so_far.keep(folder, known);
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
    let path = path_of(&folder.owner, name);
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
            .push(read(file, &folder.owner, name).map_err(cannot)?);
    }
    Ok(())
}
