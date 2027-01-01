//! Which sites could not be read lately (ADR-0037).

use grooverr_indexers::indexers;
use rusqlite::{Connection, params};

use crate::server::error::Error;

use super::refresh_indexer::lists;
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
