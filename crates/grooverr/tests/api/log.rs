//! What the log says about calls.

use std::{
    io::{self, Write},
    sync::{Arc, Mutex},
};

use grooverr::server::start::start;
use serde_json::json;

use crate::support::{
    PASSWORD, TestServer, config,
    site::{FakeSite, Reply},
};

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Log {
    /// The lines since the last time.
    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.0.lock().unwrap())).unwrap()
    }
}

#[tokio::test]
async fn each_call_has_a_line_without_secrets() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone());
    // The server of a test runs in the thread of the test.
    let _guard = tracing::subscriber::set_default(subscriber.finish());
    let server = TestServer::start().await;
    log.take();

    server.member().call("ListPacks", json!({})).await.unwrap();
    let line = log.take();
    for part in [
        "INFO",
        "PackService/ListPacks",
        "address=127.0.0.1",
        "caller=\"users/member/api-keys/",
        "status=200",
    ] {
        assert!(line.contains(part), "{part}: {line}");
    }
    assert_eq!(line.lines().count(), 1, "{line}");

    let missing = json!({"path": "packs/none"});
    server.member().call("GetPack", missing).await.unwrap_err();
    let line = log.take();
    assert!(
        line.contains("status=404") && line.contains("error=NotFound"),
        "{line}"
    );

    let address = format!("http://{}/ping", server.running.address);
    reqwest::get(address).await.unwrap();
    assert_eq!(log.take(), "");

    for (user, named) in [("users/admin", true), ("users/hunter2", false)] {
        let session = json!({"parent": user, "session": {"password": "not-this-one"}});
        let nobody = server.nobody();
        nobody.call("CreateSession", session).await.unwrap_err();
        let lines = log.take();
        assert!(
            lines.contains("WARN") && lines.contains("wrong password"),
            "{lines}"
        );
        assert_eq!(lines.contains(user), named, "{lines}");
        assert!(!lines.contains("not-this-one"), "{lines}");
    }
    server.nobody().log_in("users/admin", PASSWORD).await;
    assert!(!log.take().contains(PASSWORD));
}

#[tokio::test]
async fn discovery_ac6_a_saved_cookie_is_in_no_answer_and_no_log() {
    const COOKIE: &str = "session=not-for-anybody";
    const SITE: &str = "indexers/stepmania-online";
    let log = Log::default();
    let writer = log.clone();
    // All that any library says, and not only what a server logs by default.
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone());
    let _guard = tracing::subscriber::set_default(subscriber.finish());

    // A site whose answers cannot be read, so that there are problems to show.
    let site = FakeSite::start(|path| match path {
        "/api/packs" => Reply::ok("not a list of packs"),
        _ => Reply::status(503),
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = config(folder.path());
    config.indexer_sites = [("stepmania-online", site.url.clone())].into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;

    // No site of today accepts a cookie, so the API refuses one.
    let mut answers = Vec::new();
    let update = json!({"path": SITE, "indexer": {"cookie": COOKIE}});
    let refused = server.admin().call("UpdateIndexer", update).await;
    answers.push(refused.unwrap_err().json);
    let database = server.folder().join("config/grooverr.db");
    let conn = rusqlite::Connection::open(database).unwrap();
    let saved = conn.execute("UPDATE indexer SET cookie = ?", [COOKIE]);
    assert_eq!(saved.unwrap(), 7);

    let release = format!("{SITE}/releases/pack-1");
    for (method, request) in [
        ("GetIndexer", json!({"path": SITE})),
        ("ListIndexers", json!({})),
        ("ListReleases", json!({"parent": SITE})),
        ("TestIndexer", json!({"path": SITE})),
        ("GetRelease", json!({"path": release})),
        ("RefreshIndexer", json!({"path": SITE})),
        (
            "UpdateIndexer",
            json!({"path": SITE, "indexer": {"priority": 1}}),
        ),
        ("CreateDownload", json!({"download": {"release": release}})),
        ("ListDownloads", json!({})),
        ("ListHealthIssues", json!({})),
        ("ListActivities", json!({})),
    ] {
        let answer = server.admin().call(method, request).await;
        answers.push(answer.unwrap_or_else(|failure| failure.json));
    }
    assert_eq!(answers[1]["hasCookie"], true);
    let asked = site.asked();
    assert_ne!(asked, []);
    assert!(
        asked
            .iter()
            .all(|asked| asked.cookie.as_deref() == Some(COOKIE))
    );
    for answer in answers {
        assert!(!answer.to_string().contains("not-for-anybody"), "{answer}");
    }
    let lines = log.take();
    assert!(lines.contains("TRACE"));
    let line = lines.lines().find(|line| line.contains("not-for-anybody"));
    assert_eq!(line, None);
}
