//! When a call made something that is only in files, because a file does not say it (ADR-0021).

use rusqlite::{Connection, OptionalExtension};

use crate::server::{error::Error, time};

/// Something was made now.
///
/// # Errors
///
/// If the database cannot be written.
pub fn set(conn: &Connection, path: &str) -> Result<(), Error> {
    let sql = "INSERT INTO created (path, create_time) VALUES (?, ?)
        ON CONFLICT (path) DO UPDATE SET create_time = excluded.create_time";
    conn.execute(sql, [path, &time::now()])?;
    Ok(())
}

/// It has another name now, and so another path.
///
/// # Errors
///
/// If the database cannot be written.
pub fn rename(conn: &Connection, from: &str, to: &str) -> Result<(), Error> {
    conn.execute(
        "UPDATE OR REPLACE created SET path = ? WHERE path = ?",
        [to, from],
    )?;
    Ok(())
}

/// It is gone. So one with the same name that comes later does not get its time.
///
/// # Errors
///
/// If the database cannot be written.
pub fn remove(conn: &Connection, path: &str) -> Result<(), Error> {
    conn.execute("DELETE FROM created WHERE path = ?", [path])?;
    Ok(())
}

/// When it was made, if a call did.
///
/// # Errors
///
/// If the database cannot be read.
pub fn get(conn: &Connection, path: &str) -> Result<Option<String>, Error> {
    let sql = "SELECT create_time FROM created WHERE path = ?";
    Ok(conn.query_row(sql, [path], |row| row.get(0)).optional()?)
}

/// Those that a call made and that are not known to be gone, such as all `players`. The index can lack them after an upgrade.
///
/// # Errors
///
/// If the database cannot be read.
pub fn list(conn: &Connection, collection: &str) -> Result<Vec<String>, Error> {
    let mut paths = conn.prepare_cached("SELECT path FROM created WHERE path GLOB ? || '/*'")?;
    let paths = paths.query_map([collection], |row| row.get(0))?;
    Ok(paths.collect::<Result<_, _>>()?)
}
