//! What the log says about calls.

use std::{
    io::{self, Write},
    sync::{Arc, Mutex},
};

use grooverr::server::start::start;
use serde_json::json;

use crate::support::{
    self, PASSWORD, TestServer, config,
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
async fn sites_have_no_cookie_field_in_answers_or_logs() {
    const SITE: &str = "sites/stepmania-online";
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone());
    let _guard = tracing::subscriber::set_default(subscriber.finish());

    let site = FakeSite::start(|path| match path {
        "/api/packs" => Reply::ok("not a list of packs"),
        _ => Reply::status(503),
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = config(folder.path());
    config.site_urls = [("stepmania-online", site.url.clone())].into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;

    let release = format!("{SITE}/releases/pack-1");
    let mut answers = Vec::new();
    for (method, request) in [
        ("GetSite", json!({"path": SITE})),
        ("ListSites", json!({})),
        ("ListReleases", json!({"parent": SITE})),
        ("TestSite", json!({"path": SITE})),
        ("GetRelease", json!({"path": release})),
        ("RefreshSite", json!({"path": SITE})),
        ("UpdateSite", json!({"path": SITE, "site": {"priority": 1}})),
        (
            "CreateDownload",
            json!({"download": {"release": release, "song_folder": support::song_folder()}}),
        ),
        ("ListDownloads", json!({})),
        ("ListHealthIssues", json!({})),
        ("ListJobs", json!({})),
        ("ListActivities", json!({})),
    ] {
        let answer = server.admin().call(method, request).await;
        answers.push(answer.unwrap_or_else(|failure| failure.json));
    }
    for answer in &answers {
        let text = answer.to_string();
        for absent in ["cookie", "acceptsCookie", "hasCookie"] {
            assert!(!text.contains(absent), "{absent}: {answer}");
        }
    }
    assert_ne!(site.asked(), []);
    let lines = log.take();
    assert!(lines.contains("TRACE"));
    assert!(!lines.to_lowercase().contains("cookie"), "{lines}");
}
