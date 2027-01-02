//! The directories of the server that a call may name, and how to look for games and songs in them (ADR-0056).

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

use grooverr_proto::v1::Problem;

use crate::server::{
    config::{Config, GAMES_IN_HOME},
    error::{self, Error},
    files::{NotWritable, check_writable},
    mounts::Mounts,
    problems,
};

/// Says if a directory is one of `data_dirs` or below one, also after all links are followed. Gives it without links. It need not
/// be there yet.
///
/// # Errors
///
/// `INVALID_FIELD` if it is outside, is a file, or cannot be looked at.
pub fn check(data_dirs: &[PathBuf], field: &str, directory: &Path) -> Result<PathBuf, Error> {
    let found = resolve(directory).map_err(|error| {
        let why = format!("`{}` cannot be looked at: {error}.", directory.display());
        error::invalid_field(field, &why)
    })?;
    let is_below =
        |data: &PathBuf| fs::canonicalize(data).is_ok_and(|data| found.starts_with(data));
    if !data_dirs.iter().any(is_below) {
        let all = data_dirs.iter().map(|data| format!("`{}`", data.display()));
        let why = format!(
            "`{}` is outside of what Grooverr can use. It must be in {}. Connect it there where Grooverr is started.",
            directory.display(),
            all.collect::<Vec<_>>().join(" or ")
        );
        return Err(error::invalid_field(field, &why));
    }
    if found.exists() && !found.is_dir() {
        let why = format!("`{}` is a file and not a directory.", directory.display());
        return Err(error::invalid_field(field, &why));
    }
    Ok(found)
}

/// The path without links. What is not there yet can have none.
fn resolve(directory: &Path) -> io::Result<PathBuf> {
    match fs::canonicalize(directory) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        found => return found,
    }
    // A link to something that is gone is there, and nobody knows what it will be.
    let is_link = fs::symlink_metadata(directory).is_ok();
    match (directory.parent(), directory.components().next_back()) {
        (Some(parent), Some(Component::Normal(name))) if !is_link => {
            Ok(resolve(parent)?.join(name))
        }
        _ => Err(io::ErrorKind::NotFound.into()),
    }
}

/// Makes a directory if it is not there.
///
/// # Errors
///
/// `READ_ONLY`, or `BLOCKED_BY_PROBLEM` with what is wrong.
pub fn make(directory: &Path) -> Result<(), Error> {
    if directory.is_dir() {
        return Ok(());
    }
    // Why it cannot be made is better said by the folder that it would be in.
    let there = directory.ancestors().find(|above| above.exists());
    there.map_or(Ok(()), check_writable)?;
    fs::create_dir_all(directory).map_err(|cause| error::storage_failed(directory, &cause))
}

/// How many levels below a data directory a search looks.
pub const LEVELS: usize = 2;
/// The most that the answer of a search can have of each.
pub const MOST: usize = 100;

/// What is in the data directories.
#[derive(Debug)]
pub struct Search<T> {
    /// What was looked for, with the directory that it is in.
    pub found: Vec<(PathBuf, T)>,
    /// What is wrong with the data directories.
    pub problems: Vec<Problem>,
    /// The folders that have nothing to do with what was found, or was added before.
    pub other_directories: Vec<String>,
}

/// Looks in each of the data directories and some levels down, but not in what was `added` or in the folder of our own database.
///
/// `find` looks at one directory, with its level, and if something that was added is in it. What it finds ends the search there.
pub fn search<T>(
    config: &Config,
    added: impl Iterator<Item = PathBuf>,
    find: impl Fn(&Path, usize, bool) -> Option<(PathBuf, T)>,
) -> Search<T> {
    let mut known = added
        .chain([config.config_dir.clone()])
        .map(|directory| real(&directory))
        .collect::<Vec<_>>();
    let mut found = Vec::new();
    let mut level = config.data_dirs.clone();
    for depth in 0..=LEVELS {
        let mut next = Vec::new();
        for directory in level {
            let own = real(&directory);
            if known.iter().any(|known| own.starts_with(known)) {
                continue;
            }
            let is_above = known.iter().any(|known| known.starts_with(&own));
            match find(&directory, depth, is_above) {
                Some(one) => found.push(one),
                None => next.extend(folders_in(&directory)),
            }
        }
        level = next;
    }
    known.extend(found.iter().map(|(directory, _)| real(directory)));
    let problems = config.data_dirs.iter();
    Search {
        problems: problems
            .filter_map(|data| problem_of(&config.mounts, data))
            .collect(),
        other_directories: others(&config.data_dirs, &known),
        found,
    }
}

/// What is wrong with one of the directories that Grooverr was given.
fn problem_of(mounts: &Mounts, data: &Path) -> Option<Problem> {
    if let Some(problem) = mounts.problem_above(data) {
        return Some(problem);
    }
    if let Err(error) = fs::read_dir(data) {
        let what = format!("cannot be read: {error}");
        return Some(problems::storage_failed(&data.display().to_string(), &what));
    }
    check_writable(data).err().and_then(NotWritable::fault)
}

/// The folders in a directory, in the order of their names, without hidden ones. Those of games count.
#[must_use]
pub fn folders_in(directory: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    let mut folders = entries.map(|entry| entry.path()).collect::<Vec<_>>();
    folders.retain(|folder| {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        (!name.starts_with('.') || GAMES_IN_HOME.contains(&name.as_ref())) && folder.is_dir()
    });
    folders.sort();
    folders
}

/// Without links, so that the same folder is not found twice.
#[must_use]
pub fn real(directory: &Path) -> PathBuf {
    fs::canonicalize(directory).unwrap_or_else(|_| directory.to_owned())
}

/// The folders in the data directories that have nothing to do with what is `known`.
fn others(data_dirs: &[PathBuf], known: &[PathBuf]) -> Vec<String> {
    let all = data_dirs.iter().flat_map(|data| folders_in(data));
    let others = all.filter(|other| {
        let other = real(other);
        !known.iter().any(|known| overlap(known, &other))
    });
    others
        .take(MOST)
        .map(|other| other.display().to_string())
        .collect()
}

/// If one of two directories is the other, or is in it. Both are without links.
#[must_use]
pub fn overlap(one: &Path, other: &Path) -> bool {
    one.starts_with(other) || other.starts_with(one)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn a_directory_stays_below_the_data() {
        let folder = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(folder.path()).unwrap();
        let data = root.join("data");
        fs::create_dir_all(data.join("songs")).unwrap();
        fs::create_dir(root.join("secret")).unwrap();
        fs::write(data.join("file"), "").unwrap();
        symlink(root.join("secret"), data.join("out")).unwrap();
        symlink(data.join("songs"), data.join("in")).unwrap();
        symlink(root.join("gone"), data.join("nowhere")).unwrap();
        for (directory, expected) in [
            ("data", Some("data")),
            ("data/songs", Some("data/songs")),
            ("data/new/songs", Some("data/new/songs")),
            ("data/in/new", Some("data/songs/new")),
            ("data/out", None),
            ("data/out/new", None),
            ("data/nowhere", None),
            ("data/new/../../secret", None),
            ("data/songs/../../secret", None),
            ("data/file", None),
            ("data/file/new", None),
            ("data-2", None),
            ("secret", None),
        ] {
            let found = check(
                std::slice::from_ref(&data),
                "directory",
                &root.join(directory),
            );
            assert_eq!(
                found.ok(),
                expected.map(|path| root.join(path)),
                "{directory}"
            );
        }
    }
}
