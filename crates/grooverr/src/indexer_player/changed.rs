//! The charts of our players whose records changed. The plays on them must be made again (ADR-0048).
//!
//! A play comes after a player, so who changes a record only marks its chart here, and `play` does the rest.

use rusqlite::{Connection, params};

use crate::server::error::Error;

/// Marks one chart or course of a player.
pub(crate) fn chart(conn: &Connection, player: &str, hash: &str) -> Result<(), Error> {
    let sql = "INSERT OR IGNORE INTO changed_chart (player, hash) VALUES (?, ?)";
    conn.prepare_cached(sql)?.execute([player, hash])?;
    Ok(())
}

/// Marks all charts that the links of a player bring.
pub(crate) fn links_of(conn: &Connection, player: &str) -> Result<(), Error> {
    let sql = "INSERT OR IGNORE INTO changed_chart (player, hash)
        SELECT player_link.player, indexer_play.hash FROM player_link
            JOIN indexer_play ON indexer_play.player = player_link.indexer_player
        WHERE player_link.player = ?";
    conn.execute(sql, [player])?;
    Ok(())
}

/// Marks a chart for all who are linked to this player of a site.
pub(crate) fn site_play(conn: &Connection, indexer_player: &str, hash: &str) -> Result<(), Error> {
    let sql = "INSERT OR IGNORE INTO changed_chart (player, hash)
        SELECT player, ?2 FROM player_link WHERE indexer_player = ?1";
    conn.prepare_cached(sql)?.execute([indexer_player, hash])?;
    Ok(())
}

/// The next ones, as players and hashes.
pub(crate) fn next(conn: &Connection, limit: usize) -> Result<Vec<(String, String)>, Error> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let sql = "SELECT player, hash FROM changed_chart ORDER BY player, hash LIMIT ?";
    let mut next = conn.prepare_cached(sql)?;
    let next = next.query_map(params![limit], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(next.collect::<Result<_, _>>()?)
}

/// The plays of this chart are made again.
pub(crate) fn done(conn: &Connection, player: &str, hash: &str) -> Result<(), Error> {
    let sql = "DELETE FROM changed_chart WHERE player = ? AND hash = ?";
    conn.prepare_cached(sql)?.execute([player, hash])?;
    Ok(())
}
