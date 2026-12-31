//! Indexers and releases, against a fake `StepManiaOnline`.

use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::Duration,
};

use grooverr::server::{config::Config, start::start};
use serde_json::{Value as Json, json};

use grooverr_core::id;

use crate::support::{
    TestServer, config as test_config,
    etterna::{EtternaPack, etterna_site},
    files::{create_release, download_release, files_under, release_preview, songs_in, wait_state},
    folder,
    itgdb::{self, ItgdbData},
    simfile_archive::{self, ArchivePack},
    site::{Asked, FakeSite, Reply},
    smo::{
        SiteData, SmoRow, handler, pack_list, pack_ranges, sample_archive, smo_alpha_site,
        smo_alpha_site_with, smo_pack_page, smo_pack_site,
    },
    songs::{TestSong, song_zip, zip_tree, zip_with},
};

const INDEXER: &str = "indexers/stepmania-online";
const ZENIUS: &str = "indexers/zenius-i-vanisher";
const ETTERNA: &str = "indexers/etterna-online";
const ITGDB: &str = "indexers/itgdb";
const REENIGNE: &str = "indexers/reenigne";
const SIMFILE_ARCHIVE: &str = "indexers/simfile-archive";
const RELEASE: &str = "indexers/stepmania-online/releases/pack-1";
const ZENIUS_PACK: &str = "indexers/zenius-i-vanisher/releases/pack-10";
const ZENIUS_SONG: &str = "indexers/zenius-i-vanisher/releases/song-101";

async fn server_with(site: &FakeSite, adjust: impl FnOnce(&mut Config)) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [("stepmania-online", site.url.clone())].into();
    adjust(&mut config);
    let running = start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn server_for(site: &FakeSite) -> TestServer {
    server_with(site, |_| {}).await
}

fn etterna_pack(
    id: u64,
    name: &str,
    file_name: &str,
    song_count: i32,
    play_count: i64,
    size: &str,
    songs: Vec<Json>,
) -> EtternaPack {
    EtternaPack {
        id,
        name: name.to_owned(),
        file_name: file_name.to_owned(),
        song_count,
        play_count,
        size: size.to_owned(),
        songs,
    }
}

fn etterna_song(id: u64, name: &str, pack_id: u64, pack_name: &str, keys: i32) -> Json {
    json!({
        "id": id,
        "name": name,
        "artist": "Mira Vale",
        "author": "Charter One",
        "min_bpm": "150.00",
        "max_bpm": "185.00",
        "length": "122.00",
        "difficulties": [{"name": "Challenge", "msd": "24.7", "keys": keys}],
        "packs": [{"id": pack_id, "name": pack_name}],
    })
}

async fn etterna_server(packs: Vec<EtternaPack>, archive: Vec<u8>) -> (FakeSite, TestServer) {
    let site = etterna_site(packs, archive).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [("etterna-online", site.url.clone())].into();
    let running = start(config).await.unwrap();
    (site.clone(), TestServer::with(running, folder).await)
}

async fn reenigne_server(site: &FakeSite) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [("reenigne", format!("{}/simfiles/", site.url))].into();
    let running = start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn simfile_archive_server(site: &FakeSite) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [("simfile-archive", site.url.clone())].into();
    let running = start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn itgdb_server(site: &FakeSite) -> TestServer {
    itgdb_server_with(site, |_| {}).await
}

async fn itgdb_server_with(site: &FakeSite, adjust: impl FnOnce(&mut Config)) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [("itgdb", site.url.clone())].into();
    adjust(&mut config);
    let running = start(config).await.unwrap();
    TestServer::with(running, folder).await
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
    assert_eq!(list.len(), 9);
    let expected = [
        (
            "indexers/arrowcloud",
            "ArrowCloud",
            "https://arrowcloud.dance/",
            &["RANKINGS", "LEVELS", "PLAYS", "CHARTS"][..],
        ),
        (
            ETTERNA,
            "Etterna Online",
            "https://etternaonline.com/",
            &["RELEASES", "RANKINGS"][..],
        ),
        (
            "indexers/itg-packs",
            "ITG Packs",
            "https://docs.google.com/spreadsheets/d/1F1IURV1UAYiICTLhAOKIJfwUN1iG12ZOufHZuDKiP48/edit",
            &["TAGS", "EVENTS", "STEP_ARTISTS"][..],
        ),
        (
            ITGDB,
            "ITGdb",
            "https://itgdb.net/",
            &["RELEASES", "TAGS"][..],
        ),
        (
            SIMFILE_ARCHIVE,
            "Simfile Archive",
            "https://simfilearchive.dev/",
            &["RELEASES"][..],
        ),
        (
            INDEXER,
            "StepManiaOnline",
            "https://stepmaniaonline.net/",
            &["RELEASES", "STEP_ARTISTS"][..],
        ),
        (
            ZENIUS,
            "Zenius-I-vanisher",
            "https://zenius-i-vanisher.com/",
            &["RELEASES", "RANKINGS"][..],
        ),
        (
            "indexers/itgcontent",
            "itgcontent.net",
            "https://itgcontent.net/",
            &["RANKINGS"][..],
        ),
        (
            REENIGNE,
            "reenigne mirror",
            "http://mirror.reenigne.net/simfiles/",
            &["RELEASES"][..],
        ),
    ];
    for (indexer, (path, name, site_url, provides)) in list.iter().zip(expected) {
        assert_eq!(indexer["path"], path);
        assert_eq!(indexer["displayName"], name);
        assert_eq!(indexer["siteUrl"], site_url);
        assert_eq!(indexer["state"], "ACTIVE");
        assert_eq!(indexer["enabled"], true);
        assert_eq!(indexer["provides"], json!(provides));
        for absent in ["acceptsCookie", "hasCookie", "cookie", "hasReleases"] {
            assert!(indexer.get(absent).is_none(), "{absent}: {indexer}");
        }
        let got = server.call("GetIndexer", json!({"path": path})).await;
        assert_eq!(&got, indexer);
    }
    assert_eq!(site.requests().len(), 0);
}

#[tokio::test]
async fn etterna_lists_newest_packs_and_asks_nothing_twice() {
    let pack = |id, name, file| etterna_pack(id, name, file, 2, 10, "2.00 MB", vec![]);
    let packs = vec![
        pack(2, "#774 Pack", "%23774 Pack.zip"),
        pack(1, "Alpha Pack", "Alpha Pack.zip"),
    ];
    let (site, server) = etterna_server(packs, song_zip("Alpha Pack", &["First Song"])).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": ETTERNA}))
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        [
            "indexers/etterna-online/releases/pack-2".to_owned(),
            "indexers/etterna-online/releases/pack-1".to_owned(),
        ]
    );
    let first = &results(&answer)[0];
    assert_eq!(first["displayName"], "#774 Pack");
    assert_eq!(first["pageUrl"], "https://etternaonline.com/packs/2");
    assert_eq!(first["songCount"], 2);
    assert_eq!(first["sizeBytes"], "2097152");
    assert!(first.get("publishTime").is_none(), "{first}");
    assert_eq!(site.paths()[0], "/api/packs?limit=200&sort=-date");
    let asked = site.requests().len();
    let new_packs = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": ETTERNA,
                "filter": "type == \"PACK\" && pack == null",
                "order_by": "-publish_time",
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&new_packs),
        [
            "indexers/etterna-online/releases/pack-2".to_owned(),
            "indexers/etterna-online/releases/pack-1".to_owned(),
        ]
    );
    let again = server
        .member()
        .call("ListReleases", json!({"parent": ETTERNA}))
        .await
        .unwrap();
    assert_eq!(again, answer);
    assert_eq!(site.requests().len(), asked);
}

#[tokio::test]
async fn etterna_search_uses_filter_and_limit() {
    let alpha = etterna_pack(
        1,
        "Alpha Pack",
        "Alpha Pack.zip",
        1,
        10,
        "2.00 MB",
        vec![etterna_song(101, "Song One", 1, "Alpha Pack", 4)],
    );
    let beta = etterna_pack(
        2,
        "Beta Pack",
        "Beta Pack.zip",
        1,
        20,
        "1.00 MB",
        vec![etterna_song(201, "Song Two", 2, "Beta Pack", 4)],
    );
    let (site, server) =
        etterna_server(vec![alpha, beta], song_zip("Alpha Pack", &["Song One"])).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": ETTERNA, "filter": "search(\"alpha\")"}),
        )
        .await
        .unwrap();
    assert_eq!(paths(&answer), ["indexers/etterna-online/releases/pack-1"]);
    let asked = site.paths();
    assert!(
        asked[0].contains("filter[search]=alpha") || asked[0].contains("filter%5Bsearch%5D=alpha"),
        "{asked:?}"
    );
    assert!(asked[0].contains("limit=200"), "{asked:?}");
}

#[tokio::test]
async fn etterna_lists_songs_with_fields_and_no_levels() {
    let pack = etterna_pack(
        1,
        "Alpha Pack",
        "Alpha Pack.zip",
        2,
        10,
        "2.00 MB",
        vec![
            etterna_song(101, "First Song", 1, "Alpha Pack", 4),
            etterna_song(102, "Second Song", 1, "Alpha Pack", 8),
        ],
    );
    let (_site, server) = etterna_server(vec![pack], song_zip("Alpha Pack", &["First Song"])).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/etterna-online/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        [
            "indexers/etterna-online/releases/song-1-101".to_owned(),
            "indexers/etterna-online/releases/song-1-102".to_owned(),
        ]
    );
    let first = &results(&answer)[0];
    assert_eq!(first["displayName"], "First Song");
    assert_eq!(first["artist"], "Mira Vale");
    assert_eq!(first["credit"], "Charter One");
    assert_eq!(first["minBpm"], json!(150.0));
    assert_eq!(first["maxBpm"], json!(185.0));
    assert_eq!(first["lengthSeconds"], 122);
    assert_eq!(first["packDisplayName"], "Alpha Pack");
    assert_eq!(
        first["packRelease"],
        "indexers/etterna-online/releases/pack-1"
    );
    assert_eq!(first["stepsTypes"], json!(["DANCE_SINGLE"]));
    assert_eq!(first["steps"].as_array().unwrap().len(), 1);
    assert_eq!(first["steps"][0]["difficulty"], "CHALLENGE");
    assert!(first["steps"][0].get("level").is_none(), "{}", first);
    let second = &results(&answer)[1];
    assert!(second.get("stepsTypes").is_none(), "{}", second);
    assert!(second.get("steps").is_none(), "{}", second);
}

#[tokio::test]
async fn etterna_songs_read_all_pages() {
    let songs = (0..501)
        .map(|index| etterna_song(1000 + index, "Song", 1, "Alpha Pack", 4))
        .collect::<Vec<_>>();
    let pack = etterna_pack(1, "Alpha Pack", "Alpha Pack.zip", 501, 10, "2.00 MB", songs);
    let (site, server) = etterna_server(vec![pack], song_zip("Alpha Pack", &["Song"])).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/etterna-online/releases/pack-1\"",
                "max_page_size": 1000,
            }),
        )
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 501);
    let paths = site.paths();
    assert_eq!(
        paths
            .iter()
            .filter(|path| path.contains("/api/packs/1/songs?limit=500"))
            .count(),
        2,
        "{paths:?}"
    );
}

#[tokio::test]
async fn etterna_get_pack_song_and_missing() {
    let pack = etterna_pack(
        1,
        "Alpha Pack",
        "Alpha Pack.zip",
        1,
        10,
        "2.00 MB",
        vec![etterna_song(101, "First Song", 1, "Alpha Pack", 4)],
    );
    let (_site, server) = etterna_server(vec![pack], song_zip("Alpha Pack", &["First Song"])).await;
    let got = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/etterna-online/releases/pack-1"}),
        )
        .await
        .unwrap();
    assert_eq!(got["displayName"], "Alpha Pack");
    assert_eq!(got["pageUrl"], "https://etternaonline.com/packs/1");
    let song = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/etterna-online/releases/song-1-101"}),
        )
        .await
        .unwrap();
    assert_eq!(song["displayName"], "First Song");
    assert_eq!(song["type"], "SONG");
    let missing = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/etterna-online/releases/pack-99"}),
        )
        .await
        .unwrap_err();
    assert_eq!(missing.reason, "NOT_FOUND", "{missing}");
}

#[tokio::test]
async fn etterna_pack_download_and_song_then_pack_are_the_same_files() {
    let archive = song_zip("Alpha Pack", &["First Song", "Second Song"]);
    let packs = || {
        vec![etterna_pack(
            1,
            "Alpha Pack",
            "Alpha Pack.zip",
            2,
            10,
            "2.00 MB",
            vec![
                etterna_song(101, "First Song", 1, "Alpha Pack", 4),
                etterna_song(102, "Second Song", 1, "Alpha Pack", 4),
            ],
        )]
    };
    let (_site, at_once) = etterna_server(packs(), archive.clone()).await;
    at_once.refresh().await;
    let pack = "indexers/etterna-online/releases/pack-1";
    let done = download_release(&at_once, pack).await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    let files = files_under(&at_once.packs());
    assert!(
        at_once
            .packs()
            .join("Alpha Pack/First Song/song.sm")
            .is_file()
    );

    let (_site, song_then_pack) = etterna_server(packs(), archive).await;
    song_then_pack.refresh().await;
    let done = download_release(
        &song_then_pack,
        "indexers/etterna-online/releases/song-1-101",
    )
    .await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    let done = download_release(&song_then_pack, pack).await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert_eq!(files_under(&song_then_pack.packs()), files);
}

#[tokio::test]
async fn etterna_download_encodes_raw_spaces_beside_hash() {
    let pack = etterna_pack(
        2,
        "#774 Pack",
        "%23774 Pack.zip",
        1,
        10,
        "1.00 MB",
        vec![etterna_song(201, "One", 2, "#774 Pack", 4)],
    );
    let (site, server) = etterna_server(vec![pack], song_zip("#774 Pack", &["One"])).await;
    let done = download_release(&server, "indexers/etterna-online/releases/pack-2").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert!(server.packs().join("#774 Pack/One/song.sm").is_file());
    let paths = site.paths();
    assert!(
        paths.iter().any(|path| path == "/ranked/%23774%20Pack.zip"),
        "{paths:?}"
    );
}

#[tokio::test]
async fn etterna_changed_answer_is_indexer_changed() {
    let site = FakeSite::start(|_| Reply::ok("not json")).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [("etterna-online", site.url.clone())].into();
    let running = start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": ETTERNA}))
        .await
        .unwrap();
    assert_eq!(answer["unreachable"], json!([ETTERNA]));
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ETTERNA}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "FAILED", "{indexer}");
    assert_eq!(
        indexer["problems"][0]["reason"], "INDEXER_CHANGED",
        "{indexer}"
    );
}

#[tokio::test]
async fn update_indexer_changes_enabled_and_priority_without_a_cookie_field() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let list = server
        .member()
        .call("ListIndexers", json!({}))
        .await
        .unwrap();
    for absent in ["acceptsCookie", "hasCookie", "cookie"] {
        assert!(list["results"][0].get(absent).is_none(), "{absent}: {list}");
    }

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

    let ordered = server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": INDEXER, "indexer": {"priority": 3}, "update_mask": "priority"}),
        )
        .await
        .unwrap();
    assert_eq!(ordered["priority"], 3);
    assert_eq!(ordered["enabled"], false);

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
        _ => Reply::ok("not a pack list"),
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
    let before = site.requests().len();
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 0);
    assert_eq!(
        answer["unreachable"],
        json!([ETTERNA, ITGDB, REENIGNE, SIMFILE_ARCHIVE, INDEXER, ZENIUS])
    );
    assert_eq!(site.requests().len(), before);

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

    // Another version of Grooverr can perhaps read the site again.
    let server = server.started_again_with(|_| {}).await;
    let started = server.call("GetIndexer", json!({"path": INDEXER})).await;
    assert_eq!(started["state"], "ACTIVE", "{started}");
    assert!(started.get("problems").is_none(), "{started}");
}

#[tokio::test]
async fn a_problem_of_an_older_version_that_this_one_does_not_know_is_left_out() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let database = server.folder().join("config/grooverr.db");
    let conn = rusqlite::Connection::open(database).unwrap();
    for table in ["indexer", "download"] {
        let sql = format!(
            r#"UPDATE {table} SET state = 'FAILED', problems = '[{{"reason":"INDEXER_GONE_WORD","message":"Old."}}]'"#
        );
        conn.execute(&sql, []).unwrap();
    }
    drop(conn);
    let server = server.started_again().await;
    let get = json!({"path": INDEXER});
    let indexer = server.admin().call("GetIndexer", get).await.unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
    let download = server.editor().call("GetDownload", json!({"path": path}));
    let download = download.await.unwrap();
    assert_eq!(download["state"], "FAILED", "{download}");
}

#[tokio::test]
async fn a_blocked_site_suspends_and_is_asked_again_after_its_time_and_a_new_start() {
    let blocked = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&blocked);
    let site = FakeSite::start(move |path| {
        if flag.load(Ordering::Relaxed) {
            Reply::status(403)
        } else {
            handler(SiteData::default())(path)
        }
    })
    .await;
    let server = server_for(&site).await;
    let failed = server
        .admin()
        .call("TestIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(failed["state"], "SUSPENDED", "{failed}");
    assert_eq!(
        failed["problems"][0]["reason"], "INDEXER_BLOCKED",
        "{failed}"
    );
    assert_eq!(
        failed["problems"][0]["message"],
        "The site blocks programs for now. Grooverr asks it again in about a day.",
        "{failed}"
    );
    let retry: jiff::Timestamp = failed["retryTime"].as_str().unwrap().parse().unwrap();
    let wait = Duration::try_from(retry.duration_since(jiff::Timestamp::now())).unwrap();
    assert!(
        wait >= Duration::from_hours(20).saturating_sub(Duration::from_mins(1)),
        "{wait:?}"
    );
    assert!(
        wait <= Duration::from_hours(28) + Duration::from_mins(1),
        "{wait:?}"
    );

    let asked = site.requests().len();
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": INDEXER}))
        .await
        .unwrap();
    assert_eq!(site.requests().len(), asked);
    assert_eq!(answer["unreachable"], json!([INDEXER]), "{answer}");

    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "INDEXER_BLOCKED",
        "{failed}"
    );
    assert_eq!(site.requests().len(), asked);

    // A new start before its time still does not ask the site.
    blocked.store(false, Ordering::Relaxed);
    let url = site.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites.insert("stepmania-online", url);
        })
        .await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": INDEXER}))
        .await
        .unwrap();
    assert_eq!(site.requests().len(), asked);
    assert_eq!(answer["unreachable"], json!([INDEXER]), "{answer}");

    // After its time, a new start asks the site again.
    let database = server.folder().join("config/grooverr.db");
    let conn = rusqlite::Connection::open(database).unwrap();
    conn.execute(
        "UPDATE indexer SET retry_time = '2000-01-01T00:00:00.000Z' WHERE path = ?",
        [INDEXER],
    )
    .unwrap();
    let url = site.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites.insert("stepmania-online", url);
        })
        .await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": INDEXER}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 3, "{answer}");
    assert!(answer.get("unreachable").is_none(), "{answer}");
    assert!(site.requests().len() > asked);
    let active = server.call("GetIndexer", json!({"path": INDEXER})).await;
    assert_eq!(active["state"], "ACTIVE", "{active}");
    assert!(active.get("retryTime").is_none(), "{active}");
}

#[tokio::test]
async fn indexer_read_time_is_the_oldest_saved_list() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let conn = rusqlite::Connection::open(server.folder().join("config/grooverr.db")).unwrap();
    for (query, time) in [
        ("all-packs", "2026-01-03T00:00:00.000Z"),
        ("newest", "2026-01-01T00:00:00.000Z"),
        ("rankings", "2026-01-02T00:00:00.000Z"),
        ("sheet", "2026-01-04T00:00:00.000Z"),
        ("release:pack-1", "2025-01-01T00:00:00.000Z"),
    ] {
        conn.execute(
            "INSERT INTO site_answer (source, query, answer, read_time) VALUES (?, ?, '[]', ?)",
            [INDEXER, query, time],
        )
        .unwrap();
    }
    let indexer = server.call("GetIndexer", json!({"path": INDEXER})).await;
    assert_eq!(indexer["readTime"], "2026-01-01T00:00:00Z", "{indexer}");
}

#[tokio::test]
async fn five_requests_go_at_once_and_the_sixth_waits() {
    let first =
        FakeSite::start(|_| Reply::ok(r#"{"data":[{"id":1,"name":"Pack","popularity":1}]}"#)).await;
    let second = FakeSite::start(|_| Reply::ok(r#"{"built":"2026-12-28","authors":[]}"#)).await;
    let sites = [
        ("arrowcloud", first.url.clone()),
        ("itgcontent", second.url.clone()),
    ]
    .into();
    let client = Arc::new(grooverr_indexers::Indexers::new(
        reqwest::Client::new(),
        sites,
        Duration::from_millis(400),
        |_, _| None,
    ));
    let start = std::time::Instant::now();
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..6 {
        let client = Arc::clone(&client);
        tasks.spawn(async move { client.site("arrowcloud").unwrap().test().await });
    }
    let other = {
        let client = Arc::clone(&client);
        tokio::spawn(async move { client.site("itgcontent").unwrap().test().await })
    };
    while let Some(result) = tasks.join_next().await {
        result.unwrap().unwrap();
    }
    other.await.unwrap().unwrap();
    let mut times = first.times();
    times.sort();
    assert_eq!(times.len(), 6, "{times:?}");
    assert!(
        times[4].duration_since(times[0]) < Duration::from_millis(200),
        "the first five go out at once: {times:?}"
    );
    assert!(
        times[5].duration_since(times[0]) >= Duration::from_millis(350),
        "the sixth waits: {times:?}"
    );
    let other = second.times()[0];
    assert!(
        other.duration_since(start) < Duration::from_millis(200),
        "another site does not wait: {other:?}, {times:?}"
    );
}

#[tokio::test]
async fn release_search_merges_same_pack() {
    let data = SiteData {
        pack_list: pack_list(&[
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
async fn release_matches_library_pack() {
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
async fn the_next_page_and_the_same_search_ask_no_site() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    for filter in ["", "search(\"a\")"] {
        let request = json!({"parent": "indexers/-", "filter": filter, "max_page_size": 2});
        let before = site.requests().len();
        let first = server.call("ListReleases", request.clone()).await;
        let asked = site.requests().len();
        assert!(asked > before);

        let mut next = request.clone();
        next["page_token"] = first["nextPageToken"].clone();
        let next = server.call("ListReleases", next).await;
        assert_eq!((results(&first).len(), results(&next).len()), (2, 1));
        let again = server.call("ListReleases", request).await;
        assert_eq!(results(&again), results(&first));
        let one = json!({"parent": INDEXER, "filter": filter, "order_by": "-song_count"});
        assert_eq!(results(&server.call("ListReleases", one).await).len(), 3);
        for release in paths(&first).iter().chain(&paths(&next)) {
            server.call("GetRelease", json!({"path": release})).await;
        }
        assert_eq!(site.requests().len(), asked, "{:?}", site.paths());
    }
}

#[tokio::test]
async fn discovery_ac9_a_new_start_asks_no_site_again() {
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
            config.indexer_sites = [("stepmania-online", site_url)].into();
        })
        .await;
    let got = server
        .member()
        .call("GetRelease", json!({"path": RELEASE}))
        .await
        .unwrap();
    assert_eq!(got["displayName"], "Alpha");
    assert_eq!(got["type"], "PACK");
    let list = json!({"parent": INDEXER});
    let answer = server.call("ListReleases", list).await;
    assert!(has_path(&answer, RELEASE), "{answer}");
    assert_eq!(site.requests().len(), after_list);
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
async fn release_download_writes_origin_and_survives_restart() {
    let site = FakeSite::start(move |path| {
        let reply = handler(SiteData::default())(path);
        if path.starts_with("/download/pack/") {
            reply.slow(10, Duration::from_millis(50))
        } else {
            reply
        }
    })
    .await;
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
    let again = create_release(&server, RELEASE).await;
    assert_eq!(again["path"], made["path"]);
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 1);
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
        assert_eq!(song["corrected"], false, "{song}");
        assert_eq!(song["pageUrl"], page, "{song}");
    }
    assert!(server.packs().join("Alpha/One/song.sm").is_file());

    let site_url = site.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites = [("stepmania-online", site_url)].into();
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
async fn an_indexer_that_is_down_is_named() {
    let site = FakeSite::start(|_| Reply::status(500)).await;
    let server = server_for(&site).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 0);
    assert_eq!(answer["totalSize"], 0);
    assert_eq!(
        answer["unreachable"],
        json!([ETTERNA, ITGDB, REENIGNE, SIMFILE_ARCHIVE, INDEXER, ZENIUS])
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "SUSPENDED", "{indexer}");
    assert_eq!(indexer["problems"][0]["reason"], "SITE_DOWN", "{indexer}");
}

fn page(body: String) -> Reply {
    Reply::ok(body).header("Content-Type", "text/html; charset=utf-8")
}

fn zip_reply(bytes: Vec<u8>, name: &str) -> Reply {
    Reply::ok(bytes)
        .header("Content-Type", "application/zip")
        .header(
            "Content-Disposition",
            &format!("attachment; filename=\"{name}\""),
        )
}

fn root_zip(songs: &[&'static str], extra: &[(&str, &[u8])]) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    for song in songs {
        TestSong::new(song).write(folder.path());
    }
    for (name, bytes) in extra {
        fs::write(folder.path().join(name), bytes).unwrap();
    }
    zip_tree(folder.path())
}

fn zenius_latest() -> String {
    r#"<html><body><table>
        <tr><th colspan="3">Latest User Simfiles</th></tr>
        <tr><td><a href="viewsimfile.php?simfileid=101" title="First Song / Artist One">First Song</a></td>
            <td><a href="viewsimfilecategory.php?categoryid=10">First Pack</a></td><td><span>5 hours ago</span></td></tr>
        <tr><td><a href="viewsimfile.php?simfileid=102" title="Second Song / Artist Two">Second Song</a></td>
            <td><a href="viewsimfilecategory.php?categoryid=20">Second Pack</a></td><td><span>1.5 weeks ago</span></td></tr>
    </table></body></html>"#
        .to_owned()
}

fn zenius_listing() -> String {
    r#"<html><body>
        <select><option value="0">Select Simfile Category</option>
            <option value="10">First Pack</option></select>
        <select><option value="20">Second Pack</option>
            <option value="30">Third Pack</option></select>
    </body></html>"#
        .to_owned()
}

fn zenius_search(rows: &str) -> String {
    format!(
        r#"<div><h2>Search Results</h2></div><div><table>
        <thead><tr><th colspan="4">User Simfiles</th></tr>
        <tr><th>Name</th><th>SP</th><th>DP</th><th>Category</th></tr></thead>
        <tbody>{rows}</tbody></table></div>"#
    )
}

fn zenius_search_row(
    id: u64,
    title: &str,
    artist: &str,
    sp: &str,
    dp: &str,
    category: u64,
    pack: &str,
) -> String {
    format!(
        r#"<tr><td><a href="viewsimfile.php?simfileid={id}" title="{title} / {artist}">{title}</a></td>
        <td>{sp}</td><td>{dp}</td>
        <td><a href="viewsimfilecategory.php?categoryid={category}">{pack}</a></td></tr>"#
    )
}

fn zenius_category(
    id: u64,
    name: &str,
    pack: Option<&str>,
    song: u64,
    title: &str,
    artist: &str,
) -> String {
    let download = match pack {
        Some(size) => format!(
            r#"<a href="download.php?type=ddrpack&amp;categoryid={id}" title="{size} - 3 downloads">Download Pack</a>"#
        ),
        None => String::new(),
    };
    format!(
        r#"<html><body><h1>{name}</h1><input type="hidden" id="simfile-category-id" value="{id}" />
        {download}
        <table><tr>
            <td><strong><a href="viewsimfile.php?simfileid={song}" title="{title} / {artist}">{title}</a></strong></td>
            <td><a href="simfiles_getstepchart.php?simfileid={song}&amp;difficulty=basic&amp;style=dance-single">4</a></td>
            <td><a href="simfiles_getstepchart.php?simfileid={song}&amp;difficulty=expert&amp;style=dance-double">9</a></td>
        </tr></table></body></html>"#
    )
}

fn zenius_song(id: u64, title: &str, artist: &str, category: u64, pack: &str) -> String {
    format!(
        r#"<html><body><h1>{title} / {artist}</h1>
        <a href="viewsimfilecategory.php?categoryid={category}">{pack}</a>
        <table>
            <tr><td>BPM</td><td>131-190</td></tr>
            <tr><th colspan="4">Simfile Progress Information</th></tr>
            <tr><td>Single Basic</td><td><span>Done - Level 4</span></td>
                <td>Double Expert</td><td><span>Done - Level 9</span></td></tr>
            <tr><td>Single Beginner</td><td><span>None</span></td>
                <td>Double Basic</td><td><span>None</span></td></tr>
        </table>
        <a href="download.php?type=ddrsimfile&amp;simfileid={id}">ZIP</a>
        </body></html>"#
    )
}

#[derive(Clone)]
struct ZeniusData {
    latest: String,
    listing: String,
    search_title: String,
    search_artist: String,
    category10: String,
    category20: String,
    category30: String,
    song101: String,
    song102: String,
    song_archive: Vec<u8>,
    pack_archive: Vec<u8>,
}

impl ZeniusData {
    fn new() -> Self {
        let song_archive = root_zip(&["One"], &[]);
        let pack_archive = root_zip(&["One"], &[("Banner.png", b"banner")]);
        let category10 = zenius_category(
            10,
            "First Pack",
            Some("2.50mb"),
            101,
            "First Song",
            "Artist One",
        );
        let category20 = zenius_category(
            20,
            "Second Pack",
            Some("1.00mb"),
            102,
            "Second Song",
            "Artist Two",
        );
        let category30 = zenius_category(30, "Third Pack", None, 103, "Third Song", "Artist Three");
        Self {
            latest: zenius_latest(),
            listing: zenius_listing(),
            search_title: zenius_search(&zenius_search_row(
                101,
                "First Song",
                "Artist One",
                "2/4/6/8/-/-",
                "-/5/7/-/-/-",
                10,
                "First Pack",
            )),
            search_artist: zenius_search(&zenius_search_row(
                102,
                "Second Song",
                "Artist Two",
                "1/3/5/-/-/-",
                "-/-/-/-/-/-",
                20,
                "Second Pack",
            )),
            category10,
            category20,
            category30,
            song101: zenius_song(101, "First Song", "Artist One", 10, "First Pack"),
            song102: zenius_song(102, "Second Song", "Artist Two", 20, "Second Pack"),
            song_archive,
            pack_archive,
        }
    }
}

fn zenius_handler(data: ZeniusData) -> impl Fn(&Asked) -> Reply + Send + Sync + 'static {
    move |asked| {
        if asked.method == "POST" && asked.path == "/simfiles_search_ajax.php" {
            return if asked.body.starts_with("songtitle=first&") {
                page(data.search_title.clone())
            } else {
                page(data.search_artist.clone())
            };
        }
        match asked.path.as_str() {
            "/simfiles.php?category=latest-user" => page(data.latest.clone()),
            "/simfiles.php?category=simfiles" => page(data.listing.clone()),
            "/viewsimfilecategory.php?categoryid=10" => page(data.category10.clone()),
            "/viewsimfilecategory.php?categoryid=20" => page(data.category20.clone()),
            "/viewsimfilecategory.php?categoryid=30"
            | "/download.php?type=ddrpack&categoryid=30" => page(data.category30.clone()),
            "/viewsimfile.php?simfileid=101" => page(data.song101.clone()),
            "/viewsimfile.php?simfileid=102" => page(data.song102.clone()),
            "/download.php?type=ddrpack&categoryid=10" => {
                Reply::status(302).header("Location", "/zip/pack_10_tiny.zip")
            }
            "/zip/pack_10_tiny.zip" => zip_reply(data.pack_archive.clone(), "pack_10.zip"),
            path if path.starts_with("/download.php?type=ddrsimfile") => {
                zip_reply(data.song_archive.clone(), "song.zip")
            }
            _ => Reply::status(404),
        }
    }
}

async fn server_with_sites(
    stepmania: &FakeSite,
    zenius: &FakeSite,
    adjust: impl FnOnce(&mut Config),
) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [
        ("stepmania-online", stepmania.url.clone()),
        ("zenius-i-vanisher", zenius.url.clone()),
    ]
    .into();
    adjust(&mut config);
    let running = start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn zenius_server(zenius: &FakeSite) -> TestServer {
    let stepmania = FakeSite::start(|_| Reply::status(500)).await;
    server_with_sites(&stepmania, zenius, |_| {}).await
}

fn has_path(answer: &Json, release: &str) -> bool {
    results(answer)
        .iter()
        .any(|result| result["path"] == release)
}

#[tokio::test]
async fn zenius_search_uses_three_delayed_requests() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": ZENIUS, "filter": "search(\"first\")"}),
        )
        .await
        .unwrap();
    assert!(has_path(&answer, ZENIUS_SONG), "{answer}");
    assert!(
        has_path(&answer, "indexers/zenius-i-vanisher/releases/song-102"),
        "{answer}"
    );
    assert!(has_path(&answer, ZENIUS_PACK), "{answer}");
    let song = results(&answer)
        .into_iter()
        .find(|result| result["path"] == ZENIUS_SONG)
        .unwrap();
    assert_eq!(song["displayName"], "First Song");
    assert_eq!(song["artist"], "Artist One");
    assert_eq!(song["packDisplayName"], "First Pack");
    assert_eq!(song["packRelease"], ZENIUS_PACK);
    assert_eq!(song["hasPreview"], true);
    assert_eq!(song["minLevel"], 2);
    assert_eq!(song["maxLevel"], 8);
    assert_eq!(song["steps"].as_array().unwrap().len(), 6);
    let pack = results(&answer)
        .into_iter()
        .find(|result| result["path"] == ZENIUS_PACK)
        .unwrap();
    assert!(pack.get("songCount").is_none(), "{pack}");
    let asked = site.asked();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert_eq!(asked[0].method, "POST");
    assert!(asked[0].body.contains("songtitle=first"));
    assert_eq!(asked[1].method, "POST");
    assert!(asked[1].body.contains("songartist=first"));
    assert_eq!(asked[2].method, "GET");
    assert_eq!(asked[2].path, "/simfiles.php?category=simfiles");
}

#[tokio::test]
async fn zenius_pack_download_follows_redirect_and_reads_size() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    let pack = server
        .member()
        .call("GetRelease", json!({"path": ZENIUS_PACK}))
        .await
        .unwrap();
    assert_eq!(pack["displayName"], "First Pack");
    assert_eq!(pack["type"], "PACK");
    assert_eq!(pack["songCount"], 1);
    assert_eq!(pack["sizeBytes"], "2621440");
    let made = create_release(&server, ZENIUS_PACK).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let done = wait_state(&server, &path, "SUCCEEDED").await;
    assert_eq!(done["packs"].as_array().unwrap().len(), 1);
    assert!(server.packs().join("First Pack/One/song.sm").is_file());
    assert!(server.packs().join("First Pack/Banner.png").is_file());
    assert!(server.packs().join("First Pack/One/song.wav").is_file());
    let paths = site.paths();
    assert!(
        paths
            .iter()
            .any(|path| path == "/download.php?type=ddrpack&categoryid=10")
    );
    assert!(paths.iter().any(|path| path == "/zip/pack_10_tiny.zip"));
    let song = server
        .member()
        .call("GetRelease", json!({"path": ZENIUS_SONG}))
        .await
        .unwrap();
    assert_eq!(song["displayName"], "First Song");
    assert_eq!(song["artist"], "Artist One");
    assert_eq!(song["packDisplayName"], "First Pack");
    assert_eq!(song["packRelease"], ZENIUS_PACK);
    assert_eq!(song["minLevel"], 4);
    assert_eq!(song["maxLevel"], 9);
    assert_eq!(song["minBpm"], json!(131.0));
    assert_eq!(song["maxBpm"], json!(190.0));
    assert_eq!(song["steps"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn zenius_song_file_that_fails_leaves_the_indexer_active() {
    let zenius = zenius_handler(ZeniusData::new());
    let site = FakeSite::start_asked(move |asked| match asked.path.as_str() {
        "/download.php?type=ddrsimfile&simfileid=101" => page("<p>Not now</p>".to_owned()),
        _ => zenius(asked),
    })
    .await;
    let server = zenius_server(&site).await;
    let made = create_release(&server, ZENIUS_SONG).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "LINK_UNSUPPORTED",
        "{failed}"
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ZENIUS}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
}

#[tokio::test]
async fn zenius_pack_without_download_pack_stays_active() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    let pack = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/zenius-i-vanisher/releases/pack-30"}),
        )
        .await
        .unwrap();
    assert_eq!(pack["displayName"], "Third Pack");
    assert_eq!(pack["songCount"], 1);
    assert!(pack.get("sizeBytes").is_none(), "{pack}");
    let before = site
        .paths()
        .iter()
        .filter(|path| *path == "/viewsimfilecategory.php?categoryid=30")
        .count();
    let made = create_release(&server, "indexers/zenius-i-vanisher/releases/pack-30").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(failed["problems"][0]["reason"], "NO_ARCHIVE", "{failed}");
    assert_eq!(
        site.paths()
            .iter()
            .filter(|path| *path == "/viewsimfilecategory.php?categoryid=30")
            .count(),
        before
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ZENIUS}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
    assert!(indexer.get("problems").is_none(), "{indexer}");
}

#[tokio::test]
async fn pack_release_filter_lists_songs() {
    let zenius = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let stepmania = FakeSite::start(|_| Reply::status(500)).await;
    let server = server_with_sites(&stepmania, &zenius, |_| {}).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": format!("pack_release == \"{ZENIUS_PACK}\" && type == \"SONG\"")
            }),
        )
        .await
        .unwrap();
    assert_eq!(paths(&answer), vec![ZENIUS_SONG.to_owned()], "{answer}");
    assert_eq!(results(&answer)[0]["packDisplayName"], "First Pack");
    assert_eq!(results(&answer)[0]["minLevel"], 4);
    assert_eq!(results(&answer)[0]["maxLevel"], 9);
    assert!(answer.get("unreachable").is_none(), "{answer}");
    let asked = zenius.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].method, "GET");
    assert_eq!(asked[0].path, "/viewsimfilecategory.php?categoryid=10");
}

#[tokio::test]
async fn discovery_ac1_one_indexer_down_keeps_others() {
    let stepmania = FakeSite::start(|_| Reply::status(500)).await;
    let zenius = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = server_with_sites(&stepmania, &zenius, |_| {}).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": "indexers/-", "filter": "search(\"first\")"}),
        )
        .await
        .unwrap();
    assert!(has_path(&answer, ZENIUS_SONG), "{answer}");
    assert!(has_path(&answer, ZENIUS_PACK), "{answer}");
    assert_eq!(
        answer["unreachable"],
        json!([ETTERNA, ITGDB, REENIGNE, SIMFILE_ARCHIVE, INDEXER]),
        "{answer}"
    );
    let down = server
        .member()
        .call("GetIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(down["state"], "SUSPENDED", "{down}");
    let active = server
        .member()
        .call("GetIndexer", json!({"path": ZENIUS}))
        .await
        .unwrap();
    assert_eq!(active["state"], "ACTIVE", "{active}");
}

#[tokio::test]
async fn zenius_song_goes_in_pack_and_pack_completes_it() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    server.refresh().await;
    let made = create_release(&server, ZENIUS_SONG).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let done = wait_state(&server, &path, "SUCCEEDED").await;
    assert!(done["song"].as_str().is_some(), "{done}");
    assert!(server.packs().join("First Pack/One/song.sm").is_file());
    assert!(!server.packs().join("Singles").exists());
    let packs = server.list("ListPacks", json!({})).await;
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0]["displayName"], "First Pack");
    assert_eq!(
        packs[0]["pageUrl"],
        format!("{}/viewsimfilecategory.php?categoryid=10", site.url),
        "{packs:?}"
    );
    assert_eq!(packs[0]["incomplete"], true, "{packs:?}");
    let made = create_release(&server, ZENIUS_PACK).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let packs = server.list("ListPacks", json!({})).await;
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0]["incomplete"], false, "{packs:?}");
}

#[tokio::test]
async fn discovery_ac5_song_then_pack_from_indexer_same_files() {
    let data = ZeniusData::new();
    let site = FakeSite::start_asked(zenius_handler(data)).await;
    let server = zenius_server(&site).await;
    server.refresh().await;
    let made = create_release(&server, ZENIUS_SONG).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let made = create_release(&server, ZENIUS_PACK).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let one_then_pack = files_under(&server.packs());
    let _ = server.stop().await;

    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    server.refresh().await;
    let made = create_release(&server, ZENIUS_PACK).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let pack_at_once = files_under(&server.packs());
    let _ = server.stop().await;
    assert_eq!(one_then_pack, pack_at_once);
}

async fn smo_alpha() -> (FakeSite, TestServer) {
    let site = FakeSite::start(smo_alpha_site()).await;
    let server = server_for(&site).await;
    (site, server)
}

async fn smo_alpha_with(archive: Vec<u8>) -> (FakeSite, TestServer) {
    let site = FakeSite::start(smo_alpha_site_with(Some(archive))).await;
    let server = server_for(&site).await;
    (site, server)
}

#[tokio::test]
async fn discovery_ac7_listing_pack_songs_reads_no_archive() {
    let (site, server) = smo_alpha().await;
    let song_91 = "indexers/stepmania-online/releases/song-91";
    let song_92 = "indexers/stepmania-online/releases/song-92";
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/stepmania-online/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
    assert_eq!(paths(&answer), vec![song_91.to_owned(), song_92.to_owned()]);
    let first = &results(&answer)[0];
    assert_eq!(first["type"], "SONG");
    assert_eq!(first["displayName"], "First Song");
    assert_eq!(first["artist"], "Artist One");
    assert_eq!(first["lengthSeconds"], 112);
    assert_eq!(first["minBpm"], json!(150.0));
    assert_eq!(first["maxBpm"], json!(190.0));
    assert_eq!(first["credit"], "Charter One");
    assert_eq!(first["minLevel"], 3);
    assert_eq!(first["maxLevel"], 9);
    assert_eq!(
        first["packRelease"],
        "indexers/stepmania-online/releases/pack-1"
    );
    assert_eq!(first["packDisplayName"], "Alpha");
    assert_eq!(first["hasPreview"], true);
    assert_eq!(first["stepsTypes"].as_array().unwrap().len(), 2);
    assert!(first.get("steps").is_none(), "{first}");
    assert!(first["pageUrl"].as_str().unwrap().ends_with("/song/91"));
    let second = &results(&answer)[1];
    assert_eq!(second["minBpm"], json!(131.0));
    assert_eq!(second["maxBpm"], json!(131.0));
    assert_eq!(second["minLevel"], 4);
    assert_eq!(second["maxLevel"], 17);
    assert_eq!(second["stepsTypes"].as_array().unwrap().len(), 1);
    assert!(
        !site
            .paths()
            .iter()
            .any(|path| path.starts_with("/download/")),
        "{:?}",
        site.paths()
    );
}

#[tokio::test]
async fn stepmania_song_page_adds_steps_and_pack() {
    let (site, server) = smo_alpha().await;
    let song = "indexers/stepmania-online/releases/song-91";
    let got = server
        .member()
        .call("GetRelease", json!({"path": song}))
        .await
        .unwrap();
    assert_eq!(got["steps"].as_array().unwrap().len(), 3);
    assert_eq!(got["minLevel"], 3);
    assert_eq!(got["maxLevel"], 12);
    assert_eq!(got["packDisplayName"], "Alpha");
    assert_eq!(got["displayName"], "First Song");
    assert_eq!(
        site.paths()
            .iter()
            .filter(|path| *path == "/song/91")
            .count(),
        1,
        "{:?}",
        site.paths()
    );
}

#[tokio::test]
async fn stepmania_get_release_keeps_list_fields_and_adds_steps() {
    let (site, server) = smo_alpha().await;
    let song = "indexers/stepmania-online/releases/song-91";
    server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/stepmania-online/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
    let got = server
        .member()
        .call("GetRelease", json!({"path": song}))
        .await
        .unwrap();
    assert_eq!(got["displayName"], "First Song");
    assert_eq!(got["artist"], "Artist One");
    assert_eq!(got["lengthSeconds"], 112);
    assert_eq!(got["minBpm"], json!(150.0));
    assert_eq!(got["credit"], "Charter One");
    assert_eq!(got["packDisplayName"], "Alpha");
    assert_eq!(got["steps"].as_array().unwrap().len(), 3);
    assert_eq!(got["maxLevel"], 12);
    assert_eq!(
        site.paths()
            .iter()
            .filter(|path| *path == "/song/91")
            .count(),
        1,
        "{:?}",
        site.paths()
    );
}

#[tokio::test]
async fn stepmania_pack_page_without_markers_is_changed() {
    let data = SiteData {
        pages: vec![(
            "/pack/1".to_owned(),
            "<html><body>changed page</body></html>".to_owned(),
        )],
        ..SiteData::default()
    };
    let site = FakeSite::start(handler(data)).await;
    let server = server_for(&site).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/stepmania-online/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
    assert!(results(&answer).is_empty(), "{answer}");
    assert_eq!(answer["unreachable"], json!([INDEXER]), "{answer}");
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "FAILED", "{indexer}");
    assert_eq!(indexer["problems"][0]["reason"], "INDEXER_CHANGED");
}

#[tokio::test]
async fn get_release_asks_song_page_only_when_list_had_no_steps() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    let listed = server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let song = results(&listed)
        .into_iter()
        .find(|result| result["path"] == ZENIUS_SONG)
        .unwrap();
    assert!(song.get("steps").is_none(), "{song}");
    let song_page = "/viewsimfile.php?simfileid=101";
    assert_eq!(
        site.paths()
            .iter()
            .filter(|path| *path == song_page)
            .count(),
        0
    );
    let got = server
        .member()
        .call("GetRelease", json!({"path": ZENIUS_SONG}))
        .await
        .unwrap();
    assert_eq!(got["steps"].as_array().unwrap().len(), 2);
    assert_eq!(got["minBpm"], json!(131.0));
    assert_eq!(got["maxBpm"], json!(190.0));
    assert_eq!(got["packDisplayName"], "First Pack");
    assert_eq!(
        site.paths()
            .iter()
            .filter(|path| *path == song_page)
            .count(),
        1
    );
    server
        .member()
        .call("GetRelease", json!({"path": ZENIUS_SONG}))
        .await
        .unwrap();
    assert_eq!(
        site.paths()
            .iter()
            .filter(|path| *path == song_page)
            .count(),
        1
    );
}

#[tokio::test]
async fn download_of_listed_song_asks_no_song_page() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    let listed = server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    assert!(has_path(&listed, ZENIUS_SONG));
    let made = create_release(&server, ZENIUS_SONG).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    assert_eq!(
        site.paths()
            .iter()
            .filter(|path| *path == "/viewsimfile.php?simfileid=101")
            .count(),
        0,
        "{:?}",
        site.paths()
    );
}

async fn library_links_songs() -> (TestServer, String, String, String) {
    let server = TestServer::start().await;
    let folder = server.packs().join("Alpha Pack");
    TestSong::new("Shared Song")
        .with_artist("One")
        .with_charts(vec![("dance-single", "Hard", 7, "1000\n0100\n0010\n0001")])
        .write_in(&folder, "Shared One");
    TestSong::new("Shared Song")
        .with_artist("Two")
        .with_charts(vec![("dance-single", "Hard", 7, "0100\n0010\n0001\n1000")])
        .write_in(&folder, "Shared Two");
    TestSong::new("日本語")
        .with_translit_title("Translit Song")
        .with_charts(vec![("dance-single", "Hard", 7, "0010\n0001\n1000\n0100")])
        .write_in(&folder, "Japanese");
    server.refresh().await;
    let songs = server
        .list(
            "ListSongs",
            json!({"parent": "packs/-", "include_copies": true}),
        )
        .await;
    let pack_path = songs[0]["pack"].as_str().unwrap().to_owned();
    let path_of = |folder: &str| {
        songs
            .iter()
            .find(|song| song["folderName"] == folder)
            .unwrap()["path"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let shared_two = path_of("Shared Two");
    let translit = path_of("Japanese");
    (server, pack_path, shared_two, translit)
}

fn links_pack_page() -> String {
    let row = |id, title, artist| SmoRow {
        id,
        title,
        artist: Some(artist),
        length: "1:00",
        bpm: "120",
        credit: "",
        styles: "dance-single",
        meters: "7",
    };
    smo_pack_page(
        "alpha pack",
        &[
            row(91, "shared song", "Two"),
            row(92, "Translit Song", "Nobody"),
            row(93, "shared song", "Nobody"),
            row(94, "Missing Song", "One"),
        ],
    )
}

#[tokio::test]
async fn release_song_links_library_by_names() {
    let (server, pack_path, shared_two, translit) = library_links_songs().await;
    let data = SiteData {
        pages: vec![("/pack/1".to_owned(), links_pack_page())],
        ..SiteData::default()
    };
    let site = FakeSite::start(handler(data)).await;
    let site_url = site.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites = [("stepmania-online", site_url)].into();
        })
        .await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/stepmania-online/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
    let found = results(&answer);
    assert_eq!(found.len(), 4, "{answer}");
    for release in &found {
        assert_eq!(release["pack"], pack_path, "{release}");
    }
    assert_eq!(found[0]["song"], shared_two);
    assert_eq!(found[1]["song"], translit);
    assert!(found[2].get("song").is_none(), "{}", found[2]);
    assert!(found[3].get("song").is_none(), "{}", found[3]);
}

#[tokio::test]
async fn release_song_links_library_by_origin_page() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    server.refresh().await;
    let made = create_release(&server, ZENIUS_SONG).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let packs = server.list("ListPacks", json!({})).await;
    let pack_path = packs[0]["path"].as_str().unwrap().to_owned();
    let songs = server
        .list(
            "ListSongs",
            json!({"parent": pack_path, "include_copies": true}),
        )
        .await;
    let song_path = songs[0]["path"].as_str().unwrap().to_owned();
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": ZENIUS, "filter": "search(\"first\")"}),
        )
        .await
        .unwrap();
    let song = results(&answer)
        .into_iter()
        .find(|result| result["path"] == ZENIUS_SONG)
        .unwrap();
    assert_eq!(song["displayName"], "First Song");
    assert_eq!(song["pack"], pack_path, "{song}");
    assert_eq!(song["song"], song_path, "{song}");
}

async fn list_alpha_songs(server: &TestServer) {
    server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/stepmania-online/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn a_pack_file_that_fails_leaves_indexer_active() {
    let works = handler(SiteData::default());
    let site = FakeSite::start(move |path| {
        if path.starts_with("/download/pack/") {
            page("<html><body>A web page</body></html>".to_owned())
        } else {
            works(path)
        }
    })
    .await;
    let server = server_for(&site).await;
    server.refresh().await;
    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "LINK_UNSUPPORTED",
        "{failed}"
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
    assert!(indexer.get("problems").is_none(), "{indexer}");
}

#[tokio::test]
async fn stepmania_song_download_makes_a_zip_of_one_folder() {
    let archive = song_zip("Alpha", &["First Song", "Second Song"]);
    let (site, server) = smo_alpha_with(archive).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    let song = "indexers/stepmania-online/releases/song-91";
    download_release(&server, song).await;
    assert!(server.packs().join("Alpha/First Song/song.sm").is_file());
    assert!(!server.packs().join("Alpha/Second Song").exists());
    let ranges = pack_ranges(&site);
    assert_eq!(ranges.len(), 2, "{ranges:?}");
    assert_eq!(ranges[0].as_deref(), Some("bytes=-1048576"));
    assert!(ranges[1].as_deref().unwrap().starts_with("bytes="));
}

#[tokio::test]
async fn stepmania_second_song_of_a_pack_asks_one_range() {
    let archive = song_zip("Alpha", &["First Song", "Second Song"]);
    let (site, server) = smo_alpha_with(archive).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    download_release(&server, "indexers/stepmania-online/releases/song-91").await;
    let after_first = pack_ranges(&site).len();
    download_release(&server, "indexers/stepmania-online/releases/song-92").await;
    let ranges = pack_ranges(&site);
    assert_eq!(ranges.len(), after_first + 1, "{ranges:?}");
    assert_eq!(ranges[0].as_deref(), Some("bytes=-1048576"));
    assert!(server.packs().join("Alpha/Second Song/song.sm").is_file());
}

#[tokio::test]
async fn stepmania_not_in_archive_keeps_indexer_active() {
    let archive = zip_with(&[("Alpha/Other/song.sm".to_owned(), b"not the song".to_vec())]);
    let (site, server) = smo_alpha_with(archive).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    let made = create_release(&server, "indexers/stepmania-online/releases/song-91").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "NOT_IN_ARCHIVE",
        "{failed}"
    );
    assert!(
        failed["problems"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Get the whole pack")
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
    assert!(indexer.get("problems").is_none(), "{indexer}");
    assert!(pack_ranges(&site).len() <= 2);
}

/// A pack whose folders have the names in `folders`, with the title of the song in each.
fn renamed_pack(folders: &[(&str, &'static str)]) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    for (name, title) in folders {
        TestSong::new(title).write_in(&folder.path().join("Alpha"), name);
    }
    zip_tree(folder.path())
}

#[tokio::test]
async fn stepmania_finds_a_song_by_its_title_if_no_folder_has_its_name() {
    let archive = renamed_pack(&[
        ("Another Name", "Not On The Page"),
        ("Premier Chant", "First Song"),
        ("Second Song", "Second Song"),
    ]);
    let (site, server) = smo_alpha_with(archive).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    let done = download_release(&server, "indexers/stepmania-online/releases/song-91").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert!(server.packs().join("Alpha/Premier Chant/song.sm").is_file());
    assert_eq!(songs_in(&server.packs()), ["Alpha/Premier Chant"]);
    // The end, and the two folders that have the name of no song.
    assert_eq!(pack_ranges(&site).len(), 3);
}

#[tokio::test]
async fn stepmania_trusts_the_title_and_not_the_folder() {
    let archive = renamed_pack(&[("First Song", "Second Song"), ("Other", "First Song")]);
    let (_site, server) = smo_alpha_with(archive).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    let done = download_release(&server, "indexers/stepmania-online/releases/song-91").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert_eq!(songs_in(&server.packs()), ["Alpha/Other"]);
}

#[tokio::test]
async fn stepmania_two_folders_that_fit_are_not_in_archive() {
    let archive = zip_with(&[
        ("Alpha/First Song/song.sm".to_owned(), b"one".to_vec()),
        ("Alpha/First Song (2)/song.sm".to_owned(), b"two".to_vec()),
    ]);
    let (_site, server) = smo_alpha_with(archive).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    let made = create_release(&server, "indexers/stepmania-online/releases/song-91").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "NOT_IN_ARCHIVE",
        "{failed}"
    );
}

#[tokio::test]
async fn stepmania_without_ranges_is_not_in_archive() {
    let archive = song_zip("Alpha", &["First Song", "Second Song"]);
    let inner = smo_alpha_site_with(Some(archive));
    let site = FakeSite::start(move |path| {
        let reply = inner(path);
        if path.starts_with("/download/pack/") {
            reply.ignore_range()
        } else {
            reply
        }
    })
    .await;
    let server = server_for(&site).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    let made = create_release(&server, "indexers/stepmania-online/releases/song-91").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "NOT_IN_ARCHIVE",
        "{failed}"
    );
}

#[tokio::test]
async fn stepmania_two_songs_at_once_ask_the_end_once() {
    use grooverr_proto::v1::{Release, release::Type};
    use std::time::Duration;

    let archive = song_zip("Alpha", &["First Song", "Second Song"]);
    let site = FakeSite::start(smo_alpha_site_with(Some(archive))).await;
    let client = grooverr_indexers::Indexers::new(
        reqwest::Client::new(),
        [("stepmania-online", site.url.clone())].into(),
        Duration::from_nanos(1),
        grooverr_deadsync::song::title,
    );
    let online = client.site("stepmania-online").unwrap();
    let release = |id: &str, title: &str| Release {
        path: Some(format!("indexers/stepmania-online/releases/song-{id}")),
        display_name: Some(title.to_owned()),
        r#type: Some(Type::SONG.into()),
        pack_release: Some("indexers/stepmania-online/releases/pack-1".to_owned()),
        ..Release::default()
    };
    let first_release = release("91", "First Song");
    let second_release = release("92", "Second Song");
    let (first, second) = tokio::join!(
        online.download(&first_release),
        online.download(&second_release),
    );
    let mut first = first.unwrap();
    let mut second = second.unwrap();
    while first.chunk().await.unwrap().is_some() {}
    while second.chunk().await.unwrap().is_some() {}
    let ranges = pack_ranges(&site);
    assert_eq!(ranges.len(), 3, "{ranges:?}");
    assert_eq!(
        ranges
            .iter()
            .filter(|range| range.as_deref() == Some("bytes=-1048576"))
            .count(),
        1,
        "{ranges:?}"
    );
}

#[tokio::test]
async fn discovery_ac8_preview_then_download_asks_no_file() {
    let (site, server) = smo_alpha_with(sample_archive("Alpha")).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    let song = "indexers/stepmania-online/releases/song-91";
    let preview = release_preview(&server, song).await;
    assert_eq!(preview["path"], format!("{song}/preview"));
    assert_eq!(preview["audioUrl"], format!("/media/{song}/audio"));
    assert_eq!(preview["sampleOffsetSeconds"], 0.5);
    assert_eq!(preview["sampleLengthSeconds"], 1.0);
    assert_eq!(preview["steps"].as_array().unwrap().len(), 1);
    assert!(
        server
            .folder()
            .join("config/previews/stepmania-online--song-91/archive.zip")
            .is_file()
    );
    let before = site
        .asked()
        .iter()
        .filter(|asked| asked.path == "/download/pack/1/")
        .count();
    assert_eq!(before, 2, "{:?}", site.asked());
    download_release(&server, song).await;
    let after = site
        .asked()
        .iter()
        .filter(|asked| asked.path == "/download/pack/1/")
        .count();
    assert_eq!(after, before, "{:?}", site.asked());
    assert!(server.packs().join("Alpha/First Song/song.sm").is_file());
}

#[tokio::test]
async fn preview_ac5_preview_adds_nothing_to_library() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    server.refresh().await;
    server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let preview = release_preview(&server, ZENIUS_SONG).await;
    assert_eq!(preview["steps"].as_array().unwrap().len(), 1);
    assert_eq!(server.list("ListPacks", json!({})).await.len(), 0);
    assert_eq!(
        server
            .list("ListSongs", json!({"parent": "packs/-"}))
            .await
            .len(),
        0
    );
    assert_eq!(server.list("ListCharts", json!({})).await.len(), 0);
}

#[tokio::test]
async fn preview_ac4_listing_songs_fetches_no_preview() {
    let (site, server) = smo_alpha_with(sample_archive("Alpha")).await;
    list_alpha_songs(&server).await;
    assert!(
        !site
            .paths()
            .iter()
            .any(|path| path.starts_with("/download/")),
        "{:?}",
        site.paths()
    );
    assert!(!server.folder().join("config/previews").exists());
}

async fn preview_audio(server: &TestServer, release: &str) -> (String, usize) {
    let preview = release_preview(server, release).await;
    let audio = preview["audioUrl"].as_str().unwrap().to_owned();
    (audio, preview["steps"].as_array().unwrap().len())
}

#[tokio::test]
async fn release_preview_audio_needs_login_and_serves_ranges() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let (audio, steps) = preview_audio(&server, ZENIUS_SONG).await;
    assert!(steps > 0);
    assert_eq!(server.nobody().get(&audio).await.status(), 401);
    let full = server.member().get(&audio).await;
    assert_eq!(full.status(), 200);
    let response = server
        .member()
        .with(reqwest::header::RANGE, "bytes=0-3")
        .get(&audio)
        .await;
    assert_eq!(response.status(), 206);
    assert!(
        response.headers()["content-range"]
            .to_str()
            .unwrap()
            .starts_with("bytes 0-3/")
    );
    assert_eq!(response.bytes().await.unwrap().as_ref(), b"RIFF");

    let preview_folder = server
        .folder()
        .join("config/previews/zenius-i-vanisher--song-101");
    fs::remove_dir_all(preview_folder).unwrap();
    let before = site.asked().len();
    assert_eq!(server.member().get(&audio).await.status(), 404);
    assert_eq!(site.asked().len(), before);
}

#[tokio::test]
async fn release_preview_of_a_pack_asks_no_site() {
    let site = FakeSite::start(smo_alpha_site()).await;
    let server = server_for(&site).await;
    let failure = server
        .member()
        .call(
            "GetReleasePreview",
            json!({"path": "indexers/stepmania-online/releases/pack-1/preview"}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD", "{failure}");
    assert_eq!(site.asked().len(), 0);
}

#[tokio::test]
async fn two_preview_calls_at_once_ask_once() {
    let inner = zenius_handler(ZeniusData::new());
    let site = FakeSite::start_asked(move |asked| {
        let reply = inner(asked);
        if asked.path.starts_with("/download.php?type=ddrsimfile") {
            reply.slow(4, Duration::from_millis(50))
        } else {
            reply
        }
    })
    .await;
    let server = zenius_server(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let first = server.member().clone();
    let second = server.member().clone();
    let path = format!("{ZENIUS_SONG}/preview");
    let (one, two) = tokio::join!(
        first.call("GetReleasePreview", json!({"path": path})),
        second.call("GetReleasePreview", json!({"path": path})),
    );
    assert_eq!(one.unwrap(), two.unwrap());
    let files = site
        .asked()
        .iter()
        .filter(|asked| asked.path == "/download.php?type=ddrsimfile&simfileid=101")
        .count();
    assert_eq!(files, 1, "{:?}", site.asked());
}

#[tokio::test]
async fn release_preview_refuses_an_unsafe_archive() {
    let archive = zip_with(&[("Song/../evil.sm".to_owned(), b"unsafe".to_vec())]);
    let data = ZeniusData {
        song_archive: archive,
        ..ZeniusData::new()
    };
    let site = FakeSite::start_asked(zenius_handler(data)).await;
    let server = zenius_server(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let failure = server
        .member()
        .call(
            "GetReleasePreview",
            json!({"path": format!("{ZENIUS_SONG}/preview")}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM", "{failure}");
    assert_eq!(
        failure.json["details"][1]["debug"]["reason"], "ARCHIVE_REFUSED",
        "{failure}"
    );
}

#[tokio::test]
async fn discovery_ac5_stepmania_song_then_pack_same_files() {
    let archive = song_zip("Alpha", &["First Song", "Second Song"]);
    let (_, server) = smo_alpha_with(archive.clone()).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    download_release(&server, "indexers/stepmania-online/releases/song-91").await;
    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let one_then_pack = files_under(&server.packs());
    let _ = server.stop().await;

    let (_, server) = smo_alpha_with(archive).await;
    server.refresh().await;
    let made = create_release(&server, RELEASE).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let pack_at_once = files_under(&server.packs());
    let _ = server.stop().await;
    assert_eq!(one_then_pack, pack_at_once);
}

#[tokio::test]
async fn release_preview_removes_a_leftover_temp_folder() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let root = server.folder().join("config/previews");
    let leftover = root.join(".tmp-zenius-i-vanisher--song-101");
    fs::create_dir_all(&leftover).unwrap();
    fs::write(leftover.join("part"), b"x").unwrap();
    let preview = release_preview(&server, ZENIUS_SONG).await;
    assert_eq!(preview["steps"].as_array().unwrap().len(), 1);
    assert!(!leftover.exists());
}

fn zenius_with_slow_song(slow_id: u64) -> impl Fn(&Asked) -> Reply + Send + Sync + 'static {
    let inner = zenius_handler(ZeniusData::new());
    move |asked| {
        let reply = inner(asked);
        if asked.path.starts_with(&format!(
            "/download.php?type=ddrsimfile&simfileid={slow_id}"
        )) {
            reply.slow(20, Duration::from_millis(100))
        } else {
            reply
        }
    }
}

#[tokio::test]
async fn preview_audio_does_not_wait_for_another_preview() {
    let site = FakeSite::start_asked(zenius_with_slow_song(102)).await;
    let server = zenius_server(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let first = release_preview(&server, ZENIUS_SONG).await;
    let audio = first["audioUrl"].as_str().unwrap().to_owned();
    let client = server.member().clone();
    let slow_path = format!("{ZENIUS}/releases/song-102/preview");
    let preview = tokio::spawn(async move {
        let _ = client
            .call("GetReleasePreview", json!({"path": slow_path}))
            .await;
    });
    server
        .until(async || {
            site.asked()
                .iter()
                .any(|asked| asked.path == "/download.php?type=ddrsimfile&simfileid=102")
        })
        .await;
    let response = tokio::time::timeout(Duration::from_millis(200), server.member().get(&audio))
        .await
        .expect("the audio waited for the other preview");
    assert_eq!(response.status(), 200);
    preview.await.unwrap();
}

fn archive_with_sm_and_ssc() -> Vec<u8> {
    let tmp = tempfile::tempdir().unwrap();
    TestSong::new("One").write(tmp.path());
    let ssc = "\
#VERSION:0.83;\n#TITLE:First Song;\n#ARTIST:Artist One;\n#MUSIC:song.wav;\n\
#OFFSET:0;\n#BPMS:0=120;\n#STOPS:;\n#NOTEDATA:;\n#STEPSTYPE:dance-single;\n\
#DIFFICULTY:Easy;\n#METER:2;\n#NOTES:\n1000\n0000\n0000\n0000\n;\n";
    fs::write(tmp.path().join("One/song.ssc"), ssc).unwrap();
    zip_tree(tmp.path())
}

#[tokio::test]
async fn preview_uses_the_library_simfile_not_the_first_name() {
    let data = ZeniusData {
        song_archive: archive_with_sm_and_ssc(),
        ..ZeniusData::new()
    };
    let site = FakeSite::start_asked(zenius_handler(data)).await;
    let server = zenius_server(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let preview = release_preview(&server, ZENIUS_SONG).await;
    let steps = preview["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 1, "{preview}");
    assert_eq!(steps[0]["difficulty"], "EASY", "{preview}");
    assert_eq!(steps[0]["level"], 2, "{preview}");
}

#[tokio::test]
async fn a_download_waiting_for_a_preview_can_be_stopped() {
    let site = FakeSite::start_asked(zenius_with_slow_song(101)).await;
    let server = zenius_server(&site).await;
    server
        .member()
        .call("ListReleases", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    let client = server.member().clone();
    let preview_path = format!("{ZENIUS_SONG}/preview");
    let preview = tokio::spawn(async move {
        let _ = client
            .call("GetReleasePreview", json!({"path": preview_path}))
            .await;
    });
    server
        .until(async || {
            site.asked()
                .iter()
                .any(|asked| asked.path == "/download.php?type=ddrsimfile&simfileid=101")
        })
        .await;
    let waiting = create_release(&server, ZENIUS_SONG).await;
    let waiting_path = waiting["path"].as_str().unwrap().to_owned();
    wait_state(&server, &waiting_path, "DOWNLOADING").await;
    server
        .editor()
        .call("DeleteDownload", json!({"path": waiting_path}))
        .await
        .unwrap();
    let made = create_release(&server, ZENIUS_PACK).await;
    let pack_path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &pack_path, "SUCCEEDED").await;
    let waits = preview.is_finished();
    assert!(!waits, "the worker stayed on the deleted download");
    preview.await.unwrap();
}

#[tokio::test]
async fn stepmania_not_found_on_a_range_stays_active() {
    for fail_span in [false, true] {
        let inner = smo_alpha_site_with(Some(song_zip("Alpha", &["First Song", "Second Song"])));
        let site = FakeSite::start_asked(move |asked| {
            if asked.path == "/download/pack/1/" && asked.range.is_some() {
                let suffix = asked.range.as_deref().unwrap().starts_with("bytes=-");
                if !fail_span || !suffix {
                    return Reply::status(404);
                }
            }
            inner(&asked.path)
        })
        .await;
        let server = server_for(&site).await;
        server.refresh().await;
        list_alpha_songs(&server).await;
        let made = create_release(&server, "indexers/stepmania-online/releases/song-91").await;
        let path = made["path"].as_str().unwrap().to_owned();
        let failed = wait_state(&server, &path, "FAILED").await;
        assert_eq!(
            failed["problems"][0]["reason"], "LINK_UNSUPPORTED",
            "{failed}"
        );
        let indexer = server
            .member()
            .call("GetIndexer", json!({"path": INDEXER}))
            .await
            .unwrap();
        assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
        let _ = server.stop().await;
    }
}

#[tokio::test]
async fn a_song_file_that_is_not_zip_leaves_indexer_active() {
    let site = FakeSite::start(smo_alpha_site_with(Some(b"Rar!".to_vec()))).await;
    let server = server_for(&site).await;
    server.refresh().await;
    list_alpha_songs(&server).await;
    let made = create_release(&server, "indexers/stepmania-online/releases/song-91").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "LINK_UNSUPPORTED",
        "{failed}"
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": INDEXER}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
    assert!(indexer.get("problems").is_none(), "{indexer}");
}

/// A site that works until `down` is set to 1, and has another pack from 2 on.
async fn site_that_stops() -> (FakeSite, Arc<AtomicU8>) {
    let down = Arc::new(AtomicU8::new(0));
    let mode = Arc::clone(&down);
    let works = handler(SiteData::default());
    let site = FakeSite::start(move |path| match mode.load(Ordering::Relaxed) {
        0 => works(path),
        1 => Reply::status(503).header("Retry-After", "60"),
        _ => Reply::ok(pack_list(&[(2, "Other", 1, 1, "9ms")])),
    })
    .await;
    (site, down)
}

#[tokio::test]
async fn an_old_answer_asks_the_site_again() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_with(&site, |config| config.site_cache = Duration::ZERO).await;
    let list = json!({"parent": INDEXER});
    server.call("ListReleases", list.clone()).await;
    let asked = site.requests().len();
    server.call("ListReleases", list).await;
    assert_eq!(site.requests().len(), asked * 2);
}

#[tokio::test]
async fn refresh_indexer_asks_the_site_at_the_next_list_only() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let list = json!({"parent": INDEXER});
    let first = server.call("ListReleases", list.clone()).await;
    let asked = site.requests().len();
    let refresh = json!({"path": INDEXER});
    let indexer = server.member().call("RefreshIndexer", refresh).await;
    assert_eq!(indexer.unwrap()["path"], INDEXER);
    assert_eq!(site.requests().len(), asked);
    let second = server.call("ListReleases", list.clone()).await;
    assert_eq!(site.requests().len(), asked * 2);
    let time = |answer: &Json| {
        answer["results"][0]["readTime"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(time(&second) > time(&first), "{second}");
    server.call("ListReleases", list).await;
    assert_eq!(site.requests().len(), asked * 2);
    let unknown = json!({"path": "indexers/nothing"});
    let failure = server.call_err("RefreshIndexer", unknown).await;
    assert_eq!(failure.reason, "NOT_FOUND", "{failure}");
}

#[tokio::test]
async fn discovery_ac10_a_site_that_is_down_gives_its_old_answer() {
    let (site, mode) = site_that_stops().await;
    let server = server_for(&site).await;
    let list = json!({"parent": INDEXER});
    let before = server.call("ListReleases", list.clone()).await;
    assert!(before.get("unreachable").is_none(), "{before}");
    let asked = site.requests().len();
    mode.store(1, Ordering::Relaxed);
    server
        .call("RefreshIndexer", json!({"path": INDEXER}))
        .await;
    // The second time, the site must not be asked.
    for _ in 0..2 {
        let after = server.call("ListReleases", list.clone()).await;
        assert_eq!(after["unreachable"], json!([INDEXER]), "{after}");
        assert_eq!(after["results"], before["results"]);
        assert!(after["results"][0]["readTime"].is_string(), "{after}");
    }
    assert_eq!(site.requests().len(), asked + 1);
    let release = server.call("GetRelease", json!({"path": RELEASE})).await;
    assert!(results(&before).contains(&release), "{release}");
    let search = json!({"parent": INDEXER, "filter": "search(\"new words\")"});
    let nothing = server.call("ListReleases", search).await;
    assert_eq!(results(&nothing).len(), 0);
    assert_eq!(nothing["unreachable"], json!([INDEXER]));
}

#[tokio::test]
async fn a_release_that_the_site_has_no_more_is_not_found() {
    let (site, mode) = site_that_stops().await;
    let server = server_for(&site).await;
    let get = json!({"path": RELEASE});
    server.call("GetRelease", get.clone()).await;
    mode.store(2, Ordering::Relaxed);
    server
        .call("RefreshIndexer", json!({"path": INDEXER}))
        .await;
    let failure = server.call_err("GetRelease", get).await;
    assert_eq!(failure.reason, "NOT_FOUND", "{failure}");
}

#[tokio::test]
async fn a_saved_answer_that_cannot_be_read_is_not_there() {
    let site = FakeSite::start(handler(SiteData::default())).await;
    let server = server_for(&site).await;
    let list = json!({"parent": INDEXER});
    let before = server.call("ListReleases", list.clone()).await;
    let asked = site.requests().len();
    let url = site.url.clone();
    let database = server.folder().join("config/grooverr.db");
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites = [("stepmania-online", url)].into();
            let conn = rusqlite::Connection::open(database).unwrap();
            let sql = "UPDATE site_answer SET answer = '[{\"type\": {}}]'";
            assert_eq!(conn.execute(sql, []).unwrap(), 1);
        })
        .await;
    let after = server.call("ListReleases", list).await;
    assert_eq!(paths(&after), paths(&before));
    assert_eq!(site.requests().len(), asked * 2);
}

#[tokio::test]
async fn two_calls_at_once_ask_a_site_once() {
    let works = handler(SiteData::default());
    let slow = move |path: &str| works(path).slow(4, Duration::from_millis(20));
    let site = FakeSite::start(slow).await;
    let server = server_for(&site).await;
    let list = json!({"parent": INDEXER});
    let (first, second) = tokio::join!(
        server.call("ListReleases", list.clone()),
        server.call("ListReleases", list.clone()),
    );
    assert_eq!(first, second);
    let mut asked = site.paths();
    asked.sort();
    let all = asked.len();
    asked.dedup();
    assert_eq!(asked.len(), all, "{asked:?}");
}

#[tokio::test]
async fn new_packs_of_zenius_are_those_that_changed_last() {
    let site = FakeSite::start_asked(zenius_handler(ZeniusData::new())).await;
    let server = zenius_server(&site).await;
    let request = json!({
        "parent": ZENIUS,
        "filter": "type == \"PACK\" && pack == null",
        "order_by": "-publish_time",
    });
    let answer = server.call("ListReleases", request).await;
    let second = "indexers/zenius-i-vanisher/releases/pack-20";
    assert_eq!(paths(&answer), [ZENIUS_PACK, second], "{answer}");
    assert_eq!(answer["results"][0]["displayName"], "First Pack");
    assert_eq!(site.paths(), ["/simfiles.php?category=latest-user"]);
}

#[tokio::test]
async fn itgdb_lists_newest_packs_with_dates_and_counts() {
    let newest = itgdb::pack_list(&[
        (2175, "Secret Stepfile Santa 2026", "Dec 25, 2026", 103),
        (935, "140BPM Stamina Files", "2010", 3),
    ]);
    let site = itgdb::itgdb_site(ItgdbData {
        newest,
        search: itgdb::pack_list(&[]),
        pages: Vec::new(),
    })
    .await;
    let server = itgdb_server(&site).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": ITGDB}))
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        [
            "indexers/itgdb/releases/pack-2175".to_owned(),
            "indexers/itgdb/releases/pack-935".to_owned(),
        ]
    );
    let first = &results(&answer)[0];
    assert_eq!(first["displayName"], "Secret Stepfile Santa 2026");
    assert_eq!(first["type"], "PACK");
    assert_eq!(first["songCount"], 103);
    assert_eq!(first["pageUrl"], format!("{}/packs/2175/", site.url));
    assert!(
        first["publishTime"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-25T00:00:00"),
        "{first}"
    );
    let second = &results(&answer)[1];
    assert_eq!(second["displayName"], "140BPM Stamina Files");
    assert_eq!(second["songCount"], 3);
    assert!(second.get("publishTime").is_none(), "{second}");
    assert_eq!(
        site.paths(),
        ["/pack_search/?q=&search_by=name&order_by=upload_date&order_dir=desc"]
    );
    let asked = site.requests().len();
    let again = server
        .member()
        .call("ListReleases", json!({"parent": ITGDB}))
        .await
        .unwrap();
    assert_eq!(again, answer);
    assert_eq!(site.requests().len(), asked);
}

#[tokio::test]
async fn itgdb_search_keeps_the_order_of_the_site() {
    let search = itgdb::pack_list(&[
        (2, "Beta Alpha", "2012", 4),
        (1, "Alpha Pack", "Dec 1, 2020", 2),
    ]);
    let site = itgdb::itgdb_site(ItgdbData {
        newest: itgdb::pack_list(&[]),
        search,
        pages: Vec::new(),
    })
    .await;
    let server = itgdb_server(&site).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": ITGDB, "filter": "search(\"alpha pack\")"}),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        [
            "indexers/itgdb/releases/pack-2".to_owned(),
            "indexers/itgdb/releases/pack-1".to_owned(),
        ]
    );
    assert_eq!(
        site.paths(),
        ["/pack_search/?q=alpha%20pack&search_by=name"]
    );
}

fn itgdb_level_pack() -> String {
    itgdb::pack_page(
        "Alpha Pack",
        "Dec 25, 2026",
        &[("Download", "https://files.example.test/alpha.zip")],
        &[
            itgdb::song(101, "First Song", "(Remix)", "Artist One", "117.6", "150")
                .singles(&[(0, 2), (1, 4), (2, 5), (3, 7), (4, 9), (5, 11)])
                .doubles(&[(0, 3), (1, 5), (2, 8), (3, 10), (4, 12)]),
            itgdb::song(102, "Second Song", "", "Artist Two", "120.0", "131.5")
                .singles(&[])
                .doubles(&[]),
        ],
    )
}

#[tokio::test]
async fn itgdb_lists_songs_with_levels() {
    let site = itgdb::itgdb_site(ItgdbData {
        newest: itgdb::pack_list(&[(1, "Alpha Pack", "Dec 25, 2026", 2)]),
        search: itgdb::pack_list(&[]),
        pages: vec![("/packs/1/".to_owned(), itgdb_level_pack())],
    })
    .await;
    let server = itgdb_server(&site).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/itgdb/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        [
            "indexers/itgdb/releases/song-1-101".to_owned(),
            "indexers/itgdb/releases/song-1-102".to_owned(),
        ]
    );
    let first = &results(&answer)[0];
    assert_eq!(first["displayName"], "First Song");
    assert_eq!(first["artist"], "Artist One");
    assert_eq!(first["lengthSeconds"], 118);
    assert_eq!(first["minBpm"], json!(150.0));
    assert_eq!(first["maxBpm"], json!(150.0));
    assert_eq!(first["minLevel"], 2);
    assert_eq!(first["maxLevel"], 12);
    assert_eq!(first["hasPreview"], true);
    assert_eq!(first["packDisplayName"], "Alpha Pack");
    assert_eq!(first["packRelease"], "indexers/itgdb/releases/pack-1");
    assert_eq!(first["stepsTypes"], json!(["DANCE_SINGLE", "DANCE_DOUBLE"]));
    assert!(first["pageUrl"].as_str().unwrap().ends_with("/songs/101/"));
    let steps = first["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 11);
    assert_eq!(
        steps
            .iter()
            .map(|step| {
                (
                    step["stepsType"].as_str().unwrap(),
                    step["difficulty"].as_str().unwrap(),
                    step["level"].as_i64().unwrap(),
                )
            })
            .collect::<Vec<_>>(),
        [
            ("DANCE_SINGLE", "BEGINNER", 2),
            ("DANCE_SINGLE", "EASY", 4),
            ("DANCE_SINGLE", "MEDIUM", 5),
            ("DANCE_SINGLE", "HARD", 7),
            ("DANCE_SINGLE", "CHALLENGE", 9),
            ("DANCE_SINGLE", "EDIT", 11),
            ("DANCE_DOUBLE", "EASY", 3),
            ("DANCE_DOUBLE", "MEDIUM", 5),
            ("DANCE_DOUBLE", "HARD", 8),
            ("DANCE_DOUBLE", "CHALLENGE", 10),
            ("DANCE_DOUBLE", "EDIT", 12),
        ]
    );
    let second = &results(&answer)[1];
    assert_eq!(second["displayName"], "Second Song");
    assert_eq!(second["artist"], "Artist Two");
    assert_eq!(second["lengthSeconds"], 120);
    assert_eq!(second["minBpm"], json!(131.5));
    assert_eq!(second["maxBpm"], json!(131.5));
    assert!(second.get("steps").is_none(), "{second}");
    assert!(second.get("stepsTypes").is_none(), "{second}");
    assert!(second.get("minLevel").is_none(), "{second}");
    assert_eq!(site.paths(), ["/packs/1/"]);
}

#[tokio::test]
async fn itgdb_get_pack_song_and_missing() {
    let pack = itgdb::pack_page(
        "Alpha Pack",
        "Dec 25, 2026",
        &[("Download", "https://files.example.test/alpha.zip")],
        &[
            itgdb::song(101, "First Song", "", "Artist One", "117", "150")
                .singles(&[(1, 4)])
                .doubles(&[]),
        ],
    );
    let site = itgdb::itgdb_site(ItgdbData {
        newest: itgdb::pack_list(&[]),
        search: itgdb::pack_list(&[]),
        pages: vec![("/packs/1/".to_owned(), pack)],
    })
    .await;
    let server = itgdb_server(&site).await;
    let got = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/itgdb/releases/pack-1"}),
        )
        .await
        .unwrap();
    assert_eq!(got["displayName"], "Alpha Pack");
    assert_eq!(got["type"], "PACK");
    assert_eq!(got["songCount"], 1);
    assert_eq!(got["pageUrl"], format!("{}/packs/1/", site.url));
    assert!(
        got["publishTime"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-25T00:00:00")
    );
    let song = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/itgdb/releases/song-1-101"}),
        )
        .await
        .unwrap();
    assert_eq!(song["displayName"], "First Song");
    assert_eq!(song["minLevel"], 4);
    assert_eq!(song["maxLevel"], 4);
    let missing_pack = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/itgdb/releases/pack-99"}),
        )
        .await
        .unwrap_err();
    assert_eq!(missing_pack.reason, "NOT_FOUND", "{missing_pack}");
    let missing_song = server
        .member()
        .call(
            "GetRelease",
            json!({"path": "indexers/itgdb/releases/song-1-999"}),
        )
        .await
        .unwrap_err();
    assert_eq!(missing_song.reason, "NOT_FOUND", "{missing_song}");
}

#[tokio::test]
async fn itgdb_pack_without_a_usable_link_has_no_preview() {
    let mega = itgdb::pack_page(
        "Mega Pack",
        "2012",
        &[("Download", "https://mega.nz/file/abc")],
        &[
            itgdb::song(101, "First Song", "", "Artist One", "117", "150")
                .singles(&[])
                .doubles(&[]),
        ],
    );
    let bare = itgdb::pack_page(
        "Bare Pack",
        "2012",
        &[],
        &[
            itgdb::song(201, "Second Song", "", "Artist Two", "117", "150")
                .singles(&[])
                .doubles(&[]),
        ],
    );
    let site = itgdb::itgdb_site(ItgdbData {
        newest: itgdb::pack_list(&[]),
        search: itgdb::pack_list(&[]),
        pages: vec![
            ("/packs/1/".to_owned(), mega),
            ("/packs/2/".to_owned(), bare),
        ],
    })
    .await;
    let server = itgdb_server(&site).await;
    let songs = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/itgdb/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
    assert_eq!(results(&songs)[0]["hasPreview"], false, "{songs}");
    let made = create_release(&server, "indexers/itgdb/releases/pack-1").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "LINK_UNSUPPORTED",
        "{failed}"
    );
    let message = failed["problems"][0]["message"].as_str().unwrap();
    assert!(message.contains("https://mega.nz/file/abc"), "{message}");
    assert!(message.contains("upload"), "{message}");
    let made = create_release(&server, "indexers/itgdb/releases/pack-2").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "LINK_UNSUPPORTED",
        "{failed}"
    );
    let message = failed["problems"][0]["message"].as_str().unwrap();
    assert!(message.contains("no download link"), "{message}");
    assert!(message.contains("upload"), "{message}");
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ITGDB}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
    assert!(indexer.get("problems").is_none(), "{indexer}");
}

#[tokio::test]
async fn itgdb_two_links_take_the_first_supported_one() {
    let archive = song_zip("Direct Pack", &["One"]);
    let archive_for = archive.clone();
    let files = FakeSite::start(move |_| Reply::ok(archive_for.clone())).await;
    let direct = format!("{}/pack.zip", files.url);
    let mediafire = "https://www.mediafire.com/file/x/Pack.zip/file";
    let pack = itgdb::pack_page(
        "Direct Pack",
        "Dec 25, 2026",
        &[("Download", mediafire), ("Mirror", &direct)],
        &[itgdb::song(101, "One", "", "Artist One", "117", "150")
            .singles(&[])
            .doubles(&[])],
    );
    let drive = "https://drive.google.com/file/d/abc/view?usp=sharing";
    let other = itgdb::pack_page(
        "Drive Pack",
        "Dec 25, 2026",
        &[("Download", mediafire), ("Mirror", drive)],
        &[itgdb::song(201, "Two", "", "Artist Two", "117", "150")
            .singles(&[])
            .doubles(&[])],
    );
    let site = itgdb::itgdb_site(ItgdbData {
        newest: itgdb::pack_list(&[]),
        search: itgdb::pack_list(&[]),
        pages: vec![
            ("/packs/1/".to_owned(), pack),
            ("/packs/2/".to_owned(), other),
        ],
    })
    .await;
    let server = itgdb_server(&site).await;
    let done = download_release(&server, "indexers/itgdb/releases/pack-1").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert!(server.packs().join("Direct Pack/One/song.sm").is_file());
    assert!(
        files.paths().iter().any(|path| path == "/pack.zip"),
        "{:?}",
        files.paths()
    );
    let drive_pack = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/itgdb/releases/pack-2\"",
            }),
        )
        .await
        .unwrap();
    assert_eq!(results(&drive_pack)[0]["hasPreview"], true);
}

#[tokio::test]
async fn itgdb_pack_from_a_fake_stepmaniaonline_downloads() {
    let smo = FakeSite::start(smo_pack_site("My Pack", 4518)).await;
    let pack = itgdb::pack_page(
        "My Pack",
        "Dec 25, 2026",
        &[("Download", "https://stepmaniaonline.net/pack/4518")],
        &[
            itgdb::song(101, "First Song", "", "Artist One", "117", "150")
                .singles(&[])
                .doubles(&[]),
        ],
    );
    let site = itgdb::itgdb_site(ItgdbData {
        newest: itgdb::pack_list(&[]),
        search: itgdb::pack_list(&[]),
        pages: vec![("/packs/1/".to_owned(), pack)],
    })
    .await;
    let smo_url = smo.url.clone();
    let server = itgdb_server_with(&site, |config| {
        config.indexer_sites.insert("stepmania-online", smo_url);
    })
    .await;
    let done = download_release(&server, "indexers/itgdb/releases/pack-1").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert!(server.packs().join("My Pack/First Song/song.sm").is_file());
    assert!(
        smo.paths()
            .iter()
            .any(|path| path == "/download/pack/4518/"),
        "{:?}",
        smo.paths()
    );
}

#[tokio::test]
async fn itgdb_song_then_pack_are_the_same_files() {
    let archive = song_zip("Pack One", &["First Song", "Second Song"]);
    let archive_for = archive.clone();
    let files = FakeSite::start(move |_| Reply::ok(archive_for.clone())).await;
    let link = format!("{}/pack.zip", files.url);
    let page = || {
        itgdb::pack_page(
            "Pack One",
            "Dec 25, 2026",
            &[("Download Pack One (new sync)", &link)],
            &[
                itgdb::song(
                    101,
                    "First Song",
                    "(Winter Mix)",
                    "Artist One",
                    "117",
                    "150",
                )
                .singles(&[])
                .doubles(&[]),
                itgdb::song(102, "Second Song", "", "Artist Two", "120", "150")
                    .singles(&[])
                    .doubles(&[]),
            ],
        )
    };
    let data = || ItgdbData {
        newest: itgdb::pack_list(&[]),
        search: itgdb::pack_list(&[]),
        pages: vec![("/packs/1/".to_owned(), page())],
    };

    let site = itgdb::itgdb_site(data()).await;
    let song_then_pack = itgdb_server(&site).await;
    let done = download_release(&song_then_pack, "indexers/itgdb/releases/song-1-101").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    let done = download_release(&song_then_pack, "indexers/itgdb/releases/pack-1").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    let after_song = files_under(&song_then_pack.packs());

    let site = itgdb::itgdb_site(data()).await;
    let at_once = itgdb_server(&site).await;
    let done = download_release(&at_once, "indexers/itgdb/releases/pack-1").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert_eq!(files_under(&at_once.packs()), after_song);
}

#[tokio::test]
async fn itgdb_changed_page_is_indexer_changed() {
    let site = itgdb::itgdb_site(ItgdbData {
        newest: "<html><body>changed page</body></html>".to_owned(),
        search: itgdb::pack_list(&[]),
        pages: vec![(
            "/packs/1/".to_owned(),
            "<html><body>changed pack</body></html>".to_owned(),
        )],
    })
    .await;
    let server = itgdb_server(&site).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": ITGDB}))
        .await
        .unwrap();
    assert!(results(&answer).is_empty(), "{answer}");
    assert_eq!(answer["unreachable"], json!([ITGDB]), "{answer}");
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ITGDB}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "FAILED", "{indexer}");
    assert_eq!(
        indexer["problems"][0]["reason"], "INDEXER_CHANGED",
        "{indexer}"
    );

    let site = itgdb::itgdb_site(ItgdbData {
        newest: itgdb::pack_list(&[(1, "Alpha Pack", "Dec 25, 2026", 1)]),
        search: itgdb::pack_list(&[]),
        pages: vec![(
            "/packs/1/".to_owned(),
            "<html><body>changed pack</body></html>".to_owned(),
        )],
    })
    .await;
    let server = itgdb_server(&site).await;
    let songs = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": "pack_release == \"indexers/itgdb/releases/pack-1\"",
            }),
        )
        .await
        .unwrap();
    assert!(results(&songs).is_empty(), "{songs}");
    assert_eq!(songs["unreachable"], json!([ITGDB]), "{songs}");
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ITGDB}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "FAILED", "{indexer}");
    assert_eq!(
        indexer["problems"][0]["reason"], "INDEXER_CHANGED",
        "{indexer}"
    );
}

#[tokio::test]
async fn itgdb_file_host_down_leaves_itgdb_active() {
    let down = FakeSite::start(|_| Reply::status(503).header("Retry-After", "60")).await;
    let link = format!("{}/pack.zip", down.url);
    let pack = itgdb::pack_page(
        "Down Pack",
        "Dec 25, 2026",
        &[("Download", &link)],
        &[
            itgdb::song(101, "First Song", "", "Artist One", "117", "150")
                .singles(&[])
                .doubles(&[]),
        ],
    );
    let site = itgdb::itgdb_site(ItgdbData {
        newest: itgdb::pack_list(&[]),
        search: itgdb::pack_list(&[]),
        pages: vec![("/packs/1/".to_owned(), pack)],
    })
    .await;
    let server = itgdb_server(&site).await;
    let made = create_release(&server, "indexers/itgdb/releases/pack-1").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(failed["problems"][0]["reason"], "SITE_DOWN", "{failed}");
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ITGDB}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
    assert!(indexer.get("problems").is_none(), "{indexer}");
}

fn reenigne_path(name: &str) -> String {
    format!("indexers/reenigne/releases/pack-{}", id::from_name(name))
}

#[tokio::test]
async fn reenigne_lists_newest_packs_with_dates_sizes_and_names() {
    let page = folder::page(&[
        folder::Row {
            href: "%231%20Extra-Terrestrial%20Secret%20Training%20Box.zip",
            text: "#1 Extra-Terrestrial Secret Training Box.zip",
            date: "12-Jun-2025 03:52",
            size: "194849003",
        },
        folder::Row {
            href: "%23774%20CONVERT%20PRIVATE%20PACK.zip",
            text: "#774 CONVERT PRIVATE PACK.zip",
            date: "13-Sep-2025 16:11",
            size: "9004379606",
        },
        folder::Row {
            href: "Old%20Pack.zip",
            text: "Old Pack.zip",
            date: "07-Nov-2016 04:41",
            size: "123",
        },
        folder::Row {
            href: "readme.txt",
            text: "readme.txt",
            date: "01-Jan-2020 00:00",
            size: "5",
        },
    ]);
    let site = folder::site(page).await;
    let server = reenigne_server(&site).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": REENIGNE}))
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        [
            reenigne_path("#774 CONVERT PRIVATE PACK"),
            reenigne_path("#1 Extra-Terrestrial Secret Training Box"),
            reenigne_path("Old Pack"),
        ]
    );
    let first = &results(&answer)[0];
    assert_eq!(first["displayName"], "#774 CONVERT PRIVATE PACK");
    assert_eq!(first["type"], "PACK");
    assert_eq!(first["sizeBytes"], "9004379606");
    assert!(first.get("songCount").is_none(), "{first}");
    assert!(
        first["publishTime"]
            .as_str()
            .unwrap()
            .starts_with("2025-09-13T16:11:00"),
        "{first}"
    );
    assert_eq!(
        first["pageUrl"],
        format!(
            "{}/simfiles/%23774%20CONVERT%20PRIVATE%20PACK.zip",
            site.url
        )
    );
    assert_eq!(site.paths(), ["/simfiles/"]);
    let asked = site.requests().len();
    let again = server
        .member()
        .call("ListReleases", json!({"parent": REENIGNE}))
        .await
        .unwrap();
    assert_eq!(again, answer);
    assert_eq!(site.requests().len(), asked);
}

#[tokio::test]
async fn reenigne_newest_takes_only_two_hundred() {
    let lines = (1..=205)
        .map(|index| {
            let date = format!("01-Jan-2024 {:02}:{:02}", index / 60, index % 60);
            (format!("Pack%20{index:03}.zip"), date)
        })
        .collect::<Vec<_>>();
    let rows = lines
        .iter()
        .map(|(href, date)| folder::Row {
            href,
            text: href,
            date,
            size: "10",
        })
        .collect::<Vec<_>>();
    let page = folder::page(&rows);
    let site = folder::site(page).await;
    let server = reenigne_server(&site).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": REENIGNE, "max_page_size": 1000}),
        )
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 200);
    assert_eq!(answer["totalSize"], 200);
    assert_eq!(results(&answer)[0]["displayName"], "Pack 205");
    assert_eq!(results(&answer)[199]["displayName"], "Pack 006");
}

#[tokio::test]
async fn reenigne_search_matches_each_word_in_our_code() {
    let page = folder::page(&[
        folder::Row {
            href: "Alpha%20Pack.zip",
            text: "Alpha Pack.zip",
            date: "01-Jan-2024 00:00",
            size: "10",
        },
        folder::Row {
            href: "Alpha%20Beta.zip",
            text: "Alpha Beta.zip",
            date: "02-Jan-2024 00:00",
            size: "10",
        },
        folder::Row {
            href: "Beta%20Pack.zip",
            text: "Beta Pack.zip",
            date: "03-Jan-2024 00:00",
            size: "10",
        },
    ]);
    let site = folder::site(page).await;
    let server = reenigne_server(&site).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": REENIGNE, "filter": "search(\"alpha pack\")"}),
        )
        .await
        .unwrap();
    assert_eq!(paths(&answer), [reenigne_path("Alpha Pack")]);
    assert_eq!(site.paths(), ["/simfiles/"]);
    let asked = site.requests().len();
    let again = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": REENIGNE, "filter": "search(\"alpha pack\")"}),
        )
        .await
        .unwrap();
    assert_eq!(again, answer);
    assert_eq!(site.requests().len(), asked);
}

#[tokio::test]
async fn reenigne_names_come_from_href_with_hash_percent_and_full_length() {
    let long = "A Very Long Pack Name That Goes On And On";
    let href = format!(
        "{}%20And%20On.zip",
        "A%20Very%20Long%20Pack%20Name%20That%20Goes%20On"
    );
    let page = folder::page(&[
        folder::Row {
            href: "%23Hash%20%25Percent.zip",
            text: "#Hash %Percent.zip",
            date: "01-Jan-2024 00:00",
            size: "10",
        },
        folder::Row {
            href: &href,
            text: "A Very Long Pack Name That Goes On ..&gt;",
            date: "02-Jan-2024 00:00",
            size: "20",
        },
    ]);
    let site = folder::site(page).await;
    let server = reenigne_server(&site).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": REENIGNE}))
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        [reenigne_path(long), reenigne_path("#Hash %Percent")]
    );
    assert_eq!(results(&answer)[0]["displayName"], long);
    assert_eq!(results(&answer)[1]["displayName"], "#Hash %Percent");
}

#[tokio::test]
async fn reenigne_downloads_a_pack() {
    let archive = song_zip("Alpha Pack", &["First Song"]);
    let page = folder::page(&[folder::Row {
        href: "Alpha%20Pack.zip",
        text: "Alpha Pack.zip",
        date: "01-Jan-2024 00:00",
        size: "10",
    }]);
    let archive_for = archive.clone();
    let site = FakeSite::start(move |path| {
        if path == "/simfiles/" {
            Reply::ok(page.clone())
        } else if path == "/simfiles/Alpha%20Pack.zip" {
            Reply::ok(archive_for.clone()).header("Content-Type", "application/zip")
        } else {
            Reply::status(404)
        }
    })
    .await;
    let server = reenigne_server(&site).await;
    let listed = server
        .member()
        .call("ListReleases", json!({"parent": REENIGNE}))
        .await
        .unwrap();
    let pack = &results(&listed)[0];
    let path = pack["path"].as_str().unwrap();
    let done = download_release(&server, path).await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert!(
        server
            .packs()
            .join("Alpha Pack/First Song/song.sm")
            .is_file()
    );
    // The list has the address of the file, so its page is not read again.
    assert_eq!(site.paths(), ["/simfiles/", "/simfiles/Alpha%20Pack.zip"]);
}

#[tokio::test]
async fn reenigne_pack_has_no_songs_and_get_finds_it() {
    let page = folder::page(&[folder::Row {
        href: "Alpha%20Pack.zip",
        text: "Alpha Pack.zip",
        date: "01-Jan-2024 00:00",
        size: "10",
    }]);
    let site = folder::site(page).await;
    let server = reenigne_server(&site).await;
    let path = reenigne_path("Alpha Pack");
    let songs = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": format!("pack_release == \"{path}\""),
            }),
        )
        .await
        .unwrap();
    assert!(results(&songs).is_empty(), "{songs}");
    assert!(songs.get("unreachable").is_none(), "{songs}");
    assert!(site.requests().is_empty(), "{:?}", site.paths());
    let got = server
        .member()
        .call("GetRelease", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(got["displayName"], "Alpha Pack");
    assert_eq!(got["sizeBytes"], "10");
}

#[tokio::test]
async fn reenigne_changed_page_is_indexer_changed() {
    for body in [
        "<html><body>other page</body></html>",
        "<html><body><pre><a href=\"../\">../</a></pre></body></html>",
    ] {
        let body = body.to_owned();
        let site = folder::site(body).await;
        let server = reenigne_server(&site).await;
        let answer = server
            .member()
            .call("ListReleases", json!({"parent": REENIGNE}))
            .await
            .unwrap();
        assert!(results(&answer).is_empty(), "{answer}");
        assert_eq!(answer["unreachable"], json!([REENIGNE]), "{answer}");
        let indexer = server
            .member()
            .call("GetIndexer", json!({"path": REENIGNE}))
            .await
            .unwrap();
        assert_eq!(indexer["state"], "FAILED", "{indexer}");
        assert_eq!(
            indexer["problems"][0]["reason"], "INDEXER_CHANGED",
            "{indexer}"
        );
    }
}

fn simfile_archive_path(id: &str) -> String {
    format!("indexers/simfile-archive/releases/pack-{id}")
}

fn archive_pack<'a>(
    id: &'a str,
    name: &'a str,
    songs: i32,
    file: &'a str,
    bytes: i64,
) -> ArchivePack<'a> {
    ArchivePack {
        id,
        name,
        songs,
        file,
        bytes,
    }
}

#[tokio::test]
async fn simfile_archive_lists_offered_packs_without_rar() {
    let body = simfile_archive::catalog(&[
        archive_pack(
            "club-fantastic",
            "Club Fantastic — Season 1 & Season 2",
            32,
            "files/club-fantastic-season-1-2.zip",
            310_406_325,
        ),
        archive_pack(
            "stepmix-1",
            "StepMix 1.0",
            98,
            "files/stepmix-1.0.smzip",
            268_129_068,
        ),
        archive_pack(
            "stepmix-2",
            "StepMix 2",
            73,
            "files/stepmix-2.rar",
            182_945_382,
        ),
    ]);
    let body_for = body.clone();
    let site = FakeSite::start(move |path| {
        if path == "/catalog.json" {
            Reply::ok(body_for.clone())
        } else {
            Reply::status(404)
        }
    })
    .await;
    let server = simfile_archive_server(&site).await;
    let answer = server
        .member()
        .call("ListReleases", json!({"parent": SIMFILE_ARCHIVE}))
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        [
            simfile_archive_path("club-fantastic"),
            simfile_archive_path("stepmix-1"),
        ]
    );
    let first = &results(&answer)[0];
    assert_eq!(first["displayName"], "Club Fantastic — Season 1 & Season 2");
    assert_eq!(first["type"], "PACK");
    assert_eq!(first["songCount"], 32);
    assert_eq!(first["sizeBytes"], "310406325");
    assert!(first.get("publishTime").is_none(), "{first}");
    assert_eq!(
        first["pageUrl"],
        format!("{}/files/club-fantastic-season-1-2.zip", site.url)
    );
    let second = &results(&answer)[1];
    assert_eq!(second["displayName"], "StepMix 1.0");
    assert_eq!(second["songCount"], 98);
    assert_eq!(second["sizeBytes"], "268129068");
    assert_eq!(
        second["pageUrl"],
        format!("{}/files/stepmix-1.0.smzip", site.url)
    );
    assert_eq!(site.paths(), ["/catalog.json"]);
    let asked = site.requests().len();
    let again = server
        .member()
        .call("ListReleases", json!({"parent": SIMFILE_ARCHIVE}))
        .await
        .unwrap();
    assert_eq!(again, answer);
    assert_eq!(site.requests().len(), asked);
}

#[tokio::test]
async fn simfile_archive_search_filters_names_in_our_code() {
    let body = simfile_archive::catalog(&[
        archive_pack(
            "club-fantastic",
            "Club Fantastic — Season 1 & Season 2",
            32,
            "files/club-fantastic.zip",
            10,
        ),
        archive_pack(
            "stepmania-5",
            "StepMania 5 — default songs",
            3,
            "files/stepmania-5.zip",
            10,
        ),
        archive_pack(
            "stepmix-1",
            "StepMix 1.0",
            98,
            "files/stepmix-1.0.smzip",
            10,
        ),
        archive_pack("stepmix-2", "StepMix 2", 73, "files/stepmix-2.rar", 10),
    ]);
    let site = FakeSite::start(move |path| {
        if path == "/catalog.json" {
            Reply::ok(body.clone())
        } else {
            Reply::status(404)
        }
    })
    .await;
    let server = simfile_archive_server(&site).await;
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": SIMFILE_ARCHIVE, "filter": "search(\"stepmix\")"}),
        )
        .await
        .unwrap();
    assert_eq!(paths(&answer), [simfile_archive_path("stepmix-1")]);
    let answer = server
        .member()
        .call(
            "ListReleases",
            json!({"parent": SIMFILE_ARCHIVE, "filter": "search(\"FANTASTIC season\")"}),
        )
        .await
        .unwrap();
    assert_eq!(paths(&answer), [simfile_archive_path("club-fantastic")]);
}

#[tokio::test]
async fn simfile_archive_downloads_an_smzip() {
    let body = simfile_archive::catalog(&[archive_pack(
        "stepmix-1",
        "StepMix 1.0",
        1,
        "files/stepmix-1.0.smzip",
        10,
    )]);
    let archive = song_zip("StepMix 1.0", &["First Song"]);
    let archive_for = archive.clone();
    let site = FakeSite::start(move |path| {
        if path == "/catalog.json" {
            Reply::ok(body.clone())
        } else if path == "/files/stepmix-1.0.smzip" {
            Reply::ok(archive_for.clone()).header("Content-Type", "application/zip")
        } else {
            Reply::status(404)
        }
    })
    .await;
    let server = simfile_archive_server(&site).await;
    let listed = server
        .member()
        .call("ListReleases", json!({"parent": SIMFILE_ARCHIVE}))
        .await
        .unwrap();
    let path = results(&listed)[0]["path"].as_str().unwrap().to_owned();
    let done = download_release(&server, &path).await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert!(
        server
            .packs()
            .join("StepMix 1.0/First Song/song.sm")
            .is_file()
    );
    assert!(
        site.paths()
            .iter()
            .any(|path| path == "/files/stepmix-1.0.smzip"),
        "{:?}",
        site.paths()
    );
}

#[tokio::test]
async fn simfile_archive_opening_a_pack_asks_no_site() {
    let body = simfile_archive::catalog(&[archive_pack(
        "stepmix-1",
        "StepMix 1.0",
        1,
        "files/stepmix-1.0.smzip",
        10,
    )]);
    let site = FakeSite::start(move |path| {
        if path == "/catalog.json" {
            Reply::ok(body.clone())
        } else {
            Reply::status(404)
        }
    })
    .await;
    let server = simfile_archive_server(&site).await;
    let path = simfile_archive_path("stepmix-1");
    let songs = server
        .member()
        .call(
            "ListReleases",
            json!({
                "parent": "indexers/-",
                "filter": format!("pack_release == \"{path}\""),
            }),
        )
        .await
        .unwrap();
    assert!(results(&songs).is_empty(), "{songs}");
    assert!(songs.get("unreachable").is_none(), "{songs}");
    assert!(site.requests().is_empty(), "{:?}", site.paths());
}

#[tokio::test]
async fn simfile_archive_changed_answer_is_indexer_changed() {
    for body in ["not json", r#"{"format":1}"#, r#"{"format":1,"packs":[]}"#] {
        let body = body.to_owned();
        let site = FakeSite::start(move |path| {
            if path == "/catalog.json" {
                Reply::ok(body.clone())
            } else {
                Reply::status(404)
            }
        })
        .await;
        let server = simfile_archive_server(&site).await;
        let answer = server
            .member()
            .call("ListReleases", json!({"parent": SIMFILE_ARCHIVE}))
            .await
            .unwrap();
        assert!(results(&answer).is_empty(), "{answer}");
        assert_eq!(answer["unreachable"], json!([SIMFILE_ARCHIVE]), "{answer}");
        let indexer = server
            .member()
            .call("GetIndexer", json!({"path": SIMFILE_ARCHIVE}))
            .await
            .unwrap();
        assert_eq!(indexer["state"], "FAILED", "{indexer}");
        assert_eq!(
            indexer["problems"][0]["reason"], "INDEXER_CHANGED",
            "{indexer}"
        );
    }
}
