//! Who a player is on sites such as `ArrowCloud` (ADR-0046).

use std::collections::BTreeMap;

use grooverr_proto::v1::{IndexerPlayer, Player};
use rusqlite::Connection;

use crate::{
    app::App,
    indexer_player::{self, changed},
    server::error::{self, Error},
};

/// The players of sites, by the path of their indexer.
pub type Links = BTreeMap<String, IndexerPlayer>;

/// Finds the players of sites that a request names.
///
/// # Errors
///
/// `NOT_FOUND` if a site does not have one, `INVALID_FIELD` if two are of one site, and `BLOCKED_BY_PROBLEM` if a site does not answer.
pub async fn fetch(app: &App, paths: &[String]) -> Result<Links, Error> {
    let mut links = Links::new();
    for path in paths {
        let (indexer, _) = indexer_player::parts(path).ok_or_else(|| error::not_found(path))?;
        let player = indexer_player::fetch(app, path).await?;
        if links.insert(indexer.to_owned(), player).is_some() {
            let why = format!(
                "It has two players of `{indexer}`. A player can have one of each indexer."
            );
            return Err(error::invalid_field("player.indexer_players", &why));
        }
    }
    Ok(links)
}

/// Sets the links of a player, and says if they are different now.
///
/// # Errors
///
/// If the database cannot be written.
pub fn save(conn: &Connection, player: &str, links: &Links) -> Result<bool, Error> {
    let mut old =
        conn.prepare("SELECT indexer, indexer_player FROM player_link WHERE player = ?")?;
    let old = old.query_map([player], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let old = old.collect::<Result<BTreeMap<String, String>, _>>()?;
    let new = links
        .iter()
        .map(|(indexer, found)| (indexer.clone(), found.path.clone().unwrap_or_default()));
    if new.clone().eq(old) {
        return Ok(false);
    }
    for found in links.values() {
        indexer_player::save(conn, found)?;
    }
    changed::links_of(conn, player)?;
    conn.execute("DELETE FROM player_link WHERE player = ?", [player])?;
    for (indexer, path) in new {
        let sql = "INSERT INTO player_link (player, indexer, indexer_player) VALUES (?, ?, ?)";
        conn.execute(sql, [player, &indexer, &path])?;
    }
    changed::links_of(conn, player)?;
    indexer_player::forget_others(conn)?;
    Ok(true)
}

/// Lets the workers of the sites look for players to read, and that of the plays for what changed.
pub fn wake(app: &App, player: &Player) {
    app.signals.plays.wake();
    for path in &player.indexer_players {
        indexer_player::wake(app, path);
    }
}
