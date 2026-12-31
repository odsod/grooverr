//! The chart hashes of `ArrowCloud`, and the packs of the catalogue that a song of the library is from (ADR-0037).

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, config as test_config,
    site::{FakeSite, Reply},
    smo::{self, SiteData},
    songs::TestSong,
};

const ARROWCLOUD: &str = "indexers/arrowcloud";
/// The hash of the chart of `TestSong::new("...")`.
const HASH: &str = "995f5aeb1187a4a4";

#[derive(Clone)]
struct CloudPack {
    id: u64,
    name: &'static str,
    updated_at: &'static str,
    hashes: Vec<String>,
}

struct Cloud {
    packs: Mutex<Vec<CloudPack>>,
    /// From this simfiles request on, answers are slow.
    slow_after: Mutex<Option<usize>>,
    /// The number of simfiles pages that each pack has.
    pages: Mutex<HashMap<u64, usize>>,
    /// The number of simfiles requests.
    simfiles_calls: AtomicUsize,
    /// The simfiles request that answers with a site error, once.
    fail_simfiles_at: Mutex<Option<usize>>,
}

impl Cloud {
    fn new(packs: Vec<CloudPack>) -> Arc<Self> {
        Arc::new(Self {
            packs: Mutex::new(packs),
            slow_after: Mutex::new(None),
            pages: Mutex::new(HashMap::new()),
            simfiles_calls: AtomicUsize::new(0),
            fail_simfiles_at: Mutex::new(None),
        })
    }

    fn set_pack(&self, index: usize, updated_at: &'static str, hashes: Vec<String>) {
        let mut packs = self.packs.lock().unwrap();
        packs[index].updated_at = updated_at;
        packs[index].hashes = hashes;
    }

    fn remove_pack(&self, index: usize) {
        self.packs.lock().unwrap().remove(index);
    }
}

fn cloud_site(cloud: Arc<Cloud>) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| {
        if path.starts_with("/packs?") {
            let packs = cloud.packs.lock().unwrap();
            let data = packs
                .iter()
                .map(|pack| {
                    json!({
                        "id": pack.id,
                        "name": pack.name,
                        "simfileCount": pack.hashes.len(),
                        "popularity": 100.0,
                        "popularityUpdatedAt": "2026-12-29T07:00:00.000Z",
                        "updatedAt": pack.updated_at,
                        "difficulty": null
                    })
                })
                .collect::<Vec<_>>();
            return Reply::ok(
                json!({
                    "data": data,
                    "meta": {"page": 1, "limit": 100, "total": data.len(), "totalPages": 1, "hasNextPage": false}
                })
                .to_string(),
            );
        }
        if let Some(query) = path.strip_prefix("/simfiles?") {
            let call = cloud.simfiles_calls.fetch_add(1, Ordering::SeqCst) + 1;
            let mut fail = cloud.fail_simfiles_at.lock().unwrap();
            if *fail == Some(call) {
                *fail = None;
                return Reply::status(503);
            }
            drop(fail);
            let slow = cloud
                .slow_after
                .lock()
                .unwrap()
                .is_some_and(|from| call >= from);
            let mut parts = query.split('&');
            let mut pack_id = None;
            let mut page = 1_usize;
            for part in &mut parts {
                if let Some(value) = part.strip_prefix("packId=") {
                    pack_id = value.parse::<u64>().ok();
                }
                if let Some(value) = part.strip_prefix("page=") {
                    page = value.parse().unwrap_or(1);
                }
            }
            let Some(pack_id) = pack_id else {
                return Reply::status(400);
            };
            let packs = cloud.packs.lock().unwrap();
            let Some(pack) = packs.iter().find(|pack| pack.id == pack_id) else {
                return Reply::status(404);
            };
            let wanted_pages = *cloud.pages.lock().unwrap().get(&pack_id).unwrap_or(&1);
            let per_page = pack.hashes.len().div_ceil(wanted_pages.max(1)).max(1);
            let start = (page - 1) * per_page;
            let end = (start + per_page).min(pack.hashes.len());
            let hashes = if start < pack.hashes.len() {
                &pack.hashes[start..end]
            } else {
                &[]
            };
            let data = hashes
                .iter()
                .map(|hash| {
                    json!({
                        "title": "Song",
                        "artist": "Artist",
                        "charts": [{
                            "hash": hash,
                            "stepsType": "dance-single",
                            "difficulty": "hard",
                            "meter": 9
                        }],
                        "pack": {"id": pack.id, "name": pack.name}
                    })
                })
                .collect::<Vec<_>>();
            let has_next = end < pack.hashes.len();
            let reply =
                Reply::ok(json!({"data": data, "meta": {"hasNextPage": has_next}}).to_string());
            if slow {
                return reply.slow(20, Duration::from_millis(100));
            }
            return reply;
        }
        Reply::status(404)
    }
}

fn hash_answers(server: &TestServer) -> HashMap<String, String> {
    let database = server.folder().join("config/grooverr.db");
    let conn = rusqlite::Connection::open(database).unwrap();
    let mut statement = conn
        .prepare("SELECT query, answer FROM site_answer WHERE source = ? AND query LIKE 'charts:%'")
        .unwrap();
    let rows = statement
        .query_map([ARROWCLOUD], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .unwrap();
    rows.collect::<Result<HashMap<_, _>, _>>().unwrap()
}

fn chart_publication_count(server: &TestServer) -> i64 {
    let database = server.folder().join("config/grooverr.db");
    let conn = rusqlite::Connection::open(database).unwrap();
    conn.query_row("SELECT count(*) FROM chart_publication", [], |row| {
        row.get(0)
    })
    .unwrap()
}

async fn wait_for_hashes(server: &TestServer, count: usize) -> HashMap<String, String> {
    server
        .until(|| async { hash_answers(server).len() == count })
        .await;
    hash_answers(server)
}

fn smo_site(packs: &[(&str, i32, i32, i32)]) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let pack_list = smo::pack_list(
        &packs
            .iter()
            .enumerate()
            .map(|(index, (name, count, _, _))| (index as u64 + 1, *name, *count, 1000, "null"))
            .collect::<Vec<_>>(),
    );
    let details = smo::details(
        &packs
            .iter()
            .enumerate()
            .map(|(index, (name, count, month, day))| {
                smo::detail_row(index as u64 + 1, name, *count, 1000, 2026, *month, *day)
            })
            .collect::<Vec<_>>(),
    );
    smo::handler(SiteData {
        pack_list,
        details,
        ..SiteData::default()
    })
}

async fn cloud_server(
    cloud: Arc<Cloud>,
    smo_packs: &[(&str, i32, i32, i32)],
    adjust: impl FnOnce(&mut grooverr::server::config::Config),
) -> (FakeSite, FakeSite, TestServer) {
    let cloud_site = FakeSite::start(cloud_site(cloud)).await;
    let smo_site = FakeSite::start(smo_site(smo_packs)).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_delay = Duration::from_millis(1);
    config
        .indexer_sites
        .insert("arrowcloud", cloud_site.url.clone());
    config
        .indexer_sites
        .insert("stepmania-online", smo_site.url.clone());
    adjust(&mut config);
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    (cloud_site, smo_site, server)
}

fn names(answer: &Json) -> Vec<String> {
    answer["results"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|result| {
            result["displayName"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of the chart answers")]
async fn hashes_follow_updated_at_and_go_with_the_pack() {
    let cloud = Cloud::new(vec![
        CloudPack {
            id: 401,
            name: "Alpha Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec!["1111111111111111".to_owned(), "2222222222222222".to_owned()],
        },
        CloudPack {
            id: 402,
            name: "Beta Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec!["3333333333333333".to_owned()],
        },
    ]);
    cloud.pages.lock().unwrap().insert(401, 2);
    let (site, smo, server) = cloud_server(
        Arc::clone(&cloud),
        &[("Alpha Pack", 2, 12, 1), ("Beta Pack", 1, 12, 2)],
        |_| {},
    )
    .await;
    wait_for_hashes(&server, 2).await;
    server
        .until(|| async { chart_publication_count(&server) > 0 })
        .await;
    let saved = hash_answers(&server);
    assert_eq!(
        serde_json::from_str::<Json>(&saved["charts:401"]).unwrap(),
        json!({
            "updatedAt": "2026-12-29T07:00:00.000Z",
            "songs": [
                {
                    "title": "Song",
                    "artist": "Artist",
                    "charts": [{
                        "hash": "1111111111111111",
                        "stepsType": "DANCE_SINGLE",
                        "difficulty": "HARD",
                        "level": 9
                    }]
                },
                {
                    "title": "Song",
                    "artist": "Artist",
                    "charts": [{
                        "hash": "2222222222222222",
                        "stepsType": "DANCE_SINGLE",
                        "difficulty": "HARD",
                        "level": 9
                    }]
                }
            ]
        })
    );
    let simfiles = |id: u64| {
        site.paths()
            .into_iter()
            .filter(|path| path.contains(&format!("packId={id}&")))
            .count()
    };
    assert_eq!(simfiles(401), 2, "{:?}", site.paths());
    assert_eq!(simfiles(402), 1, "{:?}", site.paths());

    // A new start with the same updatedAt asks nothing.
    let before = site.paths().len();
    let mut server = server
        .started_again_with(|config| {
            config.catalogue = true;
            config.indexer_sites.insert("arrowcloud", site.url.clone());
            config
                .indexer_sites
                .insert("stepmania-online", smo.url.clone());
        })
        .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(site.paths().len(), before, "{:?}", site.paths());

    // A newer updatedAt reads only that pack.
    cloud.set_pack(
        0,
        "2026-12-30T07:00:00.000Z",
        vec!["4444444444444444".to_owned()],
    );
    let database = server.folder().join("config/grooverr.db");
    let site_url = site.url.clone();
    let smo_url = smo.url.clone();
    server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.indexer_sites.insert("arrowcloud", site_url);
            config.indexer_sites.insert("stepmania-online", smo_url);
            let conn = rusqlite::Connection::open(&database).unwrap();
            conn.execute(
                "UPDATE site_answer SET read_time = '2000-01-01T00:00:00.000Z' WHERE source = ? AND query = 'all-packs'",
                [ARROWCLOUD],
            )
            .unwrap();
        })
        .await;
    server
        .until(|| async { hash_answers(&server)["charts:401"].contains("4444444444444444") })
        .await;
    assert_eq!(simfiles(401), 3, "{:?}", site.paths());
    assert_eq!(simfiles(402), 1, "{:?}", site.paths());

    // A pack that /packs no longer has loses its answer.
    cloud.remove_pack(1);
    let database = server.folder().join("config/grooverr.db");
    let site_url = site.url.clone();
    let smo_url = smo.url.clone();
    server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.indexer_sites.insert("arrowcloud", site_url);
            config.indexer_sites.insert("stepmania-online", smo_url);
            let conn = rusqlite::Connection::open(&database).unwrap();
            conn.execute(
                "UPDATE site_answer SET read_time = '2000-01-01T00:00:00.000Z' WHERE source = ? AND query = 'all-packs'",
                [ARROWCLOUD],
            )
            .unwrap();
        })
        .await;
    server
        .until(|| async {
            let saved = hash_answers(&server);
            saved.contains_key("charts:401") && !saved.contains_key("charts:402")
        })
        .await;
}

#[tokio::test]
async fn a_stopped_hash_reading_resumes_and_builds_the_table_at_the_end() {
    let cloud = Cloud::new(vec![
        CloudPack {
            id: 401,
            name: "Alpha Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec!["1111111111111111".to_owned()],
        },
        CloudPack {
            id: 402,
            name: "Beta Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec!["2222222222222222".to_owned()],
        },
    ]);
    *cloud.slow_after.lock().unwrap() = Some(2);
    let cloud_site = FakeSite::start(cloud_site(Arc::clone(&cloud))).await;
    let smo = FakeSite::start(smo_site(&[
        ("Alpha Pack", 1, 12, 1),
        ("Beta Pack", 1, 12, 2),
    ]))
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_delay = Duration::from_millis(1);
    config
        .indexer_sites
        .insert("arrowcloud", cloud_site.url.clone());
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server
        .until(|| async { cloud.simfiles_calls.load(Ordering::SeqCst) >= 2 })
        .await;
    let saved = hash_answers(&server);
    assert_eq!(saved.len(), 1, "{saved:?}");
    let first = if saved.contains_key("charts:401") {
        401
    } else {
        402
    };
    let partial = chart_publication_count(&server);
    assert!(partial <= 1, "the second pack was not read yet: {partial}");
    let first_requests = cloud_site
        .paths()
        .iter()
        .filter(|path| path.contains(&format!("packId={first}&")))
        .count();
    *cloud.slow_after.lock().unwrap() = None;
    let server = server
        .started_again_with(|config| {
            config.catalogue = true;
            config.indexer_delay = Duration::from_millis(1);
            config
                .indexer_sites
                .insert("arrowcloud", cloud_site.url.clone());
            config
                .indexer_sites
                .insert("stepmania-online", smo.url.clone());
        })
        .await;
    server
        .until(|| async {
            hash_answers(&server).len() == 2 && chart_publication_count(&server) > 0
        })
        .await;
    assert_eq!(
        cloud_site
            .paths()
            .iter()
            .filter(|path| path.contains(&format!("packId={first}&")))
            .count(),
        first_requests,
        "{:?}",
        cloud_site.paths()
    );
}

#[tokio::test]
async fn a_site_error_after_the_first_pack_shows_it_and_the_next_reading_goes_on() {
    let cloud = Cloud::new(vec![
        CloudPack {
            id: 401,
            name: "Alpha Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec![HASH.to_owned()],
        },
        CloudPack {
            id: 402,
            name: "Beta Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec![HASH.to_owned()],
        },
    ]);
    *cloud.fail_simfiles_at.lock().unwrap() = Some(2);
    let folder = tempfile::tempdir().unwrap();
    TestSong::new("Custom Song").write(&folder.path().join("packs/My Folder"));
    let cloud_site = FakeSite::start(cloud_site(Arc::clone(&cloud))).await;
    let smo = FakeSite::start(smo_site(&[
        ("Alpha Pack", 1, 12, 1),
        ("Beta Pack", 1, 12, 2),
    ]))
    .await;
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_delay = Duration::from_millis(1);
    // Long enough to see the first pack before the site is asked again.
    config.indexer_backoff = Duration::from_secs(2);
    config.indexer_retry_cap = Duration::from_secs(2);
    config
        .indexer_sites
        .insert("arrowcloud", cloud_site.url.clone());
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server.refresh().await;
    let song = library_song(&server, "Custom Song").await;
    server
        .until(|| async {
            hash_answers(&server).len() == 1
                && chart_publication_count(&server) == 1
                && names(&song_publications(&server, &song).await).len() == 1
        })
        .await;
    let saved = hash_answers(&server);
    let first = if saved.contains_key("charts:401") {
        401
    } else {
        402
    };
    let second = if first == 401 { 402 } else { 401 };
    let name_of = |id: u64| match id {
        401 => "Alpha Pack",
        _ => "Beta Pack",
    };
    let answer = song_publications(&server, &song).await;
    assert_eq!(names(&answer), [name_of(first)], "{answer}");
    let simfiles = |id: u64| {
        cloud_site
            .paths()
            .iter()
            .filter(|path| path.contains(&format!("packId={id}&")))
            .count()
    };
    assert_eq!(simfiles(first), 1);
    assert_eq!(simfiles(second), 1);
    let database = server.folder().join("config/grooverr.db");
    let cloud_url = cloud_site.url.clone();
    let smo_url = smo.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.indexer_delay = Duration::from_millis(1);
            config.indexer_backoff = Duration::from_millis(1);
            config.indexer_retry_cap = Duration::from_millis(2);
            config.indexer_sites.insert("arrowcloud", cloud_url);
            config.indexer_sites.insert("stepmania-online", smo_url);
            let conn = rusqlite::Connection::open(&database).unwrap();
            conn.execute(
                "UPDATE indexer SET state = 'ACTIVE', retry_time = NULL, problems = '[]' WHERE path = ?",
                [ARROWCLOUD],
            )
            .unwrap();
        })
        .await;
    server
        .until(|| async {
            hash_answers(&server).len() == 2
                && names(&song_publications(&server, &song).await).len() == 2
        })
        .await;
    assert_eq!(simfiles(first), 1, "{:?}", cloud_site.paths());
    assert_eq!(simfiles(second), 2, "{:?}", cloud_site.paths());
}

#[tokio::test]
async fn refresh_indexer_during_charts_gets_its_turn_after_the_present_request() {
    let cloud = Cloud::new(vec![
        CloudPack {
            id: 401,
            name: "Alpha Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec!["1111111111111111".to_owned(), "2222222222222222".to_owned()],
        },
        CloudPack {
            id: 402,
            name: "Beta Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec!["3333333333333333".to_owned()],
        },
    ]);
    *cloud.slow_after.lock().unwrap() = Some(1);
    let cloud_site = FakeSite::start(cloud_site(Arc::clone(&cloud))).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_delay = Duration::from_millis(1);
    config.join_pause = Duration::from_millis(100);
    config.indexer_sites = [("arrowcloud", cloud_site.url.clone())].into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server
        .until(|| async { cloud.simfiles_calls.load(Ordering::SeqCst) >= 1 })
        .await;
    let paths = cloud_site.paths();
    let first_chart = paths
        .iter()
        .position(|path| path.starts_with("/simfiles?"))
        .expect("a chart request");
    server
        .call("RefreshIndexer", json!({"path": ARROWCLOUD}))
        .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(
        cloud.simfiles_calls.load(Ordering::SeqCst),
        1,
        "no new request while the present one is in flight"
    );
    server
        .until(|| async { cloud_site.paths().len() > first_chart + 1 })
        .await;
    let paths = cloud_site.paths();
    assert!(
        paths[first_chart + 1].starts_with("/packs?"),
        "refresh gets its turn after the present request: {:?}",
        &paths[first_chart..]
    );
    let _ = server.stop().await;
}

async fn song_publications(server: &TestServer, song: &str) -> Json {
    server
        .member()
        .call(
            "ListPublications",
            json!({"filter": format!(r#"has_song("{song}")"#)}),
        )
        .await
        .unwrap()
}

async fn library_song(server: &TestServer, title: &str) -> String {
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    songs
        .into_iter()
        .find(|song| song["displayName"] == title)
        .unwrap_or_else(|| panic!("no song {title}"))["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one flow of the song and its packs")]
async fn discovery_ac18_a_song_names_the_packs_with_the_same_chart_and_unknown_says_nothing() {
    let cloud = Cloud::new(vec![
        CloudPack {
            id: 401,
            name: "Alpha Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec![HASH.to_owned(), "aaaaaaaaaaaaaaaa".to_owned()],
        },
        CloudPack {
            id: 402,
            name: "Beta Pack",
            updated_at: "2026-12-29T07:00:00.000Z",
            hashes: vec![HASH.to_owned(), "bbbbbbbbbbbbbbbb".to_owned()],
        },
    ]);
    let folder = tempfile::tempdir().unwrap();
    TestSong::new("Custom Song").write(&folder.path().join("packs/My Folder"));
    let other = vec![("dance-single", "Hard", 7, "0001\n0010\n0100\n1000")];
    TestSong::new("Unknown Song")
        .with_charts(other)
        .write(&folder.path().join("packs/Lonely Pack"));
    let cloud_site = FakeSite::start(cloud_site(cloud)).await;
    let smo = FakeSite::start(smo_site(&[
        ("Alpha Pack", 2, 12, 1),
        ("Beta Pack", 2, 12, 2),
    ]))
    .await;
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_delay = Duration::from_millis(1);
    config
        .indexer_sites
        .insert("arrowcloud", cloud_site.url.clone());
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server.refresh().await;
    wait_for_hashes(&server, 2).await;
    let custom = library_song(&server, "Custom Song").await;
    let unknown = library_song(&server, "Unknown Song").await;
    let found = |path: String| {
        let server = &server;
        async move {
            server
                .member()
                .call(
                    "ListPublications",
                    json!({"filter": format!(r#"has_song("{path}")"#)}),
                )
                .await
        }
    };
    server
        .until(|| async {
            found(custom.clone())
                .await
                .is_ok_and(|answer| names(&answer).len() == 2)
        })
        .await;
    let answer = found(custom.clone()).await.unwrap();
    // Oldest first: Alpha before Beta.
    assert_eq!(names(&answer), ["Alpha Pack", "Beta Pack"], "{answer}");
    let newest = server
        .member()
        .call(
            "ListPublications",
            json!({
                "filter": format!(r#"has_song("{custom}")"#),
                "order_by": "-publish_time"
            }),
        )
        .await
        .unwrap();
    assert_eq!(names(&newest), ["Beta Pack", "Alpha Pack"], "{newest}");
    let nothing = found(unknown).await.unwrap();
    assert!(names(&nothing).is_empty(), "{nothing}");
    let missing = server
        .member()
        .call(
            "ListPublications",
            json!({"filter": r#"has_song("packs/nope/songs/nope")"#}),
        )
        .await
        .unwrap_err();
    assert_eq!(missing.reason, "NOT_FOUND", "{missing}");

    let songs = server
        .list(
            "ListSongs",
            json!({
                "parent": "packs/-",
                "filter": r#"in_publication("publications/alpha-pack")"#
            }),
        )
        .await;
    let titles = songs
        .iter()
        .map(|song| song["displayName"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(titles, ["Custom Song"], "{songs:?}");
    let missing = server
        .member()
        .call(
            "ListSongs",
            json!({
                "parent": "packs/-",
                "filter": r#"in_publication("publications/nope")"#
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(missing.reason, "NOT_FOUND", "{missing}");
}
