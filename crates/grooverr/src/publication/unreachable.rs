//! Which sites are missing in the catalogue, or are old in it (ADR-0037).

use grooverr_sites::sites;
use rusqlite::{Connection, params};

use crate::server::error::{self, Error};

use super::refresh_site::lists;

/// The sites that are on and whose part of the catalogue is missing or old. Their state says why.
///
/// One that works and only has its daily reading is not here, because its last lists are complete.
/// It looks at what the catalogue has, and not at what is saved, because a new answer is not in it at once.
pub(crate) fn unreachable(conn: &Connection, since: &str) -> Result<Vec<String>, Error> {
    let mut statement = conn.prepare(
        "SELECT site.path FROM catalogue_site JOIN site ON site.path = catalogue_site.site
            WHERE site.enabled = 1
              AND (catalogue_site.read_time IS NULL
                OR catalogue_site.read_time <= ifnull(site.refresh_time, '')
                OR (site.state <> 'ACTIVE' AND catalogue_site.read_time <= ?))
            ORDER BY site.path",
    )?;
    let paths = statement.query_map([since], |row| row.get(0))?;
    Ok(paths.collect::<Result<_, _>>()?)
}

/// Saves how old the lists are that the catalogue has now.
pub(super) fn save_read_times(conn: &Connection) -> Result<(), Error> {
    for info in sites() {
        let names = serde_json::to_string(&lists(info)).map_err(|error| error::internal(&error))?;
        conn.execute(
            "UPDATE catalogue_site SET read_time = (
                SELECT CASE WHEN count(*) = json_array_length(?2) THEN min(site_answer.read_time) END
                    FROM site_answer JOIN site ON site.path = site_answer.source
                    WHERE site.path = ?1 AND site.enabled = 1
                      AND site_answer.query IN (SELECT value FROM json_each(?2)))
                WHERE site = ?1",
            params![info.path(), names],
        )?;
    }
    Ok(())
}
