//! Once, for the databases from before ADR-0051: what was an indexer is a site. It is deleted when it has run (ADR-0026).

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use rusqlite::Connection;

/// The old and new names of tables, and of columns in the tables with their new names.
const TABLES: &[(&str, &str)] = &[
    ("indexer", "site"),
    ("indexer_player", "site_player"),
    ("indexer_play", "site_play"),
];
const COLUMNS: &[(&str, &str, &str)] = &[
    ("site_player", "site_url", "page_url"),
    ("player_link", "indexer", "site"),
    ("player_link", "indexer_player", "site_player"),
];

/// Columns with a path, such as `indexers/arrowcloud/players/1`.
const PATHS: &[(&str, &str)] = &[
    ("site", "path"),
    ("site_player", "path"),
    ("site_play", "player"),
    ("player_link", "site"),
    ("player_link", "site_player"),
    ("site_answer", "source"),
    ("download", "release"),
    ("origin", "release"),
    ("job", "resource"),
    ("activity_change", "resource"),
];

/// Columns with the name of a call or a type, or with JSON that has names and paths of the schema, and what to replace in them.
const TEXTS: &[(&str, &str, &str, &str)] = &[
    ("activity", "method", "Indexer", "Site"),
    ("job", "type", "INDEXER_", "SITE_"),
    (
        "activity_change",
        "fields",
        "\"indexer_players\"",
        "\"site_players\"",
    ),
    ("site_answer", "answer", "\"indexers/", "\"sites/"),
    ("site_answer", "answer", "\"siteUrl\"", "\"pageUrl\""),
    ("site", "problems", "\"INDEXER_", "\"SITE_"),
    ("site_player", "problems", "\"INDEXER_", "\"SITE_"),
    ("download", "problems", "\"INDEXER_", "\"SITE_"),
    ("job", "problems", "\"INDEXER_", "\"SITE_"),
];

/// Gives another database like the copy, but with the new names, if the copy has the old ones. The copy stays as it is, because the
/// older version can go back to it.
pub(super) fn renamed(copy: &Path) -> Result<Option<PathBuf>> {
    if !has(&Connection::open(copy)?, "indexer", "path")? {
        return Ok(None);
    }
    let file = copy.with_extension("renamed");
    // A hard stop can have left one.
    if file.exists() {
        fs::remove_file(&file)?;
    }
    // It keeps the permissions, so nobody else can read it.
    fs::copy(copy, &file)?;
    rename(&Connection::open(&file)?).context("cannot give the sites their new names")?;
    Ok(Some(file))
}

/// An older database can lack some of it.
fn rename(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", false)?;
    conn.execute_batch("BEGIN")?;
    for (old, new) in TABLES {
        if has(conn, old, "path")? || has(conn, old, "player")? {
            conn.execute_batch(&format!("ALTER TABLE {old} RENAME TO {new}"))?;
        }
    }
    for (table, old, new) in COLUMNS {
        if has(conn, table, old)? {
            conn.execute_batch(&format!("ALTER TABLE {table} RENAME COLUMN {old} TO {new}"))?;
        }
    }
    for (table, column) in PATHS {
        if has(conn, table, column)? {
            let sql = format!(
                "UPDATE {table} SET {column} = 'sites/' || substr({column}, length('indexers/') + 1)
                    WHERE {column} LIKE 'indexers/%'"
            );
            conn.execute(&sql, [])?;
        }
    }
    for (table, column, old, new) in TEXTS {
        if has(conn, table, column)? {
            let sql = format!("UPDATE {table} SET {column} = replace({column}, ?, ?)");
            conn.execute(&sql, [old, new])?;
        }
    }
    conn.execute_batch("COMMIT")?;
    Ok(())
}

fn has(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM pragma_table_info(?) WHERE name = ?)";
    Ok(conn.query_row(sql, [table, column], |row| row.get(0))?)
}

#[cfg(test)]
mod tests {
    use grooverr_sites::PackList;
    use rusqlite_migration::{M, Migrations};

    use super::super::{MIGRATIONS, copy_file, open_writer, restore, tables};
    use super::*;

    const OLD: &[M<'static>] = &[M::up(include_str!("before_sites.sql"))];

    /// A row in each table that has something of an indexer.
    const ROWS: &str = r#"
        INSERT INTO indexer (path, enabled, state, problems, priority, refresh_time)
            VALUES ('indexers/itgdb', 0, 'FAILED', '[{"reason":"INDEXER_CHANGED","message":"New page."}]', 7, 'asked');
        INSERT INTO site_answer VALUES ('indexers/itgdb', 'all-packs',
            '{"releases":[{"path":"indexers/itgdb/releases/pack-1","displayName":"The indexers/ of old"}],
              "tags":{"indexers/itgdb/releases/pack-1":["stream"]}}', 'read');
        INSERT INTO indexer_player (path, display_name, site_url, monitored, problems, read_until)
            VALUES ('indexers/arrowcloud/players/1', 'Ann', 'https://example.com/1', 1,
                '[{"reason":"INDEXER_PLAYER_MISSING"}]', 'until');
        INSERT INTO player_link VALUES ('players/a', 'indexers/arrowcloud', 'indexers/arrowcloud/players/1');
        INSERT INTO indexer_play (player, id, reading, hash, receive_time)
            VALUES ('indexers/arrowcloud/players/1', 'p', 1, 'abc', 'then');
        INSERT INTO download (type, state, problems, release, create_time, update_time)
            VALUES ('RELEASE', 'FAILED', '[{"reason":"INDEXER_BLOCKED"}]', 'indexers/itgdb/releases/pack-1', '', '');
        INSERT INTO origin (pack_folder, release, create_time) VALUES ('Pack', 'indexers/itgdb/releases/pack-1', '');
        INSERT INTO activity (method, user, create_time) VALUES ('RefreshIndexerPlayer', 'users/ann', '');
        INSERT INTO activity_change VALUES (1, 0, 'UPDATE', 'indexers/itgdb', 'ITGdb', '["indexer_players"]');
        INSERT INTO job (type, state, problems, resource, requested, done_count, create_time)
            VALUES ('INDEXER_REFRESH', 'FAILED', '[{"reason":"INDEXER_BLOCKED"}]', 'indexers/itgdb', 1, 2, '');
    "#;

    /// What a row of each table says after the upgrade.
    const WANTED: &[(&str, &str)] = &[
        (
            "SELECT concat_ws(' ', path, enabled, state, problems ->> '$[0].reason', priority, refresh_time) FROM site",
            "sites/itgdb 0 FAILED SITE_CHANGED 7 asked",
        ),
        (
            "SELECT concat_ws(' ', path, display_name, page_url, monitored, problems ->> '$[0].reason', read_until) FROM site_player",
            "sites/arrowcloud/players/1 Ann https://example.com/1 1 SITE_PLAYER_MISSING until",
        ),
        (
            "SELECT concat_ws(' ', player, site, site_player) FROM player_link",
            "players/a sites/arrowcloud sites/arrowcloud/players/1",
        ),
        (
            "SELECT concat_ws(' ', player, id, hash, receive_time) FROM site_play",
            "sites/arrowcloud/players/1 p abc then",
        ),
        (
            "SELECT concat_ws(' ', path, release, problems ->> '$[0].reason') FROM download",
            "downloads/1 sites/itgdb/releases/pack-1 SITE_BLOCKED",
        ),
        ("SELECT release FROM origin", "sites/itgdb/releases/pack-1"),
        ("SELECT method FROM activity", "RefreshSitePlayer"),
        (
            "SELECT concat_ws(' ', resource, fields) FROM activity_change",
            r#"sites/itgdb ["site_players"]"#,
        ),
        (
            "SELECT concat_ws(' ', type, resource, problems ->> '$[0].reason', done_count) FROM job",
            "SITE_REFRESH sites/itgdb SITE_BLOCKED 2",
        ),
        (
            "SELECT concat_ws(' ', source, read_time) FROM site_answer",
            "sites/itgdb read",
        ),
    ];

    fn old_database(folder: &Path) -> PathBuf {
        let file = folder.join("grooverr.db");
        let mut conn = Connection::open(&file).unwrap();
        Migrations::from_slice(OLD).to_latest(&mut conn).unwrap();
        conn.execute_batch(ROWS).unwrap();
        file
    }

    fn text(conn: &Connection, sql: &str) -> String {
        conn.query_row(sql, [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn an_upgrade_keeps_all_that_was_of_an_indexer() {
        let folder = tempfile::tempdir().unwrap();
        let file = old_database(folder.path());
        let conn = open_writer(&file, MIGRATIONS).unwrap_or_else(|error| panic!("{error:#}"));
        for (sql, wanted) in WANTED {
            assert_eq!(text(&conn, sql), *wanted, "{sql}");
        }
        let answer = text(&conn, "SELECT answer FROM site_answer");
        let answer: PackList = serde_json::from_str(&answer).unwrap();
        let path = answer.releases[0].path.as_deref().unwrap();
        assert_eq!(path, "sites/itgdb/releases/pack-1");
        assert_eq!(
            answer.releases[0].display_name.as_deref(),
            Some("The indexers/ of old")
        );
        assert_eq!(answer.tags[path], ["stream"]);
        let names = tables(&conn).unwrap();
        assert!(
            !names.iter().any(|name| name.contains("indexer")),
            "{names:?}"
        );
        drop(conn);

        // The copy is as it was, and nothing else is left.
        let copy = copy_file(&file, 1);
        let old = Connection::open(&copy).unwrap();
        assert_eq!(text(&old, "SELECT path FROM indexer"), "indexers/itgdb");
        drop(old);
        let left = fs::read_dir(folder.path()).unwrap();
        let left = left.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        assert!(!left.into_iter().any(|name| name.contains("renamed")));
        restore(folder.path(), &copy).unwrap();
        let conn = open_writer(&file, MIGRATIONS).unwrap();
        assert_eq!(text(&conn, WANTED[0].0), WANTED[0].1);
    }
}
