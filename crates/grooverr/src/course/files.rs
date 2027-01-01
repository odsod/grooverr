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
use grooverr_proto::v1::{Course, Problem, course::entry::Pick};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        files::{FilesLock, etag, list, relative_in},
        problems, row,
        small_files::{self, Found},
        time,
        work::blocking,
    },
};

/// The key of the problems of the server with the courses.
const PROBLEMS: &str = "courses";

const KNOWN: &str = "SELECT path, file, file_size, file_time, etag, display_name FROM course";

/// A course and its file.
#[derive(Debug, Clone)]
pub(crate) struct OnDisk {
    pub(crate) path: String,
    /// The place of the file in the folder of the courses, as the index keeps it.
    relative: String,
    /// The file.
    pub(crate) file: PathBuf,
    /// The folder of the courses.
    root: PathBuf,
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

/// The path of a course, from its place in the folder of the courses.
pub(crate) fn path_of(relative_file: &str) -> String {
    let path = Path::new(relative_file);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    format!("courses/{}", from_name_and(stem, relative_file))
}

/// What the index has, by path.
type Known = HashMap<String, OnDisk>;

/// What the index has of one course, without its entries.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn known(conn: &Connection, root: &Path, path: &str) -> Result<OnDisk, Error> {
    let sql = format!("{KNOWN} WHERE path = ?");
    let course = conn.query_row(&sql, [path], |row| from_row(row, root));
    course.optional()?.ok_or_else(|| error::not_found(path))
}

fn known_all(conn: &Connection, root: &Path) -> Result<Known, Error> {
    let mut courses = conn.prepare_cached(KNOWN)?;
    let courses = courses.query_map([], |row| Ok((row.get("path")?, from_row(row, root)?)))?;
    Ok(courses.collect::<Result<_, _>>()?)
}

fn from_row(row: &Row<'_>, root: &Path) -> rusqlite::Result<OnDisk> {
    let relative = row.get::<_, String>("file")?;
    Ok(OnDisk {
        path: row.get("path")?,
        file: root.join(&relative),
        relative,
        root: root.to_owned(),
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

/// Brings the courses up to date with their files.
///
/// What is gone or cannot be read keeps its rows, and is a problem of the server.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(app: &App, _: &FilesLock) -> Result<Found, Error> {
    let root = app.config.courses_dir.clone();
    let folder = root.clone();
    // A game on this machine, or one with a shared disk, can use the same folder.
    let mut game_folders = app.config.game_courses_dirs.clone();
    game_folders.push(root.to_string_lossy().into_owned());
    let read =
        move |conn: &Connection| Ok((known_all(conn, &folder)?, created::list(conn, "courses")?));
    let (known, made) = app.db.read(read).await?;
    let read = blocking(move || Ok(read_all(&root, &known, &made))).await?;
    let write = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        small_files::set_problems(tx, PROBLEMS, &read.problems)?;
        let mut paths = tx.prepare_cached("SELECT path FROM course")?;
        let paths = paths.query_map([], |row| row.get::<_, String>(0))?;
        let paths = paths.collect::<Result<Vec<_>, _>>()?.into_iter();
        let gone = paths.filter(|path| !read.present.contains(path));
        let gone = gone.collect::<Vec<_>>();
        for path in &gone {
            forget(tx, path)?;
        }
        for course in &read.changed {
            save(tx, course)?;
        }
        save_hashes(tx, &game_folders)?;
        Ok(Found::default())
    };
    app.db.write(&Caller::server(), write).await
}

/// Writes the names under which the games keep the scores of the courses, if they are other ones than before.
fn save_hashes(conn: &Connection, game_folders: &[String]) -> Result<(), Error> {
    let pairs = |sql: &str| -> Result<Vec<(String, i64)>, Error> {
        let mut rows = conn.prepare_cached(sql)?;
        let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    };
    let mut wanted = BTreeMap::new();
    for (file, course) in pairs("SELECT file, id FROM course")? {
        for folder in game_folders {
            wanted.insert(score_hash(folder, &file), course);
        }
    }
    let saved = pairs("SELECT hash, course FROM course_hash")?;
    if wanted == saved.into_iter().collect() {
        return Ok(());
    }
    conn.execute("DELETE FROM course_hash", [])?;
    let mut insert = conn.prepare_cached("INSERT INTO course_hash (hash, course) VALUES (?, ?)")?;
    for (hash, course) in wanted {
        insert.execute(params![hash, course])?;
    }
    Ok(())
}

/// `made` are the courses that calls made. The index can lack them after an upgrade.
fn read_all(root: &Path, known: &Known, made: &[String]) -> Read {
    let mut read = Read::default();
    read_folder(root, root, known, &mut read);
    // Only now, because a disk can go away in the middle, and then its files look deleted.
    let had_some = !known.is_empty() || !made.is_empty();
    if had_some && !root.is_dir() {
        let what = "is gone, but had courses before. Is its disk there";
        read.keep(root, known, what);
    }
    read
}

impl Read {
    /// Nobody knows what is in the folder now, so the index keeps what it has.
    fn keep(&mut self, folder: &Path, known: &Known, what: &str) {
        let theirs = known.iter().filter(|(_, old)| old.file.starts_with(folder));
        self.present.extend(theirs.map(|(path, _)| path.clone()));
        let problem = problems::storage_failed(&folder.display().to_string(), what);
        self.problems.push(problem);
    }
}

/// Reads all `.crs` files in `folder` and below it, as DeadSync does.
fn read_folder(folder: &Path, root: &Path, known: &Known, read_so_far: &mut Read) {
    let files = match list(folder) {
        Ok(files) => files.unwrap_or_default(),
        Err(error) => {
            return read_so_far.keep(folder, known, &format!("cannot be read: {error}"));
        }
    };
    for file in files {
        if file.is_dir() {
            read_folder(&file, root, known, read_so_far);
            continue;
        }
        let is_course = file
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("crs"));
        if !is_course {
            continue;
        }
        if let Err(what) = read_file(&file, root, known, read_so_far) {
            let problem = problems::invalid_file(&file.display().to_string(), &what);
            read_so_far.problems.push(problem);
        }
    }
}

fn read_file(
    file: &Path,
    root: &Path,
    known: &Known,
    read_so_far: &mut Read,
) -> Result<(), String> {
    let relative = relative_in(root, file).ok_or("has a name that is not UTF-8")?;
    let path = path_of(&relative);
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
            .push(load(file, root, path, relative).map_err(cannot)?);
    }
    Ok(())
}

fn size_of(file: &fs::Metadata) -> i64 {
    i64::try_from(file.len()).unwrap_or(i64::MAX)
}

fn load(file: &Path, root: &Path, path: String, relative: String) -> io::Result<OnDisk> {
    let bytes = fs::read(file)?;
    let metadata = fs::metadata(file)?;
    let (etag, course, banner, background) = parse_bytes(file, root, &bytes);
    Ok(OnDisk {
        path,
        relative,
        file: file.to_owned(),
        root: root.to_owned(),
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
    let (path, relative) = (known.path.clone(), known.relative.clone());
    load(&known.file, &known.root, path, relative)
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
    root: &Path,
    name: &str,
    bytes: &[u8],
) -> Result<OnDisk, Error> {
    let relative = format!("{name}.crs");
    let path = path_of(&relative);
    let file = root.join(&relative);
    // It can be there for less than 30 seconds, and then the index does not have it.
    if file.exists() {
        return Err(error::already_exists(&path));
    }
    files
        .create_dir(root)
        .and_then(|()| files.replace(&file, bytes))
        .map_err(|error| error::storage_failed(root, &error))?;
    load(&file, root, path, relative).map_err(|error| error::storage_failed(root, &error))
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
    files
        .delete(&current.file)
        .map_err(|error| wrong(&current.file, &current.path, &error))?;
    Ok(current)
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
    let sql = "INSERT INTO course (path, file, file_size, file_time, etag, display_name, translit_title,
            scripter, description, levels, life_count, endless, problems, banner, background, update_time)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?4)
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
