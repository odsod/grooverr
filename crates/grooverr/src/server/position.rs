//! The order of the resources with a `position`: 1 is the first, and there are no gaps (ADR-0057).

use rusqlite::{Connection, params};

use crate::server::error::Error;

/// Moves one row of `table` to a position, and the others make room. One after the end is the last.
///
/// # Errors
///
/// If the database cannot be written.
pub fn move_to(conn: &Connection, table: &str, path: &str, position: i32) -> Result<(), Error> {
    let mut paths = paths(conn, table)?;
    paths.retain(|other| other != path);
    let place = usize::try_from(position - 1).unwrap_or_default();
    paths.insert(place.min(paths.len()), path.to_owned());
    write(conn, table, &paths)
}

/// Closes the gap that a deleted row left.
///
/// # Errors
///
/// If the database cannot be written.
pub fn close_gap(conn: &Connection, table: &str) -> Result<(), Error> {
    write(conn, table, &paths(conn, table)?)
}

fn paths(conn: &Connection, table: &str) -> Result<Vec<String>, Error> {
    let sql = format!("SELECT path FROM {table} ORDER BY position, path");
    let mut statement = conn.prepare(&sql)?;
    let paths = statement.query_map([], |row| row.get(0))?;
    Ok(paths.collect::<Result<_, _>>()?)
}

fn write(conn: &Connection, table: &str, paths: &[String]) -> Result<(), Error> {
    let sql = format!("UPDATE {table} SET position = ? WHERE path = ?");
    let mut update = conn.prepare(&sql)?;
    for (path, position) in paths.iter().zip(1..) {
        update.execute(params![position, path])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_others_make_room() {
        let conn = Connection::open_in_memory().unwrap();
        let sql = "CREATE TABLE song_folder (path TEXT, position INTEGER);
            INSERT INTO song_folder VALUES ('a', 1), ('b', 2), ('c', 3)";
        conn.execute_batch(sql).unwrap();
        let order = || paths(&conn, "song_folder").unwrap().concat();
        for (path, position, expected) in [
            ("c", 1, "cab"),
            ("c", 3, "abc"),
            ("a", 2, "bac"),
            ("a", 2, "bac"),
            ("b", 99, "acb"),
        ] {
            move_to(&conn, "song_folder", path, position).unwrap();
            assert_eq!(order(), expected, "{path} to {position}");
        }
        conn.execute("DELETE FROM song_folder WHERE path = 'a'", [])
            .unwrap();
        close_gap(&conn, "song_folder").unwrap();
        let sql = "SELECT group_concat(path || position, ' ' ORDER BY position) FROM song_folder";
        let left = conn.query_row(sql, [], |row| row.get::<_, String>(0));
        assert_eq!(left.unwrap(), "c1 b2");
    }
}
