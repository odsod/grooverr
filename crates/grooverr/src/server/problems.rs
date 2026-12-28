//! What is wrong with the server itself, and not with one resource, such as a pack that is in two series.

use grooverr_proto::v1::Problem;
use rusqlite::Connection;

use crate::server::error::{self, Error};

/// Sets the problem with this key, in place of an older one.
///
/// # Errors
///
/// If the database cannot be written.
pub fn set(conn: &Connection, key: &str, problem: &Problem) -> Result<(), Error> {
    let problem = serde_json::to_string(problem).map_err(|error| error::internal(&error))?;
    conn.execute(
        "INSERT INTO server_problem (key, problem) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET problem = excluded.problem",
        [key, &problem],
    )?;
    Ok(())
}

/// Takes the problem with this key away, if there is one.
///
/// # Errors
///
/// If the database cannot be written.
pub fn clear(conn: &Connection, key: &str) -> Result<(), Error> {
    conn.execute("DELETE FROM server_problem WHERE key = ?", [key])?;
    Ok(())
}
