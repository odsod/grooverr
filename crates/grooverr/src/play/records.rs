//! Makes the plays of a player from all records of them: score files, plays on sites, and what a user deleted (ADR-0048).
//!
//! No decision is saved. Who changes a record marks its chart, and then all plays of the player on that chart are made again.

use std::{collections::BTreeSet, time::Duration};

use grooverr_core::{
    id,
    play_match::{Record, Source, dances},
};
use grooverr_proto::v1::{
    Play,
    play::{Judgments, Type},
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        row, time,
    },
    site_profile::changed,
};

/// How many charts are done in one transaction, so that others can write in between.
const CHARTS: usize = 500;

/// A record with the values that a play has from it.
struct Found {
    record: Record,
    values: Values,
}

struct Values {
    kind: String,
    /// The title that a site says.
    display_name: Option<String>,
    score_percent: Option<f64>,
    ex_score_percent: Option<f64>,
    hard_ex_score_percent: Option<f64>,
    grade: Option<String>,
    passed: Option<bool>,
    fail_offset_seconds: Option<f64>,
    /// As JSON.
    judgments: Option<String>,
}

/// The work of the worker: makes the plays again whose records changed.
pub async fn run(app: &App) -> Result<Option<Duration>, Error> {
    while !app.signals.stop.is_cancelled() {
        if app.db.read(|conn| changed::next(conn, 1)).await?.is_empty() {
            break;
        }
        let settle = |tx: &Transaction<'_>, _: &mut Changes| settle_some(tx, CHARTS);
        app.db.write(&Caller::server(), settle).await?;
    }
    Ok(None)
}

/// Makes all plays again whose records changed.
pub fn settle(conn: &Connection) -> Result<(), Error> {
    settle_some(conn, usize::MAX)
}

fn settle_some(conn: &Connection, charts: usize) -> Result<(), Error> {
    for (player, hash) in changed::next(conn, charts)? {
        settle_chart(conn, &player, &hash)?;
        changed::done(conn, &player, &hash)?;
    }
    Ok(())
}

/// Makes the plays of a player on one chart or course again.
pub fn settle_chart(conn: &Connection, player: &str, hash: &str) -> Result<(), Error> {
    let sql = "SELECT id FROM player WHERE path = ?";
    let id = conn
        .prepare_cached(sql)?
        .query_row([player], |row| row.get(0));
    // The profile is not there now. When it comes back, its charts are marked again.
    let Some(id) = id.optional()?.map(|id: i64| id) else {
        return Ok(());
    };
    let found = records(conn, id, player, hash)?;
    let records = found.iter().map(|found| found.record.clone());
    let groups = dances(&records.collect::<Vec<_>>());
    conn.prepare_cached("DELETE FROM play WHERE player = ? AND hash = ?")?
        .execute(params![id, hash])?;
    let mut ids = BTreeSet::new();
    for mut group in groups {
        // In the order of the records: the games by their position, and then the sites by their priority.
        group.sort_unstable();
        let dance = group.iter().map(|&index| &found[index]);
        insert(
            conn,
            (id, player),
            hash,
            &dance.collect::<Vec<_>>(),
            &mut ids,
        )?;
    }
    Ok(())
}

/// All records of a player on a chart or course, with the one whose values win first.
fn records(conn: &Connection, id: i64, player: &str, hash: &str) -> Result<Vec<Found>, Error> {
    let mut found = Vec::new();
    let sql = "SELECT score_file.*, score_file.id AS record, NULL AS receive_time, NULL AS display_name, game.path AS game
        FROM score_file JOIN game_profile ON game_profile.id = score_file.profile
            JOIN game ON game.path = game_profile.game
        WHERE game_profile.player = ? AND score_file.hash = ? AND game.plays_enabled ORDER BY game.position, score_file.id";
    let mut files = conn.prepare_cached(sql)?;
    for file in files.query_map(params![id, hash], |row| {
        let id = row.get::<_, i64>("record")?.to_string();
        from_row(row, Source::Game(row.get("game")?), id)
    })? {
        found.push(file?);
    }
    let sql = "SELECT site_play.*, 'CHART' AS type, NULL AS play_time, NULL AS fail_offset_seconds, player_link.site
        FROM player_link
            JOIN site_play ON site_play.player = player_link.site_profile
            JOIN site ON site.path = player_link.site
        WHERE player_link.player = ? AND site_play.hash = ? AND site_play.judgments IS NOT NULL
        ORDER BY site.priority, site.path";
    let mut plays = conn.prepare_cached(sql)?;
    for play in plays.query_map([player, hash], |row| {
        from_row(row, Source::Site(row.get("site")?), row.get("id")?)
    })? {
        found.push(play?);
    }
    let sql = "SELECT *, id AS record, NULL AS display_name, NULL AS score_percent, NULL AS ex_score_percent, NULL AS hard_ex_score_percent,
            NULL AS grade, NULL AS passed, NULL AS fail_offset_seconds
        FROM deleted_play WHERE player = ? AND hash = ?";
    let mut deletions = conn.prepare_cached(sql)?;
    for deletion in deletions.query_map([player, hash], |row| {
        let id = row.get::<_, i64>("record")?.to_string();
        from_row(row, Source::Deletion, id)
    })? {
        found.push(deletion?);
    }
    Ok(found)
}

fn from_row(row: &Row<'_>, source: Source, id: String) -> rusqlite::Result<Found> {
    let milliseconds = |column| -> rusqlite::Result<Option<i64>> {
        let time = row.get::<_, Option<String>>(column)?;
        let time = time.and_then(|time| time.parse::<jiff::Timestamp>().ok());
        Ok(time.map(jiff::Timestamp::as_millisecond))
    };
    let record = Record {
        source,
        id,
        play_ms: milliseconds("play_time")?,
        receive_ms: milliseconds("receive_time")?,
        music_rate: row.get("music_rate")?,
        judgments: row::json::<Judgments>(row, "judgments")?,
    };
    let values = Values {
        kind: row.get("type")?,
        display_name: row.get("display_name")?,
        score_percent: row.get("score_percent")?,
        ex_score_percent: row.get("ex_score_percent")?,
        hard_ex_score_percent: row.get("hard_ex_score_percent")?,
        grade: row.get("grade")?,
        passed: row.get("passed")?,
        fail_offset_seconds: row.get("fail_offset_seconds")?,
        judgments: row.get("judgments")?,
    };
    Ok(Found { record, values })
}

/// Writes the play of one dance, unless a user deleted it.
fn insert(
    conn: &Connection,
    (player, path): (i64, &str),
    hash: &str,
    dance: &[&Found],
    ids: &mut BTreeSet<String>,
) -> Result<(), Error> {
    let is_deleted = |found: &&Found| found.record.source == Source::Deletion;
    let (Some(best), false) = (dance.first(), dance.iter().any(is_deleted)) else {
        return Ok(());
    };
    let (mut games, mut sites) = (Vec::new(), Vec::new());
    for found in dance {
        match &found.record.source {
            Source::Game(game) => games.push(game),
            Source::Site(site) => sites.push(site),
            Source::Deletion => {}
        }
    }
    let play_ms = best.record.play_ms;
    let receive_ms = dance.iter().filter_map(|found| found.record.receive_ms);
    let receive_ms = receive_ms.min();
    let Some(time) = play_ms.or(receive_ms) else {
        return Ok(());
    };
    // Two plays that a site received in the same millisecond need another hash.
    let mut id = play_id(hash, time);
    while !ids.insert(id.clone()) {
        id = play_id(&format!("{hash}\0{}\0{id}", best.record.id), time);
    }
    let text = |milliseconds: Option<i64>| {
        let time = milliseconds.and_then(|time| jiff::Timestamp::from_millisecond(time).ok());
        time.map(time::text)
    };
    let json =
        |paths: &[&String]| serde_json::to_string(paths).map_err(|error| error::internal(&error));
    let values = &best.values;
    let display_name = dance
        .iter()
        .find_map(|found| found.values.display_name.as_ref());
    let sql = "INSERT INTO play
        (path, player, type, hash, play_time, receive_time, games, sites, display_name, score_percent, ex_score_percent,
            hard_ex_score_percent, grade, passed, fail_offset_seconds, music_rate, judgments)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    conn.prepare_cached(sql)?.execute(params![
        format!("{path}/plays/{id}"),
        player,
        values.kind,
        hash,
        text(play_ms),
        text(receive_ms),
        json(&games)?,
        json(&sites)?,
        display_name,
        values.score_percent,
        values.ex_score_percent,
        values.hard_ex_score_percent,
        values.grade,
        values.passed,
        values.fail_offset_seconds,
        best.record.music_rate,
        values.judgments,
    ])?;
    Ok(())
}

/// Remembers that a user deleted this play, so that the copy on a site stays away.
pub fn remember_deleted(
    conn: &Connection,
    player: &str,
    hash: &str,
    play: &Play,
) -> Result<(), Error> {
    let json = play.judgments.as_option().map(serde_json::to_string);
    let json = json.transpose().map_err(|error| error::internal(&error))?;
    let time = |at: Option<&buffa_types::google::protobuf::Timestamp>| {
        at.and_then(crate::site_profile::text_of)
    };
    let kind = play.r#type.and_then(|kind| kind.as_known());
    let sql = "INSERT INTO deleted_play
        (player, type, hash, play_time, receive_time, music_rate, judgments, delete_time)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?)";
    conn.execute(
        sql,
        params![
            player,
            row::name(kind.unwrap_or(Type::CHART)),
            hash,
            time(play.play_time.as_option()),
            time(play.receive_time.as_option()),
            play.music_rate,
            json,
            time::now(),
        ],
    )?;
    Ok(())
}

/// The ID of a play: its date in UTC and a hash of what was played and when.
///
/// A site can bring thousands of plays, so the hash is long enough that no two of a day are the same.
pub fn play_id(hash: &str, milliseconds: i64) -> String {
    let time =
        jiff::Timestamp::from_millisecond(milliseconds).unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    let date = time.to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
    let digest = id::sha256(format!("{hash}\0{milliseconds}").as_bytes());
    format!("{date}-{}", &digest[..12])
}
