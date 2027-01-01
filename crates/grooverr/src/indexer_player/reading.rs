//! Reads what the chosen players of a site played, one page at a time, the last received first. The worker of the site calls it.
//!
//! A reading goes back to the end of the last one that was complete, and its next page is saved. So a stop leaves no gap.

use std::time::Duration;

use grooverr_indexers::{PlayerPlays, RecordedPlay};
use grooverr_proto::v1::problem::Reason;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::{changed, parts, save, text_of};
use crate::{
    app::App,
    indexer::{self, FetchError},
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        problems, row, time,
    },
};

/// How often all plays are read again at most, if the site says another number of them than there are here.
const FULL_EVERY: Duration = Duration::from_hours(7 * 24);

/// A page that a site must read.
pub(crate) struct NextPage {
    path: String,
    page: i32,
    /// Somebody asked for it, with `RefreshIndexerPlayer`.
    pub(crate) requested: bool,
}

/// The next page of a player of this site. First come those whose reading starts, because their first page has what is new.
pub(crate) fn due(
    conn: &Connection,
    indexer: &str,
    since: &str,
) -> Result<Option<NextPage>, Error> {
    let sql = "SELECT path, ifnull(next_page, 1) AS page,
            ifnull(refresh_time > ifnull(start_time, ''), 0) AS requested FROM indexer_player
        WHERE path GLOB ?1 || '/players/*'
          AND (next_page IS NOT NULL OR start_time IS NULL OR start_time <= ?2 OR refresh_time > start_time)
        ORDER BY page > 1, start_time, path LIMIT 1";
    let due = conn.query_row(sql, [indexer, since], |row| {
        Ok(NextPage {
            path: row.get(0)?,
            page: row.get(1)?,
            requested: row.get(2)?,
        })
    });
    Ok(due.optional()?)
}

/// When the next reading of a player of this site started last, if there is one.
pub(crate) fn oldest(conn: &Connection, indexer: &str) -> Result<Option<String>, Error> {
    let sql = "SELECT min(start_time) FROM indexer_player WHERE path GLOB ? || '/players/*'";
    Ok(conn.query_row(sql, [indexer], |row| row.get(0))?)
}

/// Reads a page, and saves it.
pub(crate) async fn read(app: &App, next: NextPage) -> Result<(), FetchError> {
    let NextPage { path, page, .. } = next;
    let (indexer, id) = parts(&path).ok_or(FetchError::NotFound)?;
    let asked = indexer::ask(app, indexer, async |info| {
        app.indexers.site(info.id)?.player_plays(id, page).await
    });
    let start_time = time::now();
    match asked.await {
        Ok(found) => {
            let save = move |tx: &Transaction<'_>, _: &mut Changes| {
                save_page(tx, &path, page, &found, &start_time)
            };
            app.db.write(&Caller::server(), save).await?;
            app.signals.plays.wake();
        }
        Err(FetchError::NotFound) => {
            let save =
                move |tx: &Transaction<'_>, _: &mut Changes| set_missing(tx, &path, &start_time);
            app.db.write(&Caller::server(), save).await?;
        }
        Err(failure) => return Err(failure),
    }
    Ok(())
}

/// What was read stays. The site is asked again after a day, because it costs little.
fn set_missing(conn: &Connection, path: &str, start_time: &str) -> Result<(), Error> {
    let what = "The site does not have this player any more. What was read before is still here.";
    let problem = problems::new(Reason::INDEXER_PLAYER_MISSING, what);
    let sql =
        "UPDATE indexer_player SET problems = ?, next_page = NULL, start_time = ? WHERE path = ?";
    conn.execute(
        sql,
        params![problems::to_json(&[problem])?, start_time, path],
    )?;
    Ok(())
}

/// How far the reading of a player is.
struct Progress {
    /// Goes back to the oldest play, and not only to those of the last reading.
    full: bool,
    /// The last play of the last complete reading.
    read_until: Option<String>,
    full_read_time: Option<String>,
    /// The number of this reading. Each play has that of the last one that saw it.
    reading: i64,
}

fn save_page(
    conn: &Connection,
    path: &str,
    page: i32,
    found: &PlayerPlays,
    start_time: &str,
) -> Result<(), Error> {
    if page == 1 {
        let sql = "UPDATE indexer_player SET start_time = ?, reading = reading + 1, full = full OR read_time IS NULL
            WHERE path = ?";
        conn.execute(sql, [start_time, path])?;
    }
    let sql = "SELECT full, read_until, full_read_time, reading FROM indexer_player WHERE path = ?";
    let progress = conn.query_row(sql, [path], |row| {
        Ok(Progress {
            full: row.get(0)?,
            read_until: row.get(1)?,
            full_read_time: row.get(2)?,
            reading: row.get(3)?,
        })
    });
    // Nobody chooses the player any more.
    let Some(progress) = progress.optional()? else {
        return Ok(());
    };
    save(conn, &found.player)?;
    let sql = "UPDATE indexer_player SET problems = '[]' WHERE path = ? AND problems <> '[]'";
    conn.execute(sql, [path])?;
    let mut oldest = None;
    for play in &found.plays {
        let time = save_play(conn, path, progress.reading, play)?;
        oldest = Some(oldest.map_or(time.clone(), |oldest: String| oldest.min(time)));
    }
    let is_back = !progress.full && oldest.is_some_and(|oldest| Some(oldest) < progress.read_until);
    if found.has_next_page && !is_back {
        let sql = "UPDATE indexer_player SET next_page = ? WHERE path = ?";
        conn.execute(sql, params![page + 1, path])?;
        return Ok(());
    }
    finish(conn, path, &progress, found.player.play_count)
}

/// The reading is complete. If the site says another number of plays, something was deleted there, and the next one reads them all.
fn finish(
    conn: &Connection,
    path: &str,
    progress: &Progress,
    play_count: Option<i32>,
) -> Result<(), Error> {
    let now = time::now();
    if progress.full {
        let sql = "DELETE FROM indexer_play WHERE player = ? AND reading < ? RETURNING hash";
        let mut gone = conn.prepare(sql)?;
        let gone = gone.query_map(params![path, progress.reading], |row| row.get(0))?;
        for hash in gone.collect::<Result<Vec<String>, _>>()? {
            changed::site_play(conn, path, &hash)?;
        }
    }
    let sql = "SELECT count(*), max(receive_time) FROM indexer_play WHERE player = ?";
    let (count, last) = conn.query_row(sql, [path], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
    })?;
    let full_read_time = if progress.full {
        Some(&now)
    } else {
        progress.full_read_time.as_ref()
    };
    let differs = play_count.is_some_and(|play_count| i64::from(play_count) != count);
    let again = differs && full_read_time.is_none_or(|time| *time < time::before_now(FULL_EVERY));
    let sql = "UPDATE indexer_player
        SET read_time = ?, read_until = ?, full_read_time = ?, full = ?, next_page = ? WHERE path = ?";
    conn.execute(
        sql,
        params![now, last, full_read_time, again, again.then_some(1), path],
    )?;
    Ok(())
}

/// Saves a play, and gives the time at which the site received it.
fn save_play(
    conn: &Connection,
    player: &str,
    reading: i64,
    found: &RecordedPlay,
) -> Result<String, Error> {
    let play = &found.play;
    let receive_time = play.receive_time.as_option().and_then(text_of);
    let receive_time = receive_time.ok_or_else(|| error::internal(&"a play has no time"))?;
    let judgments = play
        .judgments
        .as_option()
        .map(serde_json::to_string)
        .transpose();
    let judgments = judgments.map_err(|error| error::internal(&error))?;
    let steps_type = play
        .steps_type
        .and_then(|value| value.as_known())
        .map(row::name);
    let grade = play.grade.and_then(|value| value.as_known()).map(row::name);
    let sql = "INSERT OR REPLACE INTO indexer_play
        (player, id, reading, hash, receive_time, display_name, artist, steps_type, level, score_percent, ex_score_percent,
            hard_ex_score_percent, grade, passed, music_rate, judgments)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    conn.prepare_cached(sql)?.execute(params![
        player,
        found.id,
        reading,
        found.hash,
        receive_time,
        play.display_name,
        found.artist,
        steps_type,
        play.level,
        play.score_percent,
        play.ex_score_percent,
        play.hard_ex_score_percent,
        grade,
        play.passed,
        play.music_rate,
        judgments,
    ])?;
    changed::site_play(conn, player, &found.hash)?;
    Ok(receive_time)
}
