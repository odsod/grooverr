//! What a player dances and likes, worked out from the scores and hearts in the index.

use grooverr_proto::v1::{PlayerStats, StepsType, player_stats::Level};
use rusqlite::{Connection, OptionalExtension, params};

use crate::server::{
    error::{self, Error},
    row,
};

const LEVELS: &str = "WITH resolved AS (
        SELECT
            chart.steps_type AS steps_type,
            chart.level AS level,
            play.passed AS passed,
            play.score_percent AS percent,
            ifnull(play.play_time, play.receive_time) AS play_time
        FROM play
            JOIN chart ON play.type = 'CHART' AND chart.path = 'charts/' || play.hash
        WHERE play.player = ?1
    ),
    levels AS (
        SELECT
            steps_type,
            level,
            count(*) AS play_count,
            coalesce(sum(passed), 0) AS pass_count,
            max(play_time) AS last_play_time
        FROM resolved
        GROUP BY steps_type, level
    ),
    ranked AS (
        SELECT
            steps_type,
            level,
            percent,
            row_number() OVER (
                PARTITION BY steps_type, level ORDER BY percent
            ) AS place,
            count(*) OVER (PARTITION BY steps_type, level) AS total
        FROM resolved
        WHERE passed
    ),
    medians AS (
        SELECT
            steps_type,
            level,
            avg(percent) AS median
        FROM ranked
        WHERE place IN ((total + 1) / 2, (total + 2) / 2)
        GROUP BY steps_type, level
    )
    SELECT
        levels.steps_type,
        levels.level,
        levels.play_count,
        levels.pass_count,
        levels.last_play_time,
        medians.median
    FROM levels
        LEFT JOIN medians
            ON medians.steps_type = levels.steps_type
            AND medians.level = levels.level
    ORDER BY levels.level, levels.steps_type";

const FAVORITE_SONGS: &str = "SELECT count(DISTINCT song.copies)
    FROM favorite
        JOIN chart ON chart.path = 'charts/' || favorite.target
        JOIN song ON song.id = chart.song
    WHERE favorite.player = ?1 AND favorite.type = 'CHART'";

const TOP_ARTISTS: &str = "WITH liked AS (
        SELECT DISTINCT
            song.copies AS copies,
            song.artist AS artist
        FROM favorite
            JOIN chart ON chart.path = 'charts/' || favorite.target
            JOIN song ON song.id = chart.song
        WHERE favorite.player = ?1 AND favorite.type = 'CHART'
    ),
    played AS (
        SELECT song.artist AS artist
        FROM play
            JOIN chart ON play.type = 'CHART' AND chart.path = 'charts/' || play.hash
            JOIN song ON song.id = chart.song
        WHERE play.player = ?1
    )
    SELECT artist, count(*) AS count
    FROM (
        SELECT artist FROM liked WHERE artist IS NOT NULL AND trim(artist) <> ''
        UNION ALL
        SELECT artist FROM played WHERE artist IS NOT NULL AND trim(artist) <> ''
    )
    GROUP BY artist
    ORDER BY count DESC, artist COLLATE NOCASE, artist
    LIMIT 10";

const LAST_PLAY: &str = "SELECT max(ifnull(play_time, receive_time)) AS last_play_time
    FROM play
    WHERE player = ?1";

/// Reads what a player dances and likes.
///
/// # Errors
///
/// `NOT_FOUND` if the player is not there.
pub fn get(conn: &Connection, path: &str) -> Result<PlayerStats, Error> {
    let player = path
        .strip_suffix("/stats")
        .ok_or_else(|| error::not_found(path))?;
    let sql = "SELECT id FROM player WHERE path = ?";
    let id = conn
        .query_row(sql, [player], |row| row.get::<_, i64>(0))
        .optional()?
        .ok_or_else(|| error::not_found(player))?;
    let levels = levels(conn, id)?;
    let favorite_song_count =
        conn.query_row(FAVORITE_SONGS, params![id], |row| row.get::<_, i64>(0))?;
    let favorite_song_count = i32::try_from(favorite_song_count).unwrap_or(i32::MAX);
    let top_artists = {
        let mut artists = conn.prepare_cached(TOP_ARTISTS)?;
        let artists = artists.query_map(params![id], |row| row.get::<_, String>(0))?;
        artists.collect::<Result<Vec<_>, _>>()?
    };
    let last_play_time = conn.query_row(LAST_PLAY, params![id], |row| {
        row::time(row, "last_play_time")
    })?;
    Ok(PlayerStats {
        path: Some(format!("{player}/stats")),
        player: Some(player.to_owned()),
        levels,
        top_artists,
        favorite_song_count: Some(favorite_song_count),
        last_play_time: last_play_time.into(),
        ..PlayerStats::default()
    })
}

/// The play and pass count and the median of passed plays for each level of the player.
fn levels(conn: &Connection, player: i64) -> Result<Vec<Level>, Error> {
    let mut statement = conn.prepare_cached(LEVELS)?;
    let rows = statement.query_map(params![player], |row| {
        Ok(Level {
            steps_type: Some(row::known::<StepsType>(row, "steps_type")?.into()),
            level: row.get("level")?,
            play_count: Some(row.get::<_, i32>("play_count")?),
            pass_count: Some(row.get::<_, i32>("pass_count")?),
            median_score_percent: row.get("median")?,
            last_play_time: row::time(row, "last_play_time")?.into(),
            ..Level::default()
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
