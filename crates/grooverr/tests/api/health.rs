//! Health issues from resources and from the server itself.

use grooverr::server::caller::Caller;
use rusqlite::params;
use serde_json::{Value as Json, json};

use crate::support::TestServer;

const TIME: &str = "2026-12-28T00:00:00.000Z";

#[tokio::test]
async fn health_issues_from_resources_and_server() {
    let server = TestServer::start().await;
    server.refresh().await;
    seed_issues(&server).await;

    let answer = server
        .member()
        .call("ListHealthIssues", json!({}))
        .await
        .unwrap();
    let issues = answer["results"].as_array().unwrap();
    assert_eq!(issues.len(), 7, "{answer}");
    assert_eq!(answer["totalSize"], 7);
    assert!(issues[0].get("resource").is_none());
    let resources = issues[1..]
        .iter()
        .map(|issue| issue["resource"].as_str().unwrap())
        .collect::<Vec<_>>();
    let library = resources[2];
    assert!(library.starts_with("libraries/packs-"), "{library}");
    assert_eq!(
        [
            resources[0],
            resources[1],
            "libraries/packs-",
            resources[3],
            resources[4],
            resources[5],
        ],
        [
            "downloads/1",
            "indexers/enabled",
            "libraries/packs-",
            "players/p1",
            "projections/failed",
            "users/missing",
        ]
    );
    for issue in issues {
        let path = issue["path"].as_str().unwrap();
        assert!(path.starts_with("health-issues/"), "{issue}");
        let reason = issue["problem"]["reason"].as_str().unwrap();
        assert!(path.contains(&reason.to_ascii_lowercase().replace('_', "-")));
    }
    let missing = issues
        .iter()
        .find(|issue| issue["resource"] == "users/missing")
        .unwrap();
    assert_eq!(missing["problem"]["reason"], "PLAYER_MISSING");
}

#[tokio::test]
async fn health_issues_filter_get_and_empty() {
    let server = TestServer::start().await;
    server.refresh().await;
    let cookie_problem =
        json!([{"reason": "INDEXER_NEEDS_COOKIE", "message": "Log in at the site."}]).to_string();
    let folder_problem = json!([{"reason": "STORAGE_FAILED", "message": "`/packs` cannot be used.", "folder": "/packs"}]).to_string();
    let write = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute(
            "INSERT INTO indexer (path, enabled, state, problems)
                VALUES ('indexers/enabled', 1, 'FAILED', ?)",
            [&cookie_problem],
        )?;
        tx.execute("DELETE FROM server_problem", [])?;
        tx.execute(
            "INSERT INTO server_problem (key, problems) VALUES ('small-folder:profiles', ?)",
            [&folder_problem],
        )?;
        Ok(())
    };
    server
        .running
        .app
        .db
        .write(&Caller::server(), write)
        .await
        .unwrap();

    let filtered = server
        .member()
        .call(
            "ListHealthIssues",
            json!({"filter": "problem.reason == \"INDEXER_NEEDS_COOKIE\""}),
        )
        .await
        .unwrap();
    assert_eq!(filtered["totalSize"], 1);
    let issue = &filtered["results"][0];
    assert_eq!(issue["resource"], "indexers/enabled");
    let path = issue["path"].as_str().unwrap().to_owned();
    assert!(path.starts_with("health-issues/indexer-needs-cookie-"));
    let got = server
        .member()
        .call("GetHealthIssue", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(&got, issue);

    let server_only = server
        .member()
        .call(
            "ListHealthIssues",
            json!({"filter": "resource == null || !resource.startsWith(\"downloads/\")"}),
        )
        .await
        .unwrap();
    let resources = server_only["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|issue| issue.get("resource").cloned().unwrap_or(Json::Null))
        .collect::<Vec<_>>();
    assert_eq!(resources, [Json::Null, json!("indexers/enabled")]);

    let fix = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute(
            "UPDATE indexer SET state = 'ACTIVE', problems = '[]' WHERE path = 'indexers/enabled'",
            [],
        )?;
        tx.execute("DELETE FROM server_problem", [])?;
        Ok(())
    };
    server
        .running
        .app
        .db
        .write(&Caller::server(), fix)
        .await
        .unwrap();
    let gone = server
        .member()
        .call("GetHealthIssue", json!({"path": path}))
        .await
        .unwrap_err();
    assert_eq!(gone.reason, "NOT_FOUND");
    let empty = server
        .member()
        .call("ListHealthIssues", json!({}))
        .await
        .unwrap();
    assert_eq!(empty["totalSize"], 0);
}

async fn seed_issues(server: &TestServer) {
    let folder_problem = json!([{"reason": "STORAGE_FAILED", "message": "`/packs` cannot be used.", "folder": "/packs"}]).to_string();
    let filter_problem = json!([{"reason": "UNRESOLVED_FILTER", "message": "`playlists/gone` is missing.", "missingResource": "playlists/gone"}]).to_string();
    let cookie_problem =
        json!([{"reason": "INDEXER_NEEDS_COOKIE", "message": "Log in at the site."}]).to_string();
    let file_problem = json!([{"reason": "INVALID_FILE", "message": "`/x.ini` cannot be read.", "file": "/x.ini"}]).to_string();
    let write = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute(
            "INSERT OR IGNORE INTO library_state (library, state) SELECT path, 'FAILED' FROM library",
            [],
        )?;
        tx.execute(
            "UPDATE library_state SET state = 'FAILED', problems = ?",
            [&folder_problem],
        )?;
        tx.execute(
            "INSERT INTO projection (path, display_name, filter, state, problems, create_time, update_time)
                VALUES ('projections/failed', 'Failed', 'true', 'FAILED', ?, ?, ?),
                    ('projections/active', 'Active', 'true', 'ACTIVE', ?, ?, ?)",
            params![
                filter_problem,
                TIME,
                TIME,
                folder_problem,
                TIME,
                TIME
            ],
        )?;
        tx.execute(
            "INSERT INTO indexer (path, enabled, state, problems) VALUES
                ('indexers/enabled', 1, 'FAILED', ?),
                ('indexers/disabled', 0, 'FAILED', ?),
                ('indexers/suspended', 1, 'SUSPENDED', ?)",
            params![cookie_problem, cookie_problem, cookie_problem],
        )?;
        tx.execute(
            "INSERT INTO download (display_name, type, state, problems, create_time, update_time)
                VALUES ('Failed', 'LINK', 'FAILED', ?, ?, ?), ('Active', 'LINK', 'ACTIVE', ?, ?, ?)",
            params![cookie_problem, TIME, TIME, cookie_problem, TIME, TIME],
        )?;
        tx.execute(
            "INSERT INTO player (path, folder, file_time, display_name, problems, update_time)
                VALUES ('players/p1', 'p1', ?, 'P1', ?, ?)",
            params![TIME, file_problem, TIME],
        )?;
        tx.execute(
            "INSERT INTO user (path, display_name, role, player, create_time, update_time, access_update_time)
                VALUES ('users/missing', 'Missing', 'MEMBER', 'players/gone', ?, ?, ?)",
            params![TIME, TIME, TIME],
        )?;
        tx.execute("DELETE FROM server_problem", [])?;
        tx.execute(
            "INSERT INTO server_problem (key, problems) VALUES ('small-folder:profiles', ?)",
            [&folder_problem],
        )?;
        Ok(())
    };
    server
        .running
        .app
        .db
        .write(&Caller::server(), write)
        .await
        .unwrap();
}
