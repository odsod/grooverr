//! What is wrong with the server itself, and not with one resource, such as a pack that is in two series.

use grooverr_proto::v1::Problem;
use rusqlite::Connection;

use crate::server::error::{self, Error};

/// Sets the problems with this key, in place of the older ones. An empty list takes them away.
///
/// # Errors
///
/// If the database cannot be written.
pub fn set(conn: &Connection, key: &str, problems: &[Problem]) -> Result<(), Error> {
    if problems.is_empty() {
        conn.execute("DELETE FROM server_problem WHERE key = ?", [key])?;
        return Ok(());
    }
    conn.execute(
        "INSERT INTO server_problem (key, problems) VALUES (?, ?)
            ON CONFLICT (key) DO UPDATE SET problems = excluded.problems",
        [key, &to_json(problems)?],
    )?;
    Ok(())
}

/// For a column `problems`, which [`crate::server::row::problems`] reads.
///
/// # Errors
///
/// Never for a problem of ours.
pub fn to_json(problems: &[Problem]) -> Result<String, Error> {
    serde_json::to_string(problems).map_err(|error| error::internal(&error))
}
