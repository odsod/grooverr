//! Jobs: what Grooverr did by itself, and which of it stays in the list (ADR-0050).

use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU16, Ordering},
    },
    time::Duration,
};

use grooverr::server::{caller::Caller, config::Config, start::start};
use grooverr_proto::v1::Job;
use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, assert_fits_rules, config,
    site::{FakeSite, Reply},
    smo::{self, SiteData},
    songs::TestSong,
};

const SMO: &str = "sites/stepmania-online";

async fn jobs(server: &TestServer, filter: &str) -> Vec<Json> {
    let jobs = server.list("ListJobs", json!({"filter": filter})).await;
    jobs.iter().for_each(assert_fits_rules::<Job>);
    jobs
}

/// Asks for a refresh, and waits until its job has ended. So all earlier signals have had their round too.
async fn requested_refresh(server: &TestServer) -> Json {
    let filter = r#"resource == "library" && requested && state != "RUNNING""#;
    let before = jobs(server, filter).await.len();
    server
        .call("RefreshLibrary", json!({"path": "library"}))
        .await;
    server
        .until(async || jobs(server, filter).await.len() > before)
        .await;
    jobs(server, filter).await.remove(0)
}

/// A server that reads only one site.
async fn site_server(site: &FakeSite, adjust: impl FnOnce(&mut Config)) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = config(folder.path());
    config.catalogue = true;
    config.site_urls = [("stepmania-online", site.url.clone())].into();
    adjust(&mut config);
    TestServer::with(start(config).await.unwrap(), folder).await
}

#[tokio::test]
async fn library_ac41_a_job_says_what_a_refresh_changed_and_one_without_a_change_leaves_none() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("First").write(&pack);
    server
        .until(async || {
            jobs(&server, r#"state == "SUCCEEDED" && !requested"#)
                .await
                .iter()
                .any(|job| job["newSongCount"] == 1)
        })
        .await;
    let by_itself = jobs(
        &server,
        r#"type == "LIBRARY_REFRESH" && !requested && state != "RUNNING""#,
    )
    .await;
    assert_eq!(by_itself.len(), 1, "{by_itself:?}");
    let job = &by_itself[0];
    assert_eq!(job["type"], "LIBRARY_REFRESH");
    assert_eq!(job["resource"], "library");
    assert_eq!(
        (&job["doneCount"], &job["totalCount"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(job["deletedSongCount"], 0);
    assert!(job.get("endTime").is_some(), "{job}");
    let got = server.call("GetJob", json!({"path": job["path"]})).await;
    assert_eq!(&got, job);

    // This one changes nothing, but somebody asked for it.
    let asked = requested_refresh(&server).await;
    assert_eq!(asked["state"], "SUCCEEDED");
    assert_eq!(asked["newSongCount"], 0);

    // One that nobody asked for, and that changes nothing.
    let paths = async || {
        let all = jobs(
            &server,
            r#"type == "LIBRARY_REFRESH" && state != "RUNNING""#,
        )
        .await;
        all.iter()
            .map(|job| job["path"].clone())
            .collect::<Vec<_>>()
    };
    let before = paths().await;
    server.running.app.signals.refresh.wake();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(paths().await, before);

    fs::remove_dir_all(pack.join("First")).unwrap();
    TestSong::new("Second").write(&pack);
    server
        .until(async || {
            let all = jobs(&server, r#"state == "SUCCEEDED""#).await;
            let sum =
                |field: &str| -> i64 { all.iter().filter_map(|job| job[field].as_i64()).sum() };
            (sum("newSongCount"), sum("deletedSongCount")) == (2, 1)
        })
        .await;
}

#[tokio::test]
async fn library_ac42_after_a_stop_no_old_job_runs() {
    let server = TestServer::start().await;
    requested_refresh(&server).await;
    // As after a loss of power: nobody wrote the end.
    let left = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute(
            "INSERT INTO job (type, state, resource, requested, done_count, create_time)
                VALUES ('LIBRARY_REFRESH', 'RUNNING', 'library', 0, 7, '2026-12-01T00:00:00.000Z')",
            [],
        )?;
        Ok(())
    };
    let db = &server.running.app.db;
    db.write(&Caller::server(), left).await.unwrap();
    let packs = server.packs();
    let server = server
        .started_again_after(|| TestSong::new("Rest").write(&packs.join("Pack")))
        .await;
    server
        .until(async || {
            let done = jobs(&server, r#"state == "SUCCEEDED""#).await;
            done.iter().any(|job| job["newSongCount"] == 1)
        })
        .await;
    let all = jobs(&server, "").await;
    // Another round can be at work now, so only the one of before counts.
    let old = all.iter().filter(|job| job["doneCount"] == 7);
    let states = old.map(|job| &job["state"]).collect::<Vec<_>>();
    assert_eq!(states, ["STOPPED"], "{all:?}");
}

#[tokio::test]
async fn library_ac43_a_site_that_fails_again_and_again_is_one_job() {
    let answer = Arc::new(AtomicU16::new(503));
    let (answers, normal) = (Arc::clone(&answer), smo::handler(SiteData::default()));
    let site = FakeSite::start(move |path| match answers.load(Ordering::Relaxed) {
        200 => normal(path),
        status => Reply::status(status),
    })
    .await;
    let server = site_server(&site, |_| ()).await;
    server.until(async || site.requests().len() >= 10).await;
    server
        .until(async || !jobs(&server, r#"state == "FAILED""#).await.is_empty())
        .await;
    let failed = jobs(&server, r#"type == "SITE_REFRESH" && state != "RUNNING""#).await;
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0]["resource"], SMO);
    assert_eq!(failed[0]["problems"][0]["reason"], "SITE_DOWN");
    assert!(failed[0].get("newSongCount").is_none());

    answer.store(200, Ordering::Relaxed);
    server
        .until(async || !jobs(&server, r#"state == "SUCCEEDED""#).await.is_empty())
        .await;
    let all = jobs(&server, r#"resource.startsWith("sites/")"#).await;
    let states = all.iter().map(|job| &job["state"]).collect::<Vec<_>>();
    assert_eq!(states, ["SUCCEEDED", "FAILED"]);
}

#[tokio::test]
async fn one_reading_of_a_site_is_one_job_that_says_if_somebody_asked() {
    let site = FakeSite::start(smo::handler(SiteData::default())).await;
    let server = site_server(&site, |_| ()).await;
    let ended = r#"type == "SITE_REFRESH" && state == "SUCCEEDED""#;
    server
        .until(async || jobs(&server, ended).await.len() == 1)
        .await;
    let first = jobs(&server, ended).await.remove(0);
    assert_eq!(first["requested"], false);
    assert_eq!(first["doneCount"], 2, "{first}");
    assert!(first.get("totalCount").is_none());

    server.call("RefreshSite", json!({"path": SMO})).await;
    server
        .until(async || jobs(&server, ended).await.len() == 2)
        .await;
    assert_eq!(jobs(&server, ended).await[0]["requested"], true);
}

#[tokio::test]
async fn a_job_shows_while_it_runs_and_a_stop_ends_it() {
    let is_slow = Arc::new(AtomicBool::new(true));
    let slow = Arc::clone(&is_slow);
    let site = FakeSite::start(move |_| {
        let wait = Duration::from_secs(if slow.load(Ordering::Relaxed) { 15 } else { 0 });
        Reply::ok("x".repeat(200)).slow(2, wait)
    })
    .await;
    let server = site_server(&site, |_| ()).await;
    let filter = r#"type == "SITE_REFRESH" && state == "RUNNING""#;
    server
        .until(async || jobs(&server, filter).await.len() == 1)
        .await;
    let running = jobs(&server, filter).await.remove(0);
    assert!(running.get("endTime").is_none(), "{running}");
    // Without the catalogue, no site is read after the start.
    let server = server.started_again().await;
    let job = server
        .call("GetJob", json!({"path": running["path"]}))
        .await;
    assert_eq!(job["state"], "STOPPED", "{job}");
}

#[tokio::test]
async fn a_library_that_is_gone_is_a_failed_job() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    requested_refresh(&server).await;
    let away = server.packs().with_file_name("away");
    fs::rename(server.packs(), &away).unwrap();
    let failed = async || jobs(&server, r#"state == "FAILED""#).await;
    server
        .call("RefreshLibrary", json!({"path": "library"}))
        .await;
    // The watcher of the folder can come first. Its failure and the one that we asked for are one job.
    server
        .until(async || failed().await.iter().any(|job| job["requested"] == true))
        .await;
    assert_eq!(failed().await[0]["problems"][0]["reason"], "STORAGE_FAILED");
    fs::rename(&away, server.packs()).unwrap();
    assert_eq!(requested_refresh(&server).await["state"], "SUCCEEDED");
    assert_eq!(failed().await.len(), 1);
}
