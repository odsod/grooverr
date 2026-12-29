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

/// `STORAGE_FAILED`: a folder is not as it must be. `what` goes on after its name, such as `cannot be read`.
#[must_use]
pub fn storage_failed(folder: &str, what: &str) -> Problem {
    Problem {
        reason: Some(Reason::STORAGE_FAILED.into()),
        message: Some(format!("`{folder}` {what}.")),
        folder: Some(folder.to_owned()),
        ..Problem::default()
    }
}

/// `INVALID_FILE`: a file cannot be read, or not all of it.
#[must_use]
pub fn invalid_file(file: &str, what: &str) -> Problem {
    Problem {
        reason: Some(Reason::INVALID_FILE.into()),
        message: Some(format!("`{file}` {what}.")),
        file: Some(file.to_owned()),
        ..Problem::default()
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
