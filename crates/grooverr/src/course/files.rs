//! The files of the courses, and their rows in the index.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

use grooverr_core::{
    course::{parse, song_folders},
    id::{from_name_and, sha256},
};
use grooverr_deadsync::course::banner;
use grooverr_proto::v1::{Course, Problem, course::entry::Pick};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        files::{FilesLock, relative_in},
        problems, row,
        small_files::{self, Found},
        time,
        work::blocking,
    },
};

/// The key of the problems of the server with the courses.
const PROBLEMS: &str = "courses";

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
    pub(crate) course: Course,
    pub(crate) bytes: Vec<u8>,
    banner: Option<String>,
    background: Option<String>,
}

/// One `.crs` file in the folder of the courses.
struct FoundFile {
    /// The path of the file from the folder of the courses, with `/`.
    relative_path: String,
    /// The file.
    path: PathBuf,
    /// Its size in bytes.
    file_size: i64,
    /// When it last changed.
    file_time: String,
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

/// What the index has of one course, without its entries.
struct Old {
    file: String,
    file_size: i64,
    file_time: String,
}

/// What the index has of each course, without its entries.
type Known = HashMap<String, Old>;

/// Reads one course file as it is now.
///
/// # Errors
///
/// `NOT_FOUND` if the course or its file is gone, or `BLOCKED_BY_PROBLEM` if the file cannot be read.
pub(crate) fn known(conn: &Connection, root: &Path, path: &str) -> Result<OnDisk, Error> {
    let relative = conn
        .query_row("SELECT file FROM course WHERE path = ?", [path], |row| {
            row.get::<_, String>(0)
        })
        .optional()?
        .ok_or_else(|| error::not_found(path))?;
    let file = root.join(&relative);
    load(&file, root, path.to_owned(), relative).map_err(|error| wrong(&file, path, &error))
}

fn known_all(conn: &Connection) -> Result<Known, Error> {
    let mut courses = conn.prepare_cached("SELECT path, file, file_size, file_time FROM course")?;
    let courses = courses.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            Old {
                file: row.get(1)?,
                file_size: row.get(2)?,
                file_time: row.get(3)?,
            },
        ))
    })?;
    Ok(courses.collect::<Result<_, _>>()?)
}

/// What is different in the files.
#[derive(Default)]
struct Read {
    /// New or changed.
    changed: Vec<OnDisk>,
    /// All that are there now, so the others are gone.
    present: HashSet<String>,
}

/// Brings the courses up to date with their files.
///
/// A folder that is gone or cannot be read keeps its rows, and is a problem of the server.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(app: &App, _: &FilesLock) -> Result<Found, Error> {
    let known = app.db.read(known_all).await?;
    let root = app.config.courses_dir.clone();
    let read = blocking(move || Ok(read_all(&root, &known))).await?;
    let write = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        let read = match read {
            Ok(read) => read,
            Err(problem) => {
                let problems = problem
                    .into_iter()
                    .map(|problem| *problem)
                    .collect::<Vec<_>>();
                return Ok(Found {
                    changed: small_files::set_problems(tx, PROBLEMS, &problems)?,
                    ..Found::default()
                });
            }
        };
        let other_problems = small_files::set_problems(tx, PROBLEMS, &[])?;
        let mut paths = tx.prepare_cached("SELECT path FROM course")?;
        let paths = paths.query_map([], |row| row.get::<_, String>(0))?;
        let gone = paths
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|path| !read.present.contains(path))
            .collect::<Vec<_>>();
        for path in &gone {
            forget(tx, path)?;
        }
        for course in &read.changed {
            save(tx, course)?;
        }
        Ok(Found {
            changed: !gone.is_empty() || !read.changed.is_empty() || other_problems,
            ..Found::default()
        })
    };
    app.db.write(&Caller::server(), write).await
}

/// Finds all `.crs` files in `root` and below it, as DeadSync does.
///
/// # Errors
///
/// If the folder of the courses cannot be opened. Folders below it that cannot be read are left out.
fn scan(root: &Path) -> io::Result<Vec<FoundFile>> {
    fs::read_dir(root)?;
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_dir = match entry.file_type() {
                Ok(kind) if !kind.is_symlink() => kind.is_dir(),
                _ => path.is_dir(),
            };
            if is_dir {
                folders.push(path);
                continue;
            }
            let is_course = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("crs"));
            if !is_course {
                continue;
            }
            let relative_path = path
                .strip_prefix(root)
                .ok()
                .and_then(|path| path.to_str())
                .map(|path| path.replace('\\', "/"));
            let (Some(relative_path), Ok(metadata)) = (relative_path, fs::metadata(&path)) else {
                continue;
            };
            found.push(FoundFile {
                relative_path,
                path,
                file_size: i64::try_from(metadata.len()).unwrap_or(i64::MAX),
                file_time: time::of_file(&metadata),
            });
        }
    }
    // Again, because a disk can go away in the middle, and then its files look deleted.
    fs::read_dir(root)?;
    found.sort_by_cached_key(|file| file.path.to_string_lossy().to_ascii_lowercase());
    Ok(found)
}

fn read_all(root: &Path, known: &Known) -> Result<Read, Option<Box<Problem>>> {
    let files = match scan(root) {
        Ok(files) => files,
        Err(source) => {
            let what = match source.kind() {
                io::ErrorKind::NotFound if known.is_empty() => return Err(None),
                io::ErrorKind::NotFound => {
                    "is gone, but had courses before. Is its disk there".to_owned()
                }
                _ => format!("cannot be read: {source}"),
            };
            return Err(Some(Box::new(problems::storage_failed(
                &root.display().to_string(),
                &what,
            ))));
        }
    };
    let mut read = Read::default();
    for file in files {
        let path = path_of(&file.relative_path);
        let same = known.get(&path).is_some_and(|old| {
            old.file == file.relative_path
                && old.file_size == file.file_size
                && old.file_time == file.file_time
        });
        if !same {
            read.changed.push(read_file(&file, root, path.clone()));
        }
        read.present.insert(path);
    }
    Ok(read)
}

fn read_file(file: &FoundFile, root: &Path, path: String) -> OnDisk {
    let (bytes, failed) = match fs::read(&file.path) {
        Ok(bytes) => (bytes, None),
        Err(source) => (Vec::new(), Some(source)),
    };
    let (etag, course, banner, background) = match failed {
        Some(source) => (
            sha256(&[])[..16].to_owned(),
            invalid_course(&file.path, &format!("cannot be read: {source}")),
            None,
            None,
        ),
        None => parse_bytes(&file.path, root, &bytes),
    };
    OnDisk {
        path,
        relative: file.relative_path.clone(),
        file: file.path.clone(),
        root: root.to_owned(),
        file_size: file.file_size,
        file_time: file.file_time.clone(),
        etag,
        course,
        bytes,
        banner,
        background,
    }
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
        file_size: i64::try_from(metadata.len()).unwrap_or(i64::MAX),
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
    let etag = sha256(bytes)[..16].to_owned();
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

/// Reads a course file again, as it is now.
///
/// # Errors
///
/// `NOT_FOUND` if the file went away, or `BLOCKED_BY_PROBLEM` if it cannot be read.
pub(crate) fn read_again(known: &OnDisk) -> Result<OnDisk, Error> {
    load(
        &known.file,
        &known.root,
        known.path.clone(),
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
    if sha256(bytes)[..16] == current.etag {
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
