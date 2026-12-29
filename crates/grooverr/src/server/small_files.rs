//! The small files that DeadSync and grooverr share: profiles, playlists, favorites, scores and courses.
//!
//! Somebody can change them at any time, and a network disk does not say so. So a worker looks at all of them every 30
//! seconds. Each kind of file has a function `read_files` that brings its part of the index up to date. It takes the lock, so
//! that no call changes a file meanwhile, and the players if the files are theirs.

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

/// All that is wrong with these files: of the server, of each player, and of each course. While there is something, the index can
/// lack playlists, hearts and courses, so nothing may go because of them.
///
/// # Errors
///
/// If the database cannot be read.
pub fn problems(conn: &Connection) -> Result<Vec<Problem>, Error> {
    let sql = "SELECT problems FROM server_problem WHERE key GLOB 'small-files/*'
        UNION ALL SELECT problems FROM player WHERE problems <> '[]'
        UNION ALL SELECT problems FROM course WHERE problems <> '[]'";
    let mut found = conn.prepare_cached(sql)?;
    let found = found.query_map([], row::problems)?;
    Ok(found.collect::<Result<Vec<_>, _>>()?.concat())
}
