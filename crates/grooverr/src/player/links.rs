//! Who a player is on sites such as `ArrowCloud` (ADR-0046).

use std::collections::BTreeMap;

use grooverr_proto::v1::{Player, SiteProfile};
use rusqlite::Connection;

use crate::{
    app::App,
    server::error::{self, Error},
    site_profile::{self, changed},
};

/// The players of sites, by the path of the site.
pub type Links = BTreeMap<String, SiteProfile>;

/// Finds the players of sites that a request names.
///
/// # Errors
///
/// `NOT_FOUND` if a site does not have one, `INVALID_FIELD` if two are of one site, and `BLOCKED_BY_PROBLEM` if a site does not answer.
pub async fn fetch(app: &App, paths: &[String]) -> Result<Links, Error> {
    let mut links = Links::new();
    for path in paths {
        let (site, _) = site_profile::parts(path).ok_or_else(|| error::not_found(path))?;
        let player = site_profile::fetch(app, path).await?;
        if links.insert(site.to_owned(), player).is_some() {
            let why =
                format!("It has two players of `{site}`. A player can have one of each site.");
            return Err(error::invalid_field("player.site_profiles", &why));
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
    let mut old = conn.prepare("SELECT site, site_profile FROM player_link WHERE player = ?")?;
    let old = old.query_map([player], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let old = old.collect::<Result<BTreeMap<String, String>, _>>()?;
    let new = links
        .iter()
        .map(|(site, found)| (site.clone(), found.path.clone().unwrap_or_default()));
    if new.clone().eq(old) {
        return Ok(false);
    }
    for found in links.values() {
        site_profile::save(conn, found)?;
    }
    changed::links_of(conn, player)?;
    conn.execute("DELETE FROM player_link WHERE player = ?", [player])?;
    for (site, path) in new {
        let sql = "INSERT INTO player_link (player, site, site_profile) VALUES (?, ?, ?)";
        conn.execute(sql, [player, &site, &path])?;
    }
    changed::links_of(conn, player)?;
    site_profile::forget_others(conn)?;
    Ok(true)
}

/// Lets the workers of the sites look for players to read, and that of the plays for what changed.
pub fn wake(app: &App, player: &Player) {
    app.signals.plays.wake();
    for path in &player.site_profiles {
        site_profile::wake(app, path);
    }
}
