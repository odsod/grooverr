//! Health issues from resources and from the server itself.

use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use grooverr::server::{
    caller::Caller,
    database::Db,
    work::{Signal, start_worker},
};
use serde_json::{Value as Json, json};

use crate::support::{Failure, TestServer, songs::TestSong};

#[tokio::test]
async fn health_issues_from_resources_and_server() {
    let server = TestServer::start().await;
    let db = &server.running.app.db;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    let away = server.packs().with_file_name("away");
    fs::rename(server.packs(), &away).unwrap();
    server.refresh().await;
    // The watcher starts one more refresh after the rename.
    tokio::time::sleep(server.running.app.config.quiet_time * 2).await;
    server.refresh().await;

    let (player, folder) = server.player("Broken", "users/editor").await;
    fs::create_dir_all(folder.join("Playlists")).unwrap();
    fs::write(folder.join("Playlists/Bad.txt"), [0xff]).unwrap();
    let (_, gone) = server.player("Gone", "users/member").await;
    fs::remove_dir_all(gone).unwrap();
    server.read_small_folders().await;

    let library = server.libraries().await.remove(0)["path"]
        .as_str()
        .unwrap()
        .to_owned();
    seed(db).await;

    let answer = call(&server, "ListHealthIssues", json!({})).await.unwrap();
    let issues = answer["results"].as_array().unwrap();
    assert_eq!(
        (issues.len(), &answer["totalSize"]),
        (7, &json!(7)),
        "{answer}"
    );
    assert!(issues[0].get("resource").is_none());
    let resources = issues[1..]
        .iter()
        .map(|issue| issue["resource"].as_str().unwrap());
    assert_eq!(
        resources.collect::<Vec<_>>(),
        [
            "downloads/1",
            "indexers/enabled",
            &library,
            &player,
            "projections/failed",
            "users/member"
        ]
    );
    for issue in issues {
        let path = issue["path"].as_str().unwrap();
        let reason = issue["problem"]["reason"].as_str().unwrap();
        assert!(path.starts_with("health-issues/"), "{issue}");
        assert!(path.contains(&reason.to_ascii_lowercase().replace('_', "-")));
    }
    let missing = issues
        .iter()
        .find(|issue| issue["resource"] == "users/member")
        .unwrap();
    assert_eq!(missing["problem"]["reason"], "PLAYER_MISSING");

    let filter = json!({"filter": "problem.reason == \"INDEXER_NEEDS_COOKIE\""});
    let filtered = call(&server, "ListHealthIssues", filter).await.unwrap();
    assert_eq!(filtered["totalSize"], 1);
    let issue = &filtered["results"][0];
    assert_eq!(issue["resource"], "indexers/enabled");
    let path = issue["path"].as_str().unwrap().to_owned();
    assert!(path.starts_with("health-issues/indexer-needs-cookie-"));
    let got = call(&server, "GetHealthIssue", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(&got, issue);

    fs::remove_file(folder.join("Playlists/Bad.txt")).unwrap();
    server.read_small_folders().await;
    fs::rename(&away, server.packs()).unwrap();
    server.refresh().await;
    let access = json!({"path": "users/member/access", "user_access": {}, "update_mask": "player"});
    server
        .admin()
        .call("UpdateUserAccess", access)
        .await
        .unwrap();
    let clear = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute_batch(
            "DELETE FROM projection; DELETE FROM download; DELETE FROM indexer; DELETE FROM server_problem;",
        )?;
        Ok(())
    };
    db.write(&Caller::server(), clear).await.unwrap();
    let gone = call(&server, "GetHealthIssue", json!({"path": path}))
        .await
        .unwrap_err();
    assert_eq!(gone.reason, "NOT_FOUND");
    let empty = call(&server, "ListHealthIssues", json!({})).await.unwrap();
    assert_eq!(empty["totalSize"], 0);

    check_panic(&server).await;
}

async fn seed(db: &Db) {
    let write = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute_batch(
            r#"
            INSERT INTO projection (path, display_name, filter, state, problems, create_time, update_time) VALUES
                ('projections/failed', 'Failed', 'true', 'FAILED', '[{"reason":"UNRESOLVED_FILTER","missingResource":"playlists/gone"}]', '', ''),
                ('projections/active', 'Active', 'true', 'ACTIVE', '[]', '', '');
            INSERT INTO indexer (path, enabled, state, problems) VALUES
                ('indexers/enabled', 1, 'FAILED', '[{"reason":"INDEXER_NEEDS_COOKIE"}]'),
                ('indexers/disabled', 0, 'FAILED', '[]'),
                ('indexers/suspended', 1, 'SUSPENDED', '[]');
            INSERT INTO download (display_name, type, state, problems, create_time, update_time) VALUES
                ('Failed', 'LINK', 'FAILED', '[{"reason":"SITE_DOWN"}]', '', ''),
                ('Active', 'LINK', 'ACTIVE', '[]', '', '');
            INSERT INTO server_problem (key, problems) VALUES
                ('small-folder:profiles', '[{"reason":"STORAGE_FAILED","folder":"/packs"}]');
            "#,
        )?;
        Ok(())
    };
    db.write(&Caller::server(), write).await.unwrap();
}

async fn boom() -> &'static str {
    panic!("boom");
}

async fn check_panic(server: &TestServer) {
    let router = axum::Router::new()
        .route("/boom", axum::routing::get(boom))
        .layer(axum::middleware::from_fn_with_state(
            server.running.app.db.clone(),
            grooverr::server::call::catch_panic,
        ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let serve = tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    let response = reqwest::get(format!("http://{address}/boom"))
        .await
        .unwrap();
    assert_eq!(response.status(), 500);
    let body = response.json::<Json>().await.unwrap();
    assert_eq!(body["details"][0]["debug"]["reason"], "INTERNAL");
    let issues = server.list("ListHealthIssues", json!({})).await;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0]["problem"]["reason"], "UNEXPECTED");
    assert_eq!(
        issues[0]["problem"]["message"],
        "A call failed with a fault: boom. The log has more."
    );
    serve.abort();
}

async fn call(server: &TestServer, method: &str, request: Json) -> Result<Json, Failure> {
    server.member().call(method, request).await
}

/// The first round has a fault, the second one waits until the test has seen the health issue.
#[tokio::test]
async fn a_worker_that_fails_is_a_health_issue_until_a_good_round() {
    let server = TestServer::start().await;
    let app = &server.running.app;
    let round = Arc::new(AtomicUsize::new(0));
    let work = move || {
        let round = round.fetch_add(1, Ordering::Relaxed);
        async move {
            assert!(round > 0, "on purpose");
            Ok(None)
        }
    };
    let (signal, stop) = (Signal::default(), app.signals.stop.clone());
    let long = Duration::from_hours(1);
    let worker = start_worker("test", signal.clone(), stop, long, app.db.clone(), work);
    let issues = async || server.list("ListHealthIssues", json!({})).await;
    server.until(async || !issues().await.is_empty()).await;
    let problem = &issues().await[0]["problem"];
    assert_eq!(problem["reason"], "UNEXPECTED");
    assert!(problem["message"].as_str().unwrap().contains("`test`"));
    signal.wake();
    server.until(async || issues().await.is_empty()).await;
    server.stop().await;
    worker.await.unwrap();
}
