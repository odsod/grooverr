//! The small files that DeadSync and grooverr share: profiles, playlists, favorites, scores and courses.
//!
//! Somebody can change them at any time, and a network disk does not say so. So a worker looks at all of them every 30
//! seconds. Each kind of file has a function `read_files` that brings its part of the index up to date. It takes the lock, so
//! that no call changes a file meanwhile, and the players if the files are theirs.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use grooverr_proto::v1::Problem;
use rusqlite::Connection;

use crate::server::{error::Error, problems, row};

/// What such a function found.
#[derive(Debug, Default)]
pub struct Found {
    /// If something is different now, so that a projection can have other songs.
    pub changed: bool,
    /// What is wrong, each with the path of its player.
    pub player_problems: Vec<(String, Problem)>,
}

impl Found {
    /// Both together.
    pub fn add(&mut self, other: Self) {
        self.changed |= other.changed;
        self.player_problems.extend(other.player_problems);
    }
}

/// Sets what is wrong with one kind of these files, such as `players`, and not with those of one player. Says if it is something
/// else now.
///
/// # Errors
///
/// If the database cannot be written.
pub fn set_problems(conn: &Connection, kind: &str, found: &[Problem]) -> Result<bool, Error> {
    problems::set(conn, &format!("small-files/{kind}"), found)
}

/// What [`set_problems`] has set. While there is something, the index can lack playlists and hearts, so nothing may go because of
/// them.
///
/// # Errors
///
/// If the database cannot be read.
pub fn problems(conn: &Connection) -> Result<Vec<Problem>, Error> {
    let sql = "SELECT problems FROM server_problem WHERE key GLOB 'small-files/*' ORDER BY key";
    let mut kinds = conn.prepare_cached(sql)?;
    let kinds = kinds.query_map([], row::problems)?;
    Ok(kinds.collect::<Result<Vec<_>, _>>()?.concat())
}

/// What is in a folder, sorted by name, so that the same thing comes first each time. Nothing if there is no such folder.
///
/// # Errors
///
/// If it is there and cannot be read.
pub fn list(folder: &Path) -> io::Result<Option<Vec<PathBuf>>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        entries => entries?,
    };
    let entries = entries.map(|entry| Ok(entry?.path()));
    let mut entries = entries.collect::<io::Result<Vec<_>>>()?;
    entries.sort();
    Ok(Some(entries))
}

/// A folder in the one of a player, such as `playlists`. DeadSync does not look at capitals. If it is not there, this is its
/// name.
///
/// # Errors
///
/// If the folder of the player cannot be read.
pub fn child(folder: &Path, name: &str) -> io::Result<PathBuf> {
    let exact = folder.join(name);
    if exact.is_dir() {
        return Ok(exact);
    }
    let entries = list(folder)?.unwrap_or_default();
    let is_child = |path: &PathBuf| {
        let found = path.file_name().and_then(OsStr::to_str);
        found.is_some_and(|found| found.eq_ignore_ascii_case(name)) && path.is_dir()
    };
    Ok(entries.into_iter().find(is_child).unwrap_or(exact))
}
