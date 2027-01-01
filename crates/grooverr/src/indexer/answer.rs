//! What the sites answered, saved so that a site is not asked the same again too soon (ADR-0009).

use std::{collections::HashMap, sync::Arc, time::Duration};

use grooverr_indexers::{ChartSong, Failure, Info, PackCharts, Provides, SHEET_QUERY, indexers};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Serialize, de::DeserializeOwned};
use tokio::sync::Mutex;

use crate::{
    app::App,
    indexer::{self, FetchError},
    server::{
        caller::Caller,
        error::{self, Error},
        time,
    },
};

/// How long an answer is there for a site that is down.
const KEPT: Duration = Duration::from_hours(30 * 24);

/// The query that gives the bare list of all packs.
pub(crate) const ALL_PACKS: &str = "all-packs";

/// The query that gives the newest packs.
pub(crate) const NEWEST: &str = "newest";

/// An answer is good if it is not older than the setting, and if nobody asked for a new one since.
const GOOD: &str = "read_time > ? AND read_time > ifnull(indexer.refresh_time, '')";

/// One lock for each site, so that the same question at the same time asks the site once.
#[derive(Debug, Clone)]
pub struct Locks(Arc<HashMap<String, Mutex<()>>>);

impl Default for Locks {
    fn default() -> Self {
        let locks = indexers().map(|info| (info.path(), Mutex::default()));
        Self(Arc::new(locks.collect()))
    }
}

/// An answer that was saved now or before.
#[derive(Debug)]
pub(crate) struct Answer<T> {
    pub(crate) value: T,
    /// It should be asked again.
    pub(crate) old: bool,
}

/// Gives the saved answer if it is good, or asks the site and saves what it says. If the site cannot be asked, the old answer is
/// better than none.
pub(crate) async fn get<T: Serialize + DeserializeOwned + Send + 'static>(
    app: &App,
    indexer: &str,
    query: &str,
    call: impl AsyncFnOnce(Info) -> Result<T, Failure>,
) -> Result<Answer<T>, FetchError> {
    let lock = app.locks.0.get(indexer).ok_or(FetchError::NotFound)?;
    let saved = load(app, indexer, query).await?;
    if let Some(good) = saved.filter(|answer| !answer.old) {
        return Ok(good);
    }
    let _only_one = lock.lock().await;
    // Another call can have asked while this one waited.
    let saved = load(app, indexer, query).await?;
    let old = match saved {
        Some(answer) if !answer.old => return Ok(answer),
        old => old,
    };
    match indexer::ask(app, indexer, call).await {
        Ok(value) => {
            remember(app, indexer, query, &value).await?;
            Ok(Answer { value, old: false })
        }
        Err(FetchError::Site(problem)) => old.ok_or(FetchError::Site(problem)),
        Err(error) => Err(error),
    }
}

async fn load<T: DeserializeOwned + Send + 'static>(
    app: &App,
    indexer: &str,
    query: &str,
) -> Result<Option<Answer<T>>, Error> {
    let (indexer, query) = (indexer.to_owned(), query.to_owned());
    let since = time::before_now(app.config.site_cache);
    let read = move |conn: &Connection| {
        let sql = format!(
            "SELECT answer, NOT ({GOOD}) FROM site_answer JOIN indexer ON indexer.path = site_answer.source
                WHERE site_answer.source = ? AND query = ?"
        );
        answer(conn, &sql, [&since, &indexer, &query])
    };
    app.db.read(read).await
}

/// Saves an answer that was asked for another reason than the age of the old one.
pub(crate) async fn remember<T: Serialize>(
    app: &App,
    indexer: &str,
    query: &str,
    value: &T,
) -> Result<(), Error> {
    let json = serde_json::to_string(value).map_err(|error| error::internal(&error))?;
    let catalogue = [ALL_PACKS, NEWEST, SHEET_QUERY].contains(&query)
        || query.starts_with("charts:")
        || query.starts_with("pack:");
    let (indexer, query) = (indexer.to_owned(), query.to_owned());
    let write = move |tx: &Transaction<'_>, _: &mut _| save(tx, &indexer, &query, &json);
    app.db.write(&Caller::server(), write).await?;
    if catalogue {
        app.signals.catalogue.wake();
    }
    Ok(())
}

/// Reads one saved answer of a source, without asking whether it is old.
pub(crate) fn saved<T: DeserializeOwned>(
    conn: &Connection,
    source: &str,
    query: &str,
) -> Result<Option<T>, Error> {
    let json = conn
        .query_row(
            "SELECT answer FROM site_answer WHERE source = ? AND query = ?",
            [source, query],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(json.and_then(|json| serde_json::from_str(&json).ok()))
}

/// Reads all saved answers of a source whose query starts with `prefix`, with the rest of the query.
pub(crate) fn saved_prefix<T: DeserializeOwned>(
    conn: &Connection,
    source: &str,
    prefix: &str,
) -> Result<Vec<(String, T)>, Error> {
    let mut statement = conn.prepare(
        "SELECT query, answer FROM site_answer WHERE source = ? AND query LIKE ? ORDER BY query",
    )?;
    let pattern = format!("{prefix}%");
    let rows = statement.query_map(params![source, pattern], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut found = Vec::new();
    for row in rows {
        let (query, json) = row?;
        let Some(key) = query.strip_prefix(prefix) else {
            continue;
        };
        if let Ok(value) = serde_json::from_str(&json) {
            found.push((key.to_owned(), value));
        }
    }
    Ok(found)
}

/// The saved songs and charts of the packs of a site, with the ID of the pack there. Empty if the site does not give charts.
pub(crate) fn chart_songs(
    conn: &Connection,
    info: &Info,
) -> Result<Vec<(String, Vec<ChartSong>)>, Error> {
    if !info.gives(Provides::CHARTS) {
        return Ok(Vec::new());
    }
    let saved = saved_prefix::<PackCharts>(conn, &info.path(), "charts:")?;
    Ok(saved
        .into_iter()
        .map(|(id, charts)| (id, charts.songs))
        .collect())
}

/// The release with this path, from the newest answer that has it. The list of all packs is left out, because it only has names.
pub(crate) async fn release<T: DeserializeOwned + Send + 'static>(
    app: &App,
    indexer: &str,
    path: &str,
) -> Result<Option<Answer<T>>, Error> {
    let (indexer, path) = (indexer.to_owned(), path.to_owned());
    let since = time::before_now(app.config.site_cache);
    let read = move |conn: &Connection| {
        let sql = format!(
            "SELECT item.value, NOT ({GOOD}) FROM site_answer JOIN indexer ON indexer.path = site_answer.source,
                    json_each(site_answer.answer, '$.releases') AS item
                WHERE site_answer.source = ? AND query <> '{ALL_PACKS}'
                    AND json_type(site_answer.answer, '$.releases') = 'array'
                    AND item.value ->> 'path' = ?
                ORDER BY read_time DESC LIMIT 1"
        );
        answer(conn, &sql, [&since, &indexer, &path])
    };
    app.db.read(read).await
}

/// Reads one answer. One that this version cannot read is not there.
fn answer<T: DeserializeOwned>(
    conn: &Connection,
    sql: &str,
    values: [&String; 3],
) -> Result<Option<Answer<T>>, Error> {
    let row = conn
        .query_row(sql, values, |row| {
            Ok((row.get::<_, String>(0)?, row.get(1)?))
        })
        .optional()?;
    Ok(row.and_then(|(json, old)| {
        let value = serde_json::from_str(&json).ok()?;
        Some(Answer { value, old })
    }))
}

fn save(tx: &Transaction<'_>, indexer: &str, query: &str, json: &str) -> Result<(), Error> {
    let keep = format!("'all-packs', 'newest', '{SHEET_QUERY}'");
    tx.execute(
        &format!(
            "DELETE FROM site_answer WHERE read_time < ? AND query NOT IN ({keep}) AND query NOT LIKE 'charts:%' AND query NOT LIKE 'pack:%' AND query NOT LIKE 'plays:%'"
        ),
        [time::before_now(KEPT)],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO site_answer (source, query, answer, read_time) VALUES (?, ?, ?, ?)",
        params![indexer, query, json, time::now()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_of_a_site_stay_and_an_old_answer_goes() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE site_answer (source TEXT, query TEXT, answer TEXT, read_time TEXT,
                PRIMARY KEY (source, query));",
        )
        .unwrap();
        for query in [
            "all-packs",
            "rankings",
            "newest",
            "sheet",
            "release:pack-1",
            "charts:1",
        ] {
            conn.execute(
                "INSERT INTO site_answer VALUES ('indexers/a', ?1, '[]', '2000-01-01T00:00:00.000Z')",
                [query],
            )
            .unwrap();
        }
        let tx = conn.transaction().unwrap();
        save(&tx, "indexers/a", "search:x", "[]").unwrap();
        let mut statement = tx
            .prepare("SELECT query FROM site_answer ORDER BY query")
            .unwrap();
        let kept = statement
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(
            kept,
            ["all-packs", "charts:1", "newest", "search:x", "sheet",]
        );
    }
}
