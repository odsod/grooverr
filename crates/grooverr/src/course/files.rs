//! The files of the courses, and their rows in the index.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

use grooverr_core::{
    course::{parse, song_folders},
    id::from_name_and,
};
use grooverr_deadsync::course::{banner, score_hash};
use grooverr_proto::v1::{Course, Problem, course::entry::Pick, game::Type};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    game::{self, Folders},
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        files::{FilesLock, etag, list, relative_in},
        problems, row,
        small_files::Found,
        time,
        work::blocking,
    },
};

const KNOWN: &str = "SELECT path, game, file, file_size, file_time, etag, display_name FROM course";

/// A course and its file.
#[derive(Debug, Clone)]
pub(crate) struct OnDisk {
    pub(crate) path: String,
    game: String,
    /// The place of the file in the folder of the courses, as the index keeps it.
    relative: String,
    /// The file.
    pub(crate) file: PathBuf,
    /// The folders of its game.
    pub(crate) folders: Folders,
    file_size: i64,
    file_time: String,
    pub(crate) etag: String,
    /// Only its name if the file was not read yet.
    pub(crate) course: Course,
    /// Empty if they were not read from the file yet.
    pub(crate) bytes: Vec<u8>,
    banner: Option<String>,
    background: Option<String>,
}

/// The path of a course, from its game and its place in the folder of the courses.
pub(crate) fn path_of(game: &str, relative_file: &str) -> String {
    let path = Path::new(relative_file);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let id = from_name_and(stem, &format!("{game}/{relative_file}"));
    format!("courses/{id}")
}

/// What the index has, by path.
type Known = HashMap<String, OnDisk>;

/// What the index has of one course, without its entries.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn known(conn: &Connection, path: &str) -> Result<OnDisk, Error> {
    let game = conn.query_row("SELECT game FROM course WHERE path = ?", [path], |row| {
        row.get::<_, String>(0)
    });
    let game = game.optional()?.ok_or_else(|| error::not_found(path))?;
    let folders = game::folders_of(&game::get(conn, &game)?)?;
    let sql = format!("{KNOWN} WHERE path = ?");
    Ok(conn.query_row(&sql, [path], |row| from_row(row, &folders))?)
}

fn known_all(conn: &Connection, game: &str, folders: &Folders) -> Result<Known, Error> {
    let mut courses = conn.prepare_cached(&format!("{KNOWN} WHERE game = ?"))?;
    let courses = courses.query_map([game], |row| {
        Ok((row.get("path")?, from_row(row, folders)?))
    })?;
    Ok(courses.collect::<Result<_, _>>()?)
}

fn from_row(row: &Row<'_>, folders: &Folders) -> rusqlite::Result<OnDisk> {
    let relative = row.get::<_, String>("file")?;
    Ok(OnDisk {
        path: row.get("path")?,
        game: row.get("game")?,
        file: folders.courses.join(&relative),
        relative,
        folders: folders.clone(),
        file_size: row.get("file_size")?,
        file_time: row.get("file_time")?,
        etag: row.get("etag")?,
        course: Course {
            display_name: row.get("display_name")?,
            ..Course::default()
        },
        bytes: Vec::new(),
        banner: None,
        background: None,
    })
}

/// What is different in the files.
#[derive(Default)]
struct Read {
    /// New or changed.
    changed: Vec<OnDisk>,
    /// All that are there or cannot be read now, so the others are gone.
    present: HashSet<String>,
    problems: Vec<Problem>,
}

/// Brings the courses of a game up to date with their files.
///
/// What is gone or cannot be read keeps its rows, and is a problem of the game.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(
    app: &App,
    _: &FilesLock,
    game: &str,
    folders: &Folders,
) -> Result<Found, Error> {
    let (of_game, folder) = (game.to_owned(), folders.clone());
    let known = app
        .db
        .read(move |conn| known_all(conn, &of_game, &folder))
        .await?;
    let of_game = Place {
        game: game.to_owned(),
        folders: folders.clone(),
    };
    let read = blocking(move || Ok(read_all(&of_game, &known))).await?;
    let game = game.to_owned();
    let write = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        let mut paths = tx.prepare_cached("SELECT path FROM course WHERE game = ?")?;
        let paths = paths.query_map([&game], |row| row.get::<_, String>(0))?;
        let paths = paths.collect::<Result<Vec<_>, _>>()?.into_iter();
        let gone = paths.filter(|path| !read.present.contains(path));
        let gone = gone.collect::<Vec<_>>();
        for path in &gone {
            forget(tx, path)?;
        }
        for course in &read.changed {
            save(tx, course)?;
        }
        save_hashes(tx)?;
        Ok(Found {
            game_problems: read.problems,
            ..Found::default()
        })
    };
    app.db.write(&Caller::server(), write).await
}

/// Writes the names under which the games keep the scores of the courses, if they are other ones than before.
fn save_hashes(conn: &Connection) -> Result<(), Error> {
    let mut wanted = BTreeMap::new();
    for game in game::all(conn)? {
        let mut folders = game.game_courses_directories.clone();
        if let Ok(own) = game::folders_of(&game) {
            // A game on this machine, or one with a shared disk, can use the same folder.
            folders.push(own.courses.to_string_lossy().into_owned());
        }
        let sql = "SELECT file, id FROM course WHERE game = ?";
        let mut courses = conn.prepare_cached(sql)?;
        let courses = courses.query_map([&game.path], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let is_deadsync = game.r#type == Some(Type::DEADSYNC.into());
        for course in courses {
            let (file, course) = course?;
            let hashes = if is_deadsync {
                let hashes = folders.iter().map(|folder| score_hash(folder, &file));
                hashes.collect::<Vec<_>>()
            } else {
                // The path in the data folder.
                vec![format!("Courses/{file}")]
            };
            for hash in hashes {
                // If two games say the same, the first one has it.
                wanted.entry(hash).or_insert(course);
            }
        }
    }
    let mut saved = conn.prepare_cached("SELECT hash, course FROM course_hash")?;
    let saved = saved.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    if wanted == saved.collect::<Result<_, _>>()? {
        return Ok(());
    }
    conn.execute("DELETE FROM course_hash", [])?;
    let mut insert = conn.prepare_cached("INSERT INTO course_hash (hash, course) VALUES (?, ?)")?;
    for (hash, course) in wanted {
        insert.execute(params![hash, course])?;
    }
    Ok(())
}

/// The game whose courses are read.
struct Place {
    game: String,
    folders: Folders,
}

fn read_all(place: &Place, known: &Known) -> Read {
    let root = &place.folders.courses;
    let mut read = Read::default();
    read_folder(root, place, known, &mut read);
    let (before, now) = (!known.is_empty(), !read.present.is_empty());
    if let Some(problem) = problems::nothing_left(root, "courses", before, now) {
        read.keep(root, known, problem);
    }
    read
}

impl Read {
    /// Nobody knows what is in the folder now, so the index keeps what it has.
    fn keep(&mut self, folder: &Path, known: &Known, problem: Problem) {
        let theirs = known.iter().filter(|(_, old)| old.file.starts_with(folder));
        self.present.extend(theirs.map(|(path, _)| path.clone()));
        self.problems.push(problem);
    }
}

/// Reads all `.crs` files in `folder` and below it, as DeadSync does.
fn read_folder(folder: &Path, place: &Place, known: &Known, read_so_far: &mut Read) {
    let files = match list(folder) {
        Ok(files) => files.unwrap_or_default(),
        Err(error) => {
            let what = format!("cannot be read: {error}");
            let problem = problems::storage_failed(&folder.display().to_string(), &what);
            return read_so_far.keep(folder, known, problem);
        }
    };
    for file in files {
        if file.is_dir() {
            read_folder(&file, place, known, read_so_far);
            continue;
        }
        let is_course = file
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("crs"));
        if !is_course {
            continue;
        }
        if let Err(what) = read_file(&file, place, known, read_so_far) {
            let problem = problems::invalid_file(&file.display().to_string(), &what);
            read_so_far.problems.push(problem);
        }
    }
}

fn read_file(
    file: &Path,
    place: &Place,
    known: &Known,
    read_so_far: &mut Read,
) -> Result<(), String> {
    let root = &place.folders.courses;
    let relative = relative_in(root, file).ok_or("has a name that is not UTF-8")?;
    let path = path_of(&place.game, &relative);
    // Also if it cannot be read, because then nobody knows what is in it now.
    read_so_far.present.insert(path.clone());
    let cannot = |error: io::Error| format!("cannot be read: {error}");
    let metadata = fs::metadata(file).map_err(cannot)?;
    let same = known.get(&path).is_some_and(|old| {
        old.file == file
            && old.file_size == size_of(&metadata)
            && old.file_time == time::of_file(&metadata)
    });
    if !same {
        read_so_far
            .changed
            .push(load(file, &place.game, &place.folders, relative).map_err(cannot)?);
    }
    Ok(())
}

fn size_of(file: &fs::Metadata) -> i64 {
    i64::try_from(file.len()).unwrap_or(i64::MAX)
}

fn load(file: &Path, game: &str, folders: &Folders, relative: String) -> io::Result<OnDisk> {
    let root = &folders.courses;
    let bytes = fs::read(file)?;
    let metadata = fs::metadata(file)?;
    let (etag, course, banner, background) = parse_bytes(file, root, &bytes);
    Ok(OnDisk {
        path: path_of(game, &relative),
        game: game.to_owned(),
        relative,
        file: file.to_owned(),
        folders: folders.clone(),
        file_size: size_of(&metadata),
        file_time: time::of_file(&metadata),
        etag,
        course,
        bytes,
        banner,
        background,
    })
}

fn parse_bytes(
    file: &Path,
    root: &Path,
    bytes: &[u8],
) -> (String, Course, Option<String>, Option<String>) {
    let etag = etag(bytes);
    match parse(bytes) {
        Ok(parsed) => {
            let banner_file = banner(file, &parsed.banner);
            let background_file = background(file, &parsed.background);
            let banner = banner_file
                .as_deref()
                .and_then(|file| relative_in(root, file));
            let background = background_file
                .as_deref()
                .and_then(|file| relative_in(root, file));
            (etag, parsed.course, banner, background)
        }
        Err(reason) => (
            etag,
            invalid_course(file, &format!("is not a course file: {reason}")),
            None,
            None,
        ),
    }
}

/// Reads a course file as it is now.
///
/// # Errors
///
/// `NOT_FOUND` if the file went away, or `BLOCKED_BY_PROBLEM` if it cannot be read.
pub(crate) fn read_again(known: &OnDisk) -> Result<OnDisk, Error> {
    load(
        &known.file,
        &known.game,
        &known.folders,
        known.relative.clone(),
    )
    .map_err(|error| wrong(&known.file, &known.path, &error))
}

fn wrong(file: &Path, path: &str, error: &io::Error) -> Error {
    if error.kind() == io::ErrorKind::NotFound {
        return error::not_found(path);
    }
    error::storage_failed(file, error)
}

/// Writes a new course file into the root folder, and reads it again.
///
/// # Errors
///
/// `ALREADY_EXISTS` if the file or the course is there, or `BLOCKED_BY_PROBLEM` if the folder cannot be written.
pub(crate) fn create(
    files: &FilesLock,
    game: &str,
    folders: &Folders,
    name: &str,
    bytes: &[u8],
) -> Result<OnDisk, Error> {
    let root = &folders.courses;
    folders.check_writable(root)?;
    let relative = format!("{name}.crs");
    let path = path_of(game, &relative);
    let file = root.join(&relative);
    // It can be there for less than 30 seconds, and then the index does not have it.
    if file.exists() {
        return Err(error::already_exists(&path));
    }
    files
        .create_dir(root)
        .and_then(|()| files.replace(&file, bytes))
        .map_err(|error| error::storage_failed(root, &error))?;
    load(&file, game, folders, relative).map_err(|error| error::storage_failed(root, &error))
}

/// Writes the bytes, if they are other ones, and reads the file again.
///
/// # Errors
///
/// `NOT_FOUND` if the file went away, or `BLOCKED_BY_PROBLEM` if it cannot be written.
pub(crate) fn write(files: &FilesLock, current: OnDisk, bytes: &[u8]) -> Result<OnDisk, Error> {
    if etag(bytes) == current.etag {
        return Ok(current);
    }
    check_writable(&current)?;
    files
        .replace(&current.file, bytes)
        .map_err(|error| wrong(&current.file, &current.path, &error))?;
    read_again(&current)
}

/// Deletes the file of a course.
///
/// # Errors
///
/// `NOT_FOUND` if the file is gone, or `BLOCKED_BY_PROBLEM` if it cannot be deleted.
pub(crate) fn delete(files: &FilesLock, current: OnDisk) -> Result<OnDisk, Error> {
    check_writable(&current)?;
    files
        .delete(&current.file)
        .map_err(|error| wrong(&current.file, &current.path, &error))?;
    Ok(current)
}

fn check_writable(course: &OnDisk) -> Result<(), Error> {
    let folder = course.file.parent().unwrap_or(&course.file);
    Ok(course.folders.check_writable(folder)?)
}

fn invalid_course(file: &Path, what: &str) -> Course {
    Course {
        problems: vec![problems::invalid_file(&file.display().to_string(), what)],
        ..Course::default()
    }
}

fn background(course_path: &Path, tag: &str) -> Option<PathBuf> {
    let tag = tag.trim();
    if tag.is_empty() {
        return None;
    }
    let tag = Path::new(tag);
    if tag.is_absolute() {
        return tag.is_file().then(|| tag.to_path_buf());
    }
    let parent = course_path.parent().unwrap_or_else(|| Path::new(""));
    let joined = parent.join(tag);
    joined.is_file().then_some(joined)
}

pub(crate) fn forget(conn: &Connection, path: &str) -> Result<(), Error> {
    conn.execute("DELETE FROM course WHERE path = ?", [path])?;
    created::remove(conn, path)
}

pub(crate) fn save(conn: &Connection, found: &OnDisk) -> Result<(), Error> {
    let course = &found.course;
    let levels = serde_json::to_string(&course.levels).map_err(|error| error::internal(&error))?;
    let problems = problems::to_json(&course.problems)?;
    let sql = "INSERT INTO course (path, game, file, file_size, file_time, etag, display_name, translit_title,
            scripter, description, levels, life_count, endless, problems, banner, background, update_time)
        VALUES (?1, ?16, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?4)
        ON CONFLICT (path) DO UPDATE SET file = ?2, file_size = ?3, file_time = ?4, etag = ?5,
            display_name = ?6, translit_title = ?7, scripter = ?8, description = ?9, levels = ?10,
            life_count = ?11, endless = ?12, problems = ?13, banner = ?14, background = ?15,
            update_time = ?4
        RETURNING id";
    let id = conn.query_row(
        sql,
        params![
            found.path,
            found.relative,
            found.file_size,
            found.file_time,
            found.etag,
            course.display_name.as_deref(),
            course.translit_title.as_deref(),
            course.scripter.as_deref(),
            course.description.as_deref(),
            &levels,
            course.life_count,
            course.endless.unwrap_or_default(),
            &problems,
            found.banner.as_deref(),
            found.background.as_deref(),
            found.game,
        ],
        |row| row.get::<_, i64>(0),
    )?;
    conn.execute("DELETE FROM course_entry WHERE course = ?", [id])?;
    let sql =
        "INSERT INTO course_entry (course, position, pack_folder, song_folder, rule, unresolved,
            difficulty, min_level, max_level, modifiers, gain_life_count, gain_seconds)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    let mut insert = conn.prepare_cached(sql)?;
    for (position, entry) in (0_i64..).zip(&course.entries) {
        let (rule, unresolved) = match entry.pick.as_ref() {
            Some(Pick::Rule(text)) => (Some(text.as_str()), None),
            Some(Pick::UnresolvedSong(text)) => (None, Some(text.as_str())),
            _ => (None, None),
        };
        let (pack, song) = unresolved
            .and_then(song_folders)
            .map_or((None, None), |(pack, song)| (pack, Some(song)));
        let difficulty = entry.difficulty.and_then(|value| value.as_known());
        insert.execute(params![
            id,
            position,
            pack.as_deref(),
            song.as_deref(),
            rule,
            unresolved,
            difficulty.map(row::name),
            entry.min_level,
            entry.max_level,
            entry.modifiers.as_deref(),
            entry.gain_life_count,
            entry.gain_seconds,
        ])?;
    }
    Ok(())
}
