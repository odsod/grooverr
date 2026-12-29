//! What is wrong with the server itself, and not with one resource, such as a pack that is in two series.

use grooverr_proto::v1::{Problem, problem::Reason};
use rusqlite::Connection;

use crate::server::error::{self, Error};

/// Sets the problems with this key, in place of the older ones. An empty list takes them away. Says if they are other ones now.
///
/// # Errors
///
/// If the database cannot be written.
pub fn set(conn: &Connection, key: &str, problems: &[Problem]) -> Result<bool, Error> {
    if problems.is_empty() {
        let deleted = conn.execute("DELETE FROM server_problem WHERE key = ?", [key])?;
        return Ok(deleted > 0);
    }
    let changed = conn.execute(
        "INSERT INTO server_problem (key, problems) VALUES (?, ?)
            ON CONFLICT (key) DO UPDATE SET problems = excluded.problems WHERE problems <> excluded.problems",
        [key, &to_json(problems)?],
    )?;
    Ok(changed > 0)
}

/// One with only a reason and a message.
#[must_use]
pub fn new(reason: Reason, message: impl Into<String>) -> Problem {
    Problem {
        reason: Some(reason.into()),
        message: Some(message.into()),
        ..Problem::default()
    }
}

/// `STORAGE_FAILED`: a folder is not as it must be. `what` goes on after its name, such as `cannot be read`.
#[must_use]
pub fn storage_failed(folder: &str, what: &str) -> Problem {
    Problem {
        folder: Some(folder.to_owned()),
        ..new(Reason::STORAGE_FAILED, format!("`{folder}` {what}."))
    }
}

/// `SONGS_IGNORED`: the game leaves out songs that are too deep in a pack. `reason` is what DeadSync says.
#[must_use]
pub fn songs_ignored(folder: &str, reason: &str) -> Problem {
    let message = format!(
        "The game leaves out songs in `{folder}`, because they are not directly in the pack. DeadSync says: {reason}. To play them, move them into a pack of their own."
    );
    Problem {
        folder: Some(folder.to_owned()),
        ..new(Reason::SONGS_IGNORED, message)
    }
}

/// `INVALID_FILE`: a file cannot be read, or not all of it.
#[must_use]
pub fn invalid_file(file: &str, what: &str) -> Problem {
    Problem {
        file: Some(file.to_owned()),
        ..new(Reason::INVALID_FILE, format!("`{file}` {what}."))
    }
}

/// For a column `problems`, which [`crate::server::row::problems`] reads.
///
/// # Errors
///
/// Never for a problem of ours.
pub fn to_json(problems: &[Problem]) -> Result<String, Error> {
    serde_json::to_string(problems).map_err(|error| error::internal(&error))
}
