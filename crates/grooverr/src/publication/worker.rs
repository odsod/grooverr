//! The background worker that keeps the catalogue up to date (ADR-0037, ADR-0038).

use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, PoisonError},
    time::Duration,
};

use grooverr_indexers::{Hashes, Packs, RankingList, Want, packs_sheet};
use grooverr_proto::v1::Indexer;
use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    app::App,
    indexer::{self, FetchError, answer},
    ranking, release,
    server::{
        caller::Caller,
        error::{self, Error},
        time,
    },
};

use super::rebuild;

const ARROWCLOUD: &str = "indexers/arrowcloud";

/// The indexers that failed, or whose saved answer is old.
pub(crate) fn unreachable(conn: &Connection, since: &str) -> Result<Vec<String>, Error> {
    let mut statement = conn.prepare(
        "SELECT indexer.path, site_answer.query,
            (site_answer.answer IS NOT NULL AND site_answer.read_time > ?
                AND site_answer.read_time > ifnull(indexer.refresh_time, ''))
        FROM indexer LEFT JOIN site_answer ON site_answer.source = indexer.path
            AND site_answer.query IN ('all-packs', 'newest', 'rankings')
        WHERE indexer.enabled = 1",
    )?;
    let mut good = HashMap::<String, HashSet<String>>::new();
    let rows = statement.query_map([since], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, bool>(2)?,
        ))
    })?;
    for row in rows {
        let (path, query, is_good) = row?;
        let set = good.entry(path).or_default();
        if is_good && let Some(query) = query {
            set.insert(query);
        }
    }
    let mut found = good
        .into_iter()
        .filter_map(|(path, good)| {
            let info = indexer::info_of(&path)?;
            let missing_packs = info.packs != Packs::None && !good.contains(answer::ALL_PACKS);
            let missing_rankings = info.has_rankings && !good.contains("rankings");
            (missing_packs || missing_rankings).then_some(path)
        })
        .collect::<Vec<_>>();
    found.sort();
    Ok(found)
}

fn fresh_answer<T>(result: Result<answer::Answer<T>, FetchError>) -> Result<bool, Error> {
    match result {
        Ok(answer) => Ok(answer.fresh),
        Err(FetchError::Fault(error)) => Err(error),
        Err(_) => Ok(false),
    }
}

async fn fetch_site(app: &App, indexer: &Indexer) -> Result<bool, Error> {
    let Some(path) = indexer.path.as_deref() else {
        return Ok(false);
    };
    let Some(info) = indexer::info_of(path) else {
        return Ok(false);
    };
    let mut fresh = false;
    if info.packs != Packs::None {
        fresh |= fresh_answer(release::ask_one(app, path, Want::AllPacks).await)?;
        fresh |= fresh_answer(release::ask_one(app, path, Want::Newest).await)?;
    }
    if info.has_rankings {
        fresh |= fresh_answer(ranking::load(app, path, info).await)?;
    }
    Ok(fresh)
}

async fn remove_missing(
    app: &App,
    packs: &HashMap<String, String>,
    saved: &HashMap<String, Hashes>,
) -> Result<bool, Error> {
    let remove = saved
        .keys()
        .filter(|id| !packs.contains_key(*id))
        .map(|id| format!("hashes:{id}"))
        .collect::<Vec<_>>();
    if remove.is_empty() {
        return Ok(false);
    }
    app.db
        .write(&Caller::server(), move |tx, _| {
            for query in remove {
                tx.execute(
                    "DELETE FROM site_answer WHERE source = ? AND query = ?",
                    params![ARROWCLOUD, query],
                )?;
            }
            Ok(())
        })
        .await?;
    Ok(true)
}

async fn read_hashes(app: &App, arrowcloud: bool) -> Result<(), Error> {
    if !arrowcloud {
        return Ok(());
    }
    let (rankings, saved) = app
        .db
        .read(|conn| {
            let rankings = answer::saved::<Vec<RankingList>>(conn, ARROWCLOUD, "rankings")?
                .unwrap_or_default();
            Ok((rankings, super::load_hashes(conn)?))
        })
        .await?;
    let Some(packs) = rankings
        .into_iter()
        .find_map(|list| (!list.pack_updates.is_empty()).then_some(list.pack_updates))
    else {
        return Ok(());
    };
    let mut changed = remove_missing(app, &packs, &saved).await?;
    for (id, updated_at) in packs {
        if saved
            .get(&id)
            .is_some_and(|old| old.updated_at == updated_at)
        {
            continue;
        }
        let result = indexer::ask(app, ARROWCLOUD, async |info, _cookie| {
            let hashes = app.indexers.hashes(info.id, &id).await?;
            Ok(Hashes {
                updated_at: updated_at.clone(),
                hashes,
            })
        })
        .await;
        match result {
            Ok(hashes) => {
                answer::remember(app, ARROWCLOUD, &format!("hashes:{id}"), &hashes).await?;
                changed = true;
            }
            Err(FetchError::Site(problem)) => {
                tracing::warn!(
                    %id,
                    ?problem,
                    "the chart hashes of a pack could not be read; the old answer stays"
                );
                break;
            }
            Err(FetchError::NotFound) => {}
            Err(FetchError::Fault(error)) => return Err(error),
        }
    }
    if changed {
        app.db.write(&Caller::server(), |tx, _| rebuild(tx)).await?;
    }
    Ok(())
}

/// Fetches all sites side by side. Each one writes the tables again when it brought something new.
async fn fetch_sites(app: &App, indexers: Vec<Indexer>) -> Result<(), Error> {
    let work = indexers.into_iter().map(|indexer| {
        let app = app.clone();
        async move {
            if fetch_site(&app, &indexer).await? {
                app.db.write(&Caller::server(), |tx, _| rebuild(tx)).await?;
            }
            Ok::<(), Error>(())
        }
    });
    for done in futures_util::future::join_all(work).await {
        done?;
    }
    Ok(())
}

const SHEET_RETRY: Duration = Duration::from_hours(1);

/// The state of the catalogue worker.
#[derive(Debug, Default)]
pub(crate) struct State {
    fingerprint: Option<Vec<(String, i32)>>,
    sheet_failed: Option<std::time::Instant>,
}

async fn sheet_is_fresh(app: &App) -> Result<bool, Error> {
    let since = time::before_now(app.config.site_cache);
    let read = move |conn: &Connection| {
        let read_time = conn
            .query_row(
                "SELECT read_time FROM site_answer WHERE source = ? AND query = ?",
                [packs_sheet::ID, packs_sheet::QUERY],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(read_time.is_some_and(|time| time > since))
    };
    app.db.read(read).await
}

/// Reads the spreadsheet, and makes the tables again when it answered.
async fn fetch_sheet(app: &App) -> Result<bool, Error> {
    let Some(base) = app.config.indexer_sites.get(packs_sheet::ID).cloned() else {
        tracing::warn!(source = packs_sheet::ID, "the spreadsheet has no address");
        return Ok(false);
    };
    match packs_sheet::fetch(&app.indexers, &base, None).await {
        Ok(sheet) => {
            let json = serde_json::to_string(&sheet).map_err(|error| error::internal(&error))?;
            app.db
                .write(&Caller::server(), move |tx, _| {
                    tx.execute(
                        "INSERT OR REPLACE INTO site_answer (source, query, answer, read_time) VALUES (?, ?, ?, ?)",
                        params![
                            packs_sheet::ID,
                            packs_sheet::QUERY,
                            json,
                            time::now()
                        ],
                    )?;
                    rebuild(tx)
                })
                .await?;
            Ok(true)
        }
        Err(failure) => {
            tracing::warn!(
                source = packs_sheet::ID,
                ?failure,
                "the spreadsheet could not be read; the old answer stays"
            );
            Ok(false)
        }
    }
}

/// Runs one round of the catalogue worker, and gives how long to wait until an answer gets old.
pub(crate) async fn run(app: &App, state: &Mutex<State>) -> Result<Option<Duration>, Error> {
    let indexers = app
        .db
        .read(indexer::list)
        .await?
        .into_iter()
        .filter(|indexer| indexer.enabled == Some(true))
        .collect::<Vec<_>>();
    let fingerprint = indexers
        .iter()
        .map(|indexer| {
            (
                indexer.path.clone().unwrap_or_default(),
                indexer.priority.unwrap_or(25),
            )
        })
        .collect::<Vec<_>>();
    let (changed, sheet_due) = {
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        let changed = state.fingerprint.as_ref() != Some(&fingerprint);
        if changed {
            state.fingerprint = Some(fingerprint);
        }
        let due = state
            .sheet_failed
            .is_none_or(|at| at.elapsed() >= SHEET_RETRY);
        (changed, due)
    };
    if changed {
        app.db.write(&Caller::server(), |tx, _| rebuild(tx)).await?;
    }
    let sheet_due = sheet_due && !sheet_is_fresh(app).await?;
    let read_hashes_due = indexers
        .iter()
        .any(|indexer| indexer.path.as_deref() == Some(ARROWCLOUD));
    // To read all pages of a site can take minutes.
    tokio::select! {
        () = app.signals.stop.cancelled() => return Ok(None),
        result = async {
            if sheet_due {
                let read = fetch_sheet(app).await?;
                let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
                state.sheet_failed = (!read).then(std::time::Instant::now);
            }
            fetch_sites(app, indexers).await?;
            read_hashes(app, read_hashes_due).await?;
            Ok::<(), Error>(())
        } => result?,
    }
    let mut wait = next_wait(app).await?;
    if let Some(at) = state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .sheet_failed
    {
        let left = SHEET_RETRY.saturating_sub(at.elapsed());
        wait = wait.min(left);
    }
    Ok(Some(wait.max(Duration::from_secs(1))))
}

async fn next_wait(app: &App) -> Result<Duration, Error> {
    let since = time::before_now(app.config.site_cache);
    let cache = app.config.site_cache;
    let read = move |conn: &Connection| -> Result<Duration, Error> {
        let oldest = conn.query_row(
            "SELECT MIN(read_time) FROM (
                SELECT site_answer.read_time FROM site_answer
                    JOIN indexer ON indexer.path = site_answer.source
                    WHERE indexer.enabled = 1 AND site_answer.query IN ('all-packs', 'newest', 'rankings')
                      AND site_answer.read_time > ? AND site_answer.read_time > ifnull(indexer.refresh_time, '')
                UNION ALL
                SELECT site_answer.read_time FROM site_answer
                    WHERE site_answer.source = ? AND site_answer.query = ? AND site_answer.read_time > ?
            )",
            params![&since, packs_sheet::ID, packs_sheet::QUERY, &since],
            |row| row.get::<_, Option<String>>(0),
        )?;
        let retry = conn.query_row(
            "SELECT MIN(indexer.retry_time) FROM indexer
                WHERE indexer.enabled = 1 AND indexer.state = 'SUSPENDED'
                  AND indexer.retry_time IS NOT NULL",
            [],
            |row| row.get::<_, Option<String>>(0),
        )?;
        let now = jiff::Timestamp::now();
        let left = |text: Option<String>, add: Duration| {
            text.and_then(|text| text.parse::<jiff::Timestamp>().ok())
                .map_or(Duration::MAX, |at| {
                    let at = at.saturating_add(add).unwrap_or(jiff::Timestamp::MAX);
                    Duration::try_from(at.duration_since(now)).unwrap_or(Duration::ZERO)
                })
        };
        let oldest = left(oldest, cache);
        let retry = left(retry, Duration::ZERO);
        let wait = if oldest == Duration::MAX && retry == Duration::MAX {
            cache
        } else {
            oldest.min(retry)
        };
        Ok(wait.max(Duration::from_secs(1)))
    };
    app.db.read(read).await
}
