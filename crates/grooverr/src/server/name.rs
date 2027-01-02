//! The names of what somebody adds with a directory: a game or a song folder (ADR-0056). No two of a table have the same one.

use std::path::Path;

use grooverr_core::id;
use rusqlite::{Connection, OptionalExtension};

use crate::server::error::{self, Error};

/// Says if nobody else in `table` has the name.
///
/// # Errors
///
/// `ALREADY_EXISTS`.
pub fn check(
    conn: &Connection,
    table: &str,
    name: &str,
    own_path: Option<&str>,
) -> Result<(), Error> {
    match path_with(conn, table, name)? {
        Some(other) if Some(other.as_str()) != own_path => Err(error::already_exists(&other)),
        _ => Ok(()),
    }
}

/// The name, with a number if another one has it.
///
/// # Errors
///
/// If the database cannot be read.
pub fn free(conn: &Connection, table: &str, name: &str) -> Result<String, Error> {
    let mut free = name.to_owned();
    for number in 2.. {
        if path_with(conn, table, &free)?.is_none() {
            break;
        }
        free = format!("{name} {number}");
    }
    Ok(free)
}

/// A path in `collection`, such as `games`, made from the name. One that had this name before can still have the path.
///
/// # Errors
///
/// If the database cannot be read.
pub fn free_path(
    conn: &Connection,
    table: &str,
    collection: &str,
    name: &str,
    directory: &Path,
) -> Result<String, Error> {
    let path = format!("{collection}/{}", id::from_name(name));
    let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE path = ?)");
    if conn.query_row(&sql, [&path], |row| row.get(0))? {
        let id = id::from_name_and(name, &directory.display().to_string());
        return Ok(format!("{collection}/{id}"));
    }
    Ok(path)
}

fn path_with(conn: &Connection, table: &str, name: &str) -> Result<Option<String>, Error> {
    let sql = format!("SELECT path FROM {table} WHERE display_name = ?");
    let path = conn.query_row(&sql, [name], |row| row.get(0));
    Ok(path.optional()?)
}
