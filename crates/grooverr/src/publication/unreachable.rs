//! Which sites are missing in the catalogue, or are old in it (ADR-0037).

use grooverr_indexers::indexers;
use rusqlite::{Connection, params};

use crate::server::error::{self, Error};

use super::refresh_indexer::lists;

/// The indexers that are on and whose part of the catalogue is missing or old. Their state says why.
///
/// One that works and only has its daily reading is not here, because its last lists are complete.
/// It looks at what the catalogue has, and not at what is saved, because a new answer is not in it at once.
pub(crate) fn unreachable(conn: &Connection, since: &str) -> Result<Vec<String>, Error> {
    let mut statement = conn.prepare(
        "SELECT indexer.path FROM catalogue_site JOIN indexer ON indexer.path = catalogue_site.indexer
            WHERE indexer.enabled = 1
              AND (catalogue_site.read_time IS NULL
                OR catalogue_site.read_time <= ifnull(indexer.refresh_time, '')
                OR (indexer.state <> 'ACTIVE' AND catalogue_site.read_time <= ?))
            ORDER BY indexer.path",
    )?;
    let paths = statement.query_map([since], |row| row.get(0))?;
    Ok(paths.collect::<Result<_, _>>()?)
}

/// Saves how old the lists are that the catalogue has now.
pub(super) fn save_read_times(conn: &Connection) -> Result<(), Error> {
    for info in indexers() {
        let names = serde_json::to_string(&lists(info)).map_err(|error| error::internal(&error))?;
        conn.execute(
            "UPDATE catalogue_site SET read_time = (
                SELECT CASE WHEN count(*) = json_array_length(?2) THEN min(site_answer.read_time) END
                    FROM site_answer JOIN indexer ON indexer.path = site_answer.source
                    WHERE indexer.path = ?1 AND indexer.enabled = 1
                      AND site_answer.query IN (SELECT value FROM json_each(?2)))
                WHERE indexer = ?1",
            params![format!("indexers/{}", info.id), names],
        )?;
    }
    Ok(())
}
