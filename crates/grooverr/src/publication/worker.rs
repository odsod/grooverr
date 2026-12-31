//! The background worker that joins the saved answers into the catalogue (ADR-0037, ADR-0038).

use std::time::Duration;

use grooverr_indexers::indexers;
use rusqlite::{Connection, params};
use tokio::time::sleep;

use crate::app::App;
use crate::server::{caller::Caller, error::Error};

use super::{rebuild, site::lists};
pub(crate) fn unreachable(conn: &Connection, since: &str) -> Result<Vec<String>, Error> {
    let mut found = Vec::new();
    for info in indexers() {
        let path = format!("indexers/{}", info.id);
        let enabled: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM indexer WHERE path = ? AND enabled = 1)",
            [&path],
            |row| row.get(0),
        )?;
        if !enabled {
            continue;
        }
        for query in lists(info) {
            let fresh: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM site_answer JOIN indexer ON indexer.path = site_answer.source WHERE site_answer.source = ? AND site_answer.query = ? AND site_answer.read_time > ? AND site_answer.read_time > ifnull(indexer.refresh_time, ''))",
                params![&path, query, since],
                |row| row.get(0),
            )?;
            if !fresh {
                found.push(path);
                break;
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Joins the saved answers, then pauses so many new answers make few joins.
pub(crate) async fn run(app: &App) -> Result<Option<Duration>, Error> {
    app.db.write(&Caller::server(), |tx, _| rebuild(tx)).await?;
    tokio::select! {
        () = app.signals.stop.cancelled() => {}
        () = sleep(app.config.join_pause) => {}
    }
    Ok(None)
}
