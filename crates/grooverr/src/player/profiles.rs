//! The profiles that a player has in the games, and which player each profile belongs to (ADR-0055).

use std::path::PathBuf;

use grooverr_proto::v1::game::Type;
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    game,
    server::{
        error::{self, Error},
        files::NotWritable,
        row,
    },
    site_profile::changed,
};

const SELECT: &str = "SELECT profile.id, profile.path, profile.game, player.path AS player, profile.folder, game.type
    FROM game_profile profile
        JOIN player ON player.id = profile.player
        JOIN game ON game.path = profile.game";

/// A profile, and where its files are.
#[derive(Debug, Clone)]
pub struct Profile {
    /// The ID in the database.
    pub id: i64,
    /// Such as `games/deadsync-1ab2c3/profiles/{guid}`.
    pub path: String,
    /// The path of its game.
    pub game: String,
    /// The path of its player.
    pub player: String,
    /// The folder with its files.
    pub folder: PathBuf,
    /// Which game wrote the files.
    pub kind: Type,
}

impl Profile {
    /// Says why Grooverr cannot write in it, if it cannot.
    ///
    /// # Errors
    ///
    /// It is read-only, or there is a fault.
    pub fn check_writable(&self) -> Result<(), NotWritable> {
        game::check_writable(self.kind, &self.folder)
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Profile> {
    Ok(Profile {
        id: row.get("id")?,
        path: row.get("path")?,
        game: row.get("game")?,
        player: row.get("player")?,
        folder: row.get::<_, String>("folder")?.into(),
        kind: row::known(row, "type")?,
    })
}

/// Those of a player, by the position of their games.
///
/// # Errors
///
/// `NOT_FOUND` if there is no such player.
pub fn profiles_of(conn: &Connection, player: &str) -> Result<Vec<Profile>, Error> {
    let found = select(conn, "player.path = ?", &[player])?;
    if found.is_empty() {
        return Err(error::not_found(player));
    }
    Ok(found)
}

/// Those in a game.
///
/// # Errors
///
/// If the database cannot be read.
pub fn profiles_in(conn: &Connection, game: &str) -> Result<Vec<Profile>, Error> {
    select(conn, "profile.game = ?", &[game])
}

/// Those of all players.
///
/// # Errors
///
/// If the database cannot be read.
pub fn profiles(conn: &Connection) -> Result<Vec<Profile>, Error> {
    select(conn, "true", &[])
}

fn select(conn: &Connection, condition: &str, values: &[&str]) -> Result<Vec<Profile>, Error> {
    let sql = format!("{SELECT} WHERE {condition} ORDER BY game.position, profile.path");
    let mut found = conn.prepare_cached(&sql)?;
    let found = found.query_map(rusqlite::params_from_iter(values), from_row)?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// Those that Grooverr can write in.
///
/// # Errors
///
/// `READ_ONLY` or `BLOCKED_BY_PROBLEM` if there is none.
pub fn writable(profiles: Vec<Profile>) -> Result<Vec<Profile>, Error> {
    let mut writable = Vec::new();
    let mut why_not = None;
    for profile in profiles {
        match profile.check_writable() {
            Ok(()) => writable.push(profile),
            Err(why) => why_not = why_not.or(Some(why)),
        }
    }
    match why_not {
        Some(why) if writable.is_empty() => Err(why.into()),
        _ => Ok(writable),
    }
}

/// The player that a profile belongs to. One that is seen for the first time comes to the player that has the same `Guid` in
/// another game, because it is a copy.
pub(super) fn owner(conn: &Connection, profile: &str) -> Result<String, Error> {
    let (_, guid) = parts(profile);
    let sql = "SELECT player FROM profile_player LEFT JOIN game ON profile_player.profile GLOB game.path || '/*'
        WHERE profile = ?1 OR profile GLOB 'games/*/profiles/' || ?2
        ORDER BY profile = ?1 DESC, game.position IS NULL, game.position LIMIT 1";
    let mut known = conn.prepare_cached(sql)?;
    let known = known.query_row([profile, guid], |row| row.get(0));
    let player = known.optional()?;
    let player = player.unwrap_or_else(|| format!("players/{guid}"));
    conn.execute(
        "INSERT OR IGNORE INTO profile_player (profile, player) VALUES (?, ?)",
        [profile, &player],
    )?;
    Ok(player)
}

/// A path for a player that only this profile has: the one of its `Guid`, if nobody else has that.
///
/// # Errors
///
/// If the database cannot be read.
pub fn own_player(conn: &Connection, profile: &str) -> Result<String, Error> {
    let (game, guid) = parts(profile);
    let sql = "SELECT EXISTS (SELECT 1 FROM profile_player WHERE player = ? AND profile <> ?)";
    let mut path = format!("players/{guid}");
    for number in 1.. {
        if !conn.query_row(sql, [&path, profile], |row| row.get(0))? {
            break;
        }
        path = match number {
            1 => format!("players/{guid}-{game}"),
            _ => format!("players/{guid}-{game}-{number}"),
        };
    }
    Ok(path)
}

/// The IDs of the game and of the profile in a path.
fn parts(profile: &str) -> (&str, &str) {
    let parts = profile.strip_prefix("games/");
    let parts = parts.and_then(|rest| rest.split_once("/profiles/"));
    parts.expect("the path of a profile")
}

/// Gives a profile to a player. All plays of both players are made again.
///
/// # Errors
///
/// If the database cannot be written.
pub fn give(conn: &Connection, profile: &str, player: &str) -> Result<(), Error> {
    let sql = "SELECT player FROM profile_player WHERE profile = ?";
    let old = conn.query_row(sql, [profile], |row| row.get::<_, String>(0))?;
    changed::profile(conn, profile)?;
    conn.execute(
        "UPDATE profile_player SET player = ? WHERE profile = ?",
        [player, profile],
    )?;
    let sql = "INSERT OR IGNORE INTO player (path, display_name, initials, update_time)
        SELECT ?, player.display_name, player.initials, player.update_time
        FROM game_profile JOIN player ON player.id = game_profile.player WHERE game_profile.path = ?";
    conn.execute(sql, [player, profile])?;
    let sql =
        "UPDATE game_profile SET player = (SELECT id FROM player WHERE path = ?) WHERE path = ?";
    conn.execute(sql, [player, profile])?;
    changed::profile(conn, profile)?;
    settle(conn)?;
    // A player who is gone leaves what they deleted to the one who has their profile now. Else a file that a sync brings back
    // would show it again.
    let sql = "UPDATE deleted_play SET player = ?1
        WHERE player = ?2 AND NOT EXISTS (SELECT 1 FROM player WHERE path = ?2)";
    conn.execute(sql, [player, &old])?;
    Ok(())
}

/// Makes the players from their profiles. Call it after a profile or the order of the games changed.
///
/// # Errors
///
/// If the database cannot be written.
pub fn settle(conn: &Connection) -> Result<(), Error> {
    // When it was made stays known: with the same `Guid`, it is the same player that comes back.
    let sql = "DELETE FROM player WHERE id NOT IN (SELECT player FROM game_profile)";
    conn.execute(sql, [])?;
    let sql = "UPDATE player SET display_name = first.display_name, initials = first.initials, update_time = first.update_time
        FROM (SELECT profile.player, profile.display_name, profile.initials,
                max(profile.file_time) OVER (PARTITION BY profile.player) AS update_time,
                row_number() OVER (PARTITION BY profile.player
                    ORDER BY profile.writable DESC, game.position, profile.path) AS place
            FROM game_profile profile JOIN game ON game.path = profile.game) first
        WHERE first.player = player.id AND first.place = 1 AND (player.display_name, player.initials, player.update_time)
            IS NOT (first.display_name, first.initials, first.update_time)";
    conn.execute(sql, [])?;
    Ok(())
}
