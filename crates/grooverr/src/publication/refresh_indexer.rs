//! Reads what is due of an indexer, one list at a time (ADR-0028).

use std::{collections::HashMap, time::Duration};

use grooverr_indexers::{Failure, Info, PackCharts, Provides, SHEET_QUERY, Want};
use grooverr_proto::v1::{Indexer, Problem, indexer::State};
use rusqlite::{Connection, params};

use crate::{
    app::App,
    indexer::{self, FetchError, answer},
    indexer_player::reading::{self, NextPage},
    publication_stats, release,
    server::{
        error::Error,
        time,
        work::{End, Outcome, Progress},
    },
};

/// One list that a site must read.
pub(crate) enum Reading {
    AllPacks,
    Newest,
    Sheet,
    Charts { id: String, updated_at: String },
    Plays { id: String, expected: i32 },
    Player(NextPage),
}

enum Plan {
    /// A list is due. `requested` if somebody asked for it.
    Reading { reading: Reading, requested: bool },
    /// Nothing is due until then.
    Wait(Option<Duration>),
    /// The site cannot be asked until then, because of these problems.
    Failed(Option<Duration>, Vec<Problem>),
}

/// The lists of a site, in the order that it reads them.
pub(crate) fn lists(info: &Info) -> Vec<&'static str> {
    if info.gives(Provides::EVENTS) {
        return vec![SHEET_QUERY];
    }
    let mut lists = vec![answer::ALL_PACKS];
    if info.gives(Provides::RELEASES) {
        lists.push(answer::NEWEST);
    }
    lists
}

/// Reads all that is due, one list after the other. `next` is when something is due again.
///
/// It ends early when the site cannot be asked now, or the server stops.
///
/// # Errors
///
/// If the database cannot be used, or there is a fault of ours.
pub(crate) async fn run(app: &App, path: &str, progress: &Progress) -> Result<Outcome, Error> {
    let outcome = |end, next| Outcome {
        end,
        songs: None,
        next,
    };
    loop {
        let (reading, requested) = match look(app, path).await? {
            // Without a question in this round, the problems are those of an older one.
            Plan::Failed(wait, problems) if progress.done().started => {
                return Ok(outcome(End::Failed(problems), wait));
            }
            Plan::Wait(wait) | Plan::Failed(wait, _) => return Ok(outcome(End::Done, wait)),
            Plan::Reading { reading, requested } => (reading, requested),
        };
        progress.start(requested);
        tokio::select! {
            () = app.signals.stop.cancelled() => return Ok(outcome(End::Stopped, None)),
            done = read_one(app, path, reading) => if done? {
                progress.add(1);
            },
        }
    }
}

/// Looks again at what is due. So what somebody asked for meanwhile gets its turn.
async fn look(app: &App, path: &str) -> Result<Plan, Error> {
    let (cache, catalogue) = (app.config.site_cache, app.config.catalogue);
    let since = time::before_now(cache);
    let path = path.to_owned();
    app.db
        .read(move |conn| plan(conn, &path, &since, cache, catalogue))
        .await
}

/// Reads one list, and says if it is read. If not, the state of the indexer says why, and how long to wait.
async fn read_one(app: &App, path: &str, reading: Reading) -> Result<bool, Error> {
    match read(app, path, reading).await {
        Ok(()) => Ok(true),
        Err(FetchError::Site(_)) => Ok(false),
        Err(FetchError::NotFound) => {
            let gone = Failure::Changed("The site no longer has one of its lists.".to_owned());
            indexer::record(app, path, Some(&gone)).await?;
            Ok(false)
        }
        Err(FetchError::Fault(error)) => Err(error),
    }
}

fn plan(
    conn: &Connection,
    path: &str,
    since: &str,
    cache: Duration,
    catalogue: bool,
) -> Result<Plan, Error> {
    let Some(info) = grooverr_indexers::info(path) else {
        return Ok(Plan::Wait(None));
    };
    let indexer = indexer::get(conn, path)?;
    let state = indexer.state.and_then(|state| state.as_known());
    if indexer.enabled != Some(true) {
        return Ok(Plan::Wait(None));
    }
    if state == Some(State::FAILED) {
        return Ok(Plan::Failed(None, indexer.problems));
    }
    if let Some(wait) = retry_wait(&indexer) {
        return Ok(Plan::Failed(Some(wait), indexer.problems));
    }
    // Somebody waits for these, and the lists of packs are long.
    if let Some(next) = reading::due(conn, path, since)? {
        let requested = next.requested;
        return Ok(Plan::Reading {
            reading: Reading::Player(next),
            requested,
        });
    }
    let now = jiff::Timestamp::now();
    let left = |read: jiff::Timestamp| {
        let due = read.saturating_add(cache).unwrap_or(jiff::Timestamp::MAX);
        Duration::try_from(due.duration_since(now)).unwrap_or(Duration::ZERO)
    };
    let oldest = reading::oldest(conn, path)?.and_then(|time| time.parse().ok());
    let mut wait = oldest.map(left);
    if !catalogue {
        return Ok(Plan::Wait(wait));
    }
    let mut statement = conn.prepare(
        "SELECT site_answer.query, site_answer.read_time FROM site_answer
            JOIN indexer ON indexer.path = site_answer.source
            WHERE site_answer.source = ? AND site_answer.read_time > ?
              AND site_answer.read_time > ifnull(indexer.refresh_time, '')",
    )?;
    let fresh = statement
        .query_map(params![path, since], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<Result<HashMap<_, _>, _>>()?;
    for query in lists(info) {
        let Some(time) = fresh.get(query) else {
            return Ok(Plan::Reading {
                reading: reading_of(query),
                requested: requested(conn, path, query)?,
            });
        };
        if let Ok(time) = time.parse::<jiff::Timestamp>() {
            let left = left(time);
            wait = Some(wait.map_or(left, |old| old.min(left)));
        }
    }
    if info.gives(Provides::CHARTS)
        && let Some(reading) =
            super::pack_due(conn, path, info.gives(Provides::PLAY_COUNTS), cache)?
    {
        return Ok(Plan::Reading {
            reading,
            requested: false,
        });
    }
    Ok(Plan::Wait(wait))
}

/// If somebody asked for this list since it was read, and it is not only old.
fn requested(conn: &Connection, path: &str, query: &str) -> Result<bool, Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM indexer WHERE path = ?1 AND refresh_time IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM site_answer WHERE source = ?1 AND query = ?2 AND read_time > indexer.refresh_time))";
    Ok(conn.query_row(sql, [path, query], |row| row.get(0))?)
}

fn reading_of(query: &str) -> Reading {
    match query {
        answer::ALL_PACKS => Reading::AllPacks,
        answer::NEWEST => Reading::Newest,
        _ => Reading::Sheet,
    }
}

fn retry_wait(indexer: &Indexer) -> Option<Duration> {
    if indexer.state.and_then(|state| state.as_known()) != Some(State::SUSPENDED) {
        return None;
    }
    let retry = std::time::SystemTime::try_from(indexer.retry_time.as_option()?.clone()).ok()?;
    retry.duration_since(std::time::SystemTime::now()).ok()
}

async fn read(app: &App, path: &str, reading: Reading) -> Result<(), FetchError> {
    match reading {
        Reading::Player(next) => reading::read(app, next).await?,
        Reading::AllPacks => {
            release::ask_one(app, path, Want::AllPacks).await?;
            super::remove_missing_packs(app, path).await?;
        }
        Reading::Newest => drop(release::ask_one(app, path, Want::Newest).await?),
        Reading::Sheet => {
            let sheet = async |info: Info| app.indexers.site(info.id)?.sheet().await;
            answer::get(app, path, SHEET_QUERY, sheet).await?;
        }
        Reading::Charts { id, updated_at } => {
            let charts = async |info: Info| {
                let songs = app.indexers.site(info.id)?.charts(&id).await?;
                Ok(PackCharts { updated_at, songs })
            };
            let pack_charts = indexer::ask(app, path, charts).await?;
            answer::remember(app, path, &format!("charts:{id}"), &pack_charts).await?;
        }
        Reading::Plays { id, expected } => {
            let plays = async |info: Info| {
                let site = app.indexers.site(info.id)?;
                site.plays(&id, publication_stats::since_week(), expected)
                    .await
            };
            let plays = indexer::ask(app, path, plays).await?;
            answer::remember(app, path, &format!("plays:{id}"), &plays).await?;
        }
    }
    Ok(())
}
