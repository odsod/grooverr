//! Indexers and releases, against a fake `StepManiaOnline`.

use std::{
    fmt::Write as _,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};

use grooverr::server::{config::Config, start::start};
use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, config as test_config,
    files::{judged_packs, wait_state},
    site::{FakeSite, Reply},
    songs::{TestSong, song_zip},
};

const INDEXER: &str = "indexers/stepmania-online";
const RELEASE: &str = "indexers/stepmania-online/releases/pack-1";

#[derive(Clone)]
struct SiteData {
    catalog: String,
    details: String,
    credit: String,
    title: String,
    archive: Vec<u8>,
}

impl Default for SiteData {
    fn default() -> Self {
        Self {
            catalog: catalog(&[
                (1, "Alpha", 2, 1000, "null"),
                (2, "Beta", 5, 2000, "itg"),
                (3, "Gamma", 1, 500, "n/a"),
            ]),
            details: details(&[
                detail_row(2, "Beta", 5, 2000, 2026, 12, 2),
                detail_row(1, "Alpha", 2, 1000, 2026, 12, 1),
                detail_row(3, "Gamma", 1, 500, 2026, 11, 30),
            ]),
            credit: r#"{"results":[]}"#.to_owned(),
            title: r#"{"results":[]}"#.to_owned(),
            archive: song_zip("Alpha", &["One", "Two"]),
        }
    }
}

fn catalog(rows: &[(u64, &str, i32, u64, &str)]) -> String {
    let mut text =
        String::from("ID, Pack Name, Song Count, Size, Sync, PackType, Substyle, Min Version\n");
    for (id, name, count, size, sync) in rows {
        let _ = writeln!(
            text,
            "{id}, \"{name}\", {count}, {size}, {sync}, pad, technical, Stepmania 5"
        );
    }
    text
}

fn detail_row(
    id: u64,
    name: &str,
    count: i32,
    size: u64,
    year: i32,
    month: i32,
    day: i32,
) -> String {
    let date = format!("{year:04}-{month:02}-{day:02}");
    format!(
        r#"["<span></span>","<a href=\"/pack/{id}\">{name}</a>","<span data-sort=\"{size}\">x</span>","<span>{count}</span>","<span></span>","<span>{date}</span>","<a></a>"]"#
    )
}

fn details(rows: &[String]) -> String {
    format!(r#"{{"data":[{}]}}"#, rows.join(","))
}

fn handler(data: SiteData) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| {
        if path == "/api/packs" {
            Reply::ok(data.catalog.clone())
        } else if path.starts_with("/api/packs/datatables") {
            Reply::ok(data.details.clone())
        } else if path.starts_with("/api/search/") {
            if path.contains("type=credit") {
                Reply::ok(data.credit.clone())
            } else {
                Reply::ok(data.title.clone())
            }
        } else if path.starts_with("/download/pack/") {
            Reply::ok(data.archive.clone())
        } else {
            Reply::status(404)
        }
    }
}

async fn server_with(site: &FakeSite, adjust: impl FnOnce(&mut Config)) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites.stepmania_online = site.url.clone();
    adjust(&mut config);
    let running = start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn server_for(site: &FakeSite) -> TestServer {
    server_with(site, |_| {}).await
}

async fn create_release(server: &TestServer, release: &str) -> Json {
    server
        .editor()
        .call("CreateDownload", json!({"download": {"release": release}}))
        .await
        .unwrap()
}

fn results(answer: &Json) -> Vec<Json> {
    answer["results"].as_array().cloned().unwrap_or_default()
}

fn paths(answer: &Json) -> Vec<String> {
    results(answer)
        .iter()
        .map(|result| result["path"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn indexers_are_fixed_and_sorted() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let list = server.list("ListIndexers", json!({})).await;
    assert_eq!(list.len(), 1);
    let indexer = &list[0];
    assert_eq!(indexer["path"], INDEXER);
    assert_eq!(indexer["displayName"], "StepManiaOnline");
    assert_eq!(indexer["siteUrl"], "https://stepmaniaonline.net/");
    assert_eq!(indexer["state"], "ACTIVE");
    assert_eq!(indexer["enabled"], true);
    assert_eq!(indexer["acceptsCookie"], false);
    assert_eq!(indexer["hasCookie"], false);
    let got = server.call("GetIndexer", json!({"path": INDEXER})).await;
    assert_eq!(&got, indexer);
    assert_eq!(site.requests().len(), 0);
}

#[tokio::test]
async fn update_indexer_mask_and_cookie() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let failure = server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": INDEXER, "indexer": {"cookie": "session=secret"}}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD", "{failure}");
    assert!(
        !failure.json.to_string().contains("session=secret"),
        "{failure}"
    );

    let updated = server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": INDEXER, "indexer": {"enabled": false}, "update_mask": "enabled"}),
        )
        .await
        .unwrap();
    assert_eq!(updated["enabled"], false);
    assert!(updated.get("updateTime").is_some(), "{updated}");
    let got = server.call("GetIndexer", json!({"path": INDEXER})).await;
    assert_eq!(got["enabled"], false);

    let cleared = server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": INDEXER, "indexer": {}, "update_mask": "cookie"}),
        )
        .await
        .unwrap();
    assert_eq!(cleared["enabled"], false);
    assert_eq!(cleared["hasCookie"], false);

    let enabled = server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": INDEXER, "indexer": {"enabled": true}}),
        )
        .await
        .unwrap();
    assert_eq!(enabled["enabled"], true);
    assert_eq!(site.requests().len(), 0);
}

#[tokio::test]
async fn test_indexer_states_and_retry_after() {
    let mode = Arc::new(AtomicU8::new(0));
    let mode_for_site = Arc::clone(&mode);
    let site = FakeSite::start(move |path| match mode_for_site.load(Ordering::Relaxed) {
        0 => Reply::status(503).header("Retry-After", "5"),
        1 => handler(SiteData::default())(path),
        _ => Reply::ok("not a catalog"),
    })
    .await;
    let server = server_for(&site).await;
    let failed = server
        .admin()
        .call("TestIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(failed["state"], "SUSPENDED", "{failed}");
    assert_eq!(failed["problems"][0]["reason"], "SITE_DOWN", "{failed}");
    let retry = failed["retryTime"].as_str().expect("a retry time");
    assert!(retry.ends_with('Z'), "{retry}");

    server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": INDEXER, "indexer": {"enabled": false}}),
        )
        .await
        .unwrap();
    mode.store(1, Ordering::Relaxed);
    let active = server
        .admin()
        .call("TestIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(active["state"], "ACTIVE", "{active}");
    assert!(active.get("problems").is_none(), "{active}");
    assert!(active.get("retryTime").is_none(), "{active}");

    mode.store(2, Ordering::Relaxed);
    let changed = server
        .admin()
        .call("TestIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(changed["state"], "FAILED", "{changed}");
    assert_eq!(
        changed["problems"][0]["reason"], "INDEXER_CHANGED",
        "{changed}"
    );
    assert!(changed.get("retryTime").is_none(), "{changed}");
}

#[tokio::test]
async fn indexer_waits_between_requests() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_with(&site, |config| {
        config.indexer_delay = Duration::from_millis(80);
    })
    .await;
    server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    let times = site.times();
    assert!(times.len() >= 2, "{times:?}");
    for pair in times.windows(2) {
        assert!(
            pair[1].duration_since(pair[0]) >= Duration::from_millis(60),
            "{times:?}"
        );
    }
}

#[tokio::test]
async fn release_search_merges_same_pack() {
    let data = SiteData {
        catalog: catalog(&[
            (1, "Alpha", 2, 1000, "null"),
            (2, "Next Alpha", 3, 2000, "itg"),
            (3, "Beta", 4, 3000, "n/a"),
        ]),
        credit: r#"{"results":[{"id":1,"name":"Alpha","songs_count":2,"matching_songs":["One"]}]}"#
            .to_owned(),
        title: r#"{"results":[{"id":1,"name":"Alpha","songs_count":2,"matching_songs":["One"]}]}"#
            .to_owned(),
        ..SiteData::default()
    };
    let site = FakeSite::start(handler(data)).await;
    let server = server_for(&site).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": "indexers/-", "filter": "search(\"alpha\")"}),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        vec![
            "indexers/stepmania-online/releases/pack-1".to_owned(),
            "indexers/stepmania-online/releases/pack-2".to_owned()
        ]
    );
    assert_eq!(answer["totalSize"], 2);
    let paths = site.paths();
    assert_eq!(
        paths
            .iter()
            .filter(|path| path.starts_with("/api/search/"))
            .count(),
        2,
        "{paths:?}"
    );
    assert!(paths.iter().any(|path| path.contains("type=credit")));
    assert!(paths.iter().any(|path| path.contains("type=title")));
}

#[tokio::test]
async fn release_filters_pages_and_orders() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let first = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": "indexers/-", "max_page_size": 2}),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&first),
        vec![
            "indexers/stepmania-online/releases/pack-2".to_owned(),
            "indexers/stepmania-online/releases/pack-1".to_owned()
        ]
    );
    assert_eq!(first["totalSize"], 3);
    let token = first["nextPageToken"].as_str().unwrap().to_owned();
    let second = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": "indexers/-", "max_page_size": 2, "page_token": token}),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&second),
        vec!["indexers/stepmania-online/releases/pack-3".to_owned()]
    );

    let ordered = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": "indexers/-", "order_by": "-song_count"}),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&ordered),
        vec![
            "indexers/stepmania-online/releases/pack-2".to_owned(),
            "indexers/stepmania-online/releases/pack-1".to_owned(),
            "indexers/stepmania-online/releases/pack-3".to_owned()
        ]
    );

    let before = site.requests().len();
    for filter in ["nope", "search(\"x\") || type == \"PACK\""] {
        let failure = server
            .member()
            .call(
                "ListReleases",
                json!({"parent": "indexers/-", "filter": filter}),
            )
            .await
            .unwrap_err();
        assert_eq!(failure.reason, "INVALID_FILTER", "{filter}: {failure}");
    }
    assert_eq!(site.requests().len(), before);

    for (filter, expected) in [
        (
            r#"type == "PACK" && size_bytes >= 1000 && published_sync == "NULL_SYNC""#,
            vec!["indexers/stepmania-online/releases/pack-1"],
        ),
        (
            r#"publish_time >= timestamp("2026-12-02T00:00:00Z")"#,
            vec!["indexers/stepmania-online/releases/pack-2"],
        ),
        (
            r"steps_types.size() == 0 && !has_preview",
            vec![
                "indexers/stepmania-online/releases/pack-2",
                "indexers/stepmania-online/releases/pack-1",
                "indexers/stepmania-online/releases/pack-3",
            ],
        ),
        (
            r#"type == "PACK" && pack == null"#,
            vec![
                "indexers/stepmania-online/releases/pack-2",
                "indexers/stepmania-online/releases/pack-1",
                "indexers/stepmania-online/releases/pack-3",
            ],
        ),
    ] {
        let answer = server
            .member()
            .call(
                "ListReleases",
                json!({"parent": "indexers/-", "filter": filter}),
            )
            .await
            .unwrap();
        let expected = expected
            .into_iter()
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>();
        assert_eq!(paths(&answer), expected, "{filter}");
    }
}

#[tokio::test]
async fn release_matches_catalog_pack() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    for title in ["One", "Two"] {
        TestSong::new(title).write(&server.packs().join("Alpha"));
    }
    server.refresh().await;
    let packs = server.list("ListPacks", json!({})).await;
    let pack = packs[0]["path"].as_str().unwrap().to_owned();
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": "indexers/-", "filter": format!("pack == \"{pack}\"")}),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        vec!["indexers/stepmania-online/releases/pack-1".to_owned()]
    );
}

#[tokio::test]
async fn release_get_after_restart_asks_site() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    let after_list = site.requests().len();
    let cached = server
        .member()
        .call("GetRelease", json!({"path": RELEASE}))
        .await
        .unwrap();
    assert_eq!(cached["displayName"], "Alpha");
    assert_eq!(site.requests().len(), after_list);

    let site_url = site.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites.stepmania_online = site_url;
        })
        .await;
    let got = server
        .member()
        .call("GetRelease", json!({"path": RELEASE}))
        .await
        .unwrap();
    assert_eq!(got["displayName"], "Alpha");
    assert_eq!(got["type"], "PACK");
    assert_eq!(site.requests().len(), after_list + 1);
    assert_eq!(site.paths().last().unwrap(), "/api/packs");
    let missing = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/stepmania-online/releases/pack-999"}),
        )
        .await
        .unwrap_err();
    assert_eq!(missing.reason, "NOT_FOUND", "{missing}");
}

#[tokio::test]
async fn discovery_ac2_search_and_get_download_nothing() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    server
        .member()
        .call("GetRelease", json!({"path": RELEASE}))
        .await
        .unwrap();
    assert!(
        !site
            .paths()
            .iter()
            .any(|path| path.starts_with("/download/pack/"))
    );
    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    assert!(
        site.paths()
            .iter()
            .any(|path| path.starts_with("/download/pack/1/"))
    );
}

#[tokio::test]
async fn discovery_ac3_release_stop_leaves_no_partial_song() {
    let site = FakeSite::start(move |path| {
        let reply = handler(SiteData::default())(path);
        if path.starts_with("/download/pack/") {
            reply.slow(5, Duration::from_millis(30))
        } else {
            reply
        }
    })
    .await;
    let server = server_for(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    let files = server.running.app.files.lock().await;
    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    server.running.app.files.stop_after(5);
    drop(files);
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "STORAGE_FAILED",
        "{failed}"
    );
    assert_eq!(judged_packs(&server.packs()), Vec::<usize>::new());
    let site_url = site.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites.stepmania_online = site_url;
        })
        .await;
    server
        .editor()
        .call("RetryDownload", json!({"path": path}))
        .await
        .unwrap();
    wait_state(&server, &path, "SUCCEEDED").await;
    assert!(server.packs().join("Alpha/Two/song.sm").is_file());
}

#[tokio::test]
async fn discovery_ac4_release_bad_archive_refused() {
    let data = SiteData {
        archive: b"not a zip".to_vec(),
        ..SiteData::default()
    };
    let site = FakeSite::start(handler(data)).await;
    let server = server_for(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "ARCHIVE_REFUSED",
        "{failed}"
    );
    assert_eq!(server.list("ListPacks", json!({})).await.len(), 0);
    assert_eq!(
        server
            .list("ListSongs", json!({"parent": "packs/-"}))
            .await
            .len(),
        0
    );
    assert!(!server.packs().join("Alpha").exists());
}

#[tokio::test]
async fn discovery_ac6_cookie_refused_and_never_returned() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let failure = server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": INDEXER, "indexer": {"cookie": "grooverr_session=secret"}}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD", "{failure}");
    assert!(!failure.json.to_string().contains("secret"), "{failure}");
    let list = server
        .member()
        .call("ListIndexers", json!({}))
        .await
        .unwrap();
    assert!(!list.to_string().contains("secret"), "{list}");
    assert_eq!(list["results"][0]["hasCookie"], false);
}

#[tokio::test]
async fn release_download_writes_origin_and_survives_restart() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    server
        .member()
        .call(
            "ListReleases",
            json!({"parent": "indexers/-", "filter": "search(\"alpha\")"}),
        )
        .await
        .unwrap();
    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let done = wait_state(&server, &path, "SUCCEEDED").await;
    let packs = done["packs"].as_array().unwrap();
    assert_eq!(packs.len(), 1, "{done}");
    assert!(done.get("song").is_none(), "{done}");
    let pack_path = packs[0].as_str().unwrap().to_owned();
    let page = format!("{}/pack/1", site.url);
    let pack = server
        .member()
        .call("GetPack", json!({"path": pack_path}))
        .await
        .unwrap();
    assert_eq!(pack["displayName"], "Alpha");
    assert_eq!(pack["pageUrl"], page, "{pack}");
    let songs = server
        .list(
            "ListSongs",
            json!({"parent": pack_path, "include_copies": true}),
        )
        .await;
    assert_eq!(songs.len(), 2);
    for song in &songs {
        assert_eq!(song["sync"], "NULL_SYNC", "{song}");
        assert_eq!(song["syncReason"], "INDEXER", "{song}");
        assert_eq!(song["pageUrl"], page, "{song}");
    }
    assert!(server.packs().join("Alpha/One/song.sm").is_file());

    let site_url = site.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites.stepmania_online = site_url;
        })
        .await;
    let after = server
        .member()
        .call("GetDownload", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(after["state"], "SUCCEEDED", "{after}");
    assert_eq!(after["packs"], done["packs"]);
    let pack = server
        .member()
        .call("GetPack", json!({"path": pack_path}))
        .await
        .unwrap();
    assert_eq!(pack["pageUrl"], page);
}

#[tokio::test]
async fn discovery_ac1_one_indexer_down_others_answer() {
    let site = FakeSite::start(|_| Reply::status(500)).await;
    let server = server_for(&site).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 0);
    assert_eq!(answer["totalSize"], 0);
    assert_eq!(answer["unreachable"], json!([INDEXER]));
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "SUSPENDED", "{indexer}");
    assert_eq!(indexer["problems"][0]["reason"], "SITE_DOWN", "{indexer}");
}
