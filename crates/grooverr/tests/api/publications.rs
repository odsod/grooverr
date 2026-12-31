//! The catalogue of packs, joined from the sites that are on (ADR-0037).

use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, config as test_config,
    simfile_archive::{self, ArchivePack},
    site::{FakeSite, Reply},
    smo::{self, SiteData},
    songs::TestSong,
};

const SMO: &str = "indexers/stepmania-online";

async fn smo_server(site: &FakeSite) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config
        .indexer_sites
        .insert("stepmania-online", site.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn arrowcloud_server(arrowcloud: &FakeSite, smo: &FakeSite) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config
        .indexer_sites
        .insert("arrowcloud", arrowcloud.url.clone());
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    TestServer::with(running, folder).await
}

fn result_names(answer: &Json) -> Vec<String> {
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

fn result_paths(answer: &Json) -> Vec<String> {
    answer["results"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|result| result["path"].as_str().unwrap_or_default().to_owned())
        .collect()
}

async fn wait_for_count(server: &TestServer, method: &str, request: Json, count: usize) {
    server
        .until(|| async {
            let results = server.list(method, request.clone()).await;
            results.len() == count
        })
        .await;
}

#[tokio::test]
async fn discovery_ac11_a_pack_on_two_sites_is_one_result_with_both_releases() {
    let folder = tempfile::tempdir().unwrap();
    let smo = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Shared Pack", 2, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Shared Pack", 2, 1000, 2026, 12, 1)]),
        ..SiteData::default()
    }))
    .await;
    let archive = FakeSite::start(|path| {
        if path == "/catalog.json" {
            Reply::ok(simfile_archive::catalog(&[ArchivePack {
                id: "a",
                name: "Shared Pack",
                songs: 2,
                file: "shared.zip",
                bytes: 1000,
            }]))
        } else {
            Reply::status(404)
        }
    })
    .await;
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    config
        .indexer_sites
        .insert("simfile-archive", archive.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    wait_for_count(&server, "ListPublications", json!({}), 1).await;
    let publications = server.list("ListPublications", json!({})).await;
    let publication = &publications[0];
    assert_eq!(publication["displayName"], "Shared Pack");
    let releases = publication["releases"].as_array().unwrap();
    assert_eq!(releases.len(), 2, "{publication}");
    assert_eq!(
        releases[0], "indexers/simfile-archive/releases/pack-a",
        "{publication}"
    );
    assert_eq!(
        releases[1], "indexers/stepmania-online/releases/pack-1",
        "{publication}"
    );

    server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": SMO, "indexer": {"priority": 1}, "update_mask": "priority"}),
        )
        .await
        .unwrap();
    server
        .until(|| async {
            let publications = server.list("ListPublications", json!({})).await;
            publications[0]["releases"][0].as_str()
                == Some("indexers/stepmania-online/releases/pack-1")
        })
        .await;
}

fn arrowcloud_reply(path: &str) -> Reply {
    if path.contains("page=1") {
        Reply::ok(
            json!({
                "data": [
                    {
                        "id": 401,
                        "name": "Beta Pack",
                        "simfileCount": 5,
                        "popularity": 50.0,
                        "popularityUpdatedAt": "2026-12-29T06:00:00.000Z",
                        "difficulty": null,
                    },
                    {
                        "id": 402,
                        "name": "Alpha Pack",
                        "simfileCount": 2,
                        "popularity": 100.0,
                        "popularityUpdatedAt": "2026-12-29T07:00:00.000Z",
                        "difficulty": {
                            "stepsType": "dance-single",
                            "totalCharts": 12,
                            "bars": [
                                {"label": "9", "meter": 9, "counts": {}, "total": 5},
                                {"label": "11", "meter": 11, "counts": {}, "total": 7},
                                {"label": "x", "total": 9},
                                {"label": "8", "meter": 8, "counts": {}, "total": 0}
                            ]
                        }
                    }
                ],
                "meta": {"page": 1, "limit": 100, "total": 2, "totalPages": 1, "hasNextPage": false}
            })
            .to_string(),
        )
    } else {
        Reply::status(404)
    }
}

async fn filter_server() -> (FakeSite, FakeSite, TestServer) {
    let smo = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[
            (1, "Alpha Pack", 2, 1000, "null"),
            (2, "Beta Pack", 5, 2000, "null"),
            (3, "Gamma Pack", 1, 500, "null"),
        ]),
        details: smo::details(&[
            smo::detail_row(1, "Alpha Pack", 2, 1000, 2026, 12, 1),
            smo::detail_row(2, "Beta Pack", 5, 2000, 2026, 12, 2),
            smo::detail_row(3, "Gamma Pack", 1, 500, 2026, 12, 3),
        ]),
        ..SiteData::default()
    }))
    .await;
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    wait_for_count(&server, "ListPublications", json!({}), 3).await;
    server
        .until(|| async {
            let answer = server
                .member()
                .call("ListPublications", json!({}))
                .await
                .unwrap();
            answer["results"].as_array().unwrap().iter().any(|result| {
                result["displayName"] == "Alpha Pack" && result.get("publishTime").is_some()
            })
        })
        .await;
    (arrowcloud, smo, server)
}

#[tokio::test]
async fn publications_filter_and_order_by_every_thing_in_the_comment() {
    let (_arrowcloud, _smo, server) = filter_server().await;
    let names = |answer: &Json| result_names(answer);
    for (filter, expected) in [
        (r#"search("alpha")"#, vec!["Alpha Pack"]),
        (
            r#"in_ranking("indexers/arrowcloud/rankings/popular-packs")"#,
            vec!["Beta Pack", "Alpha Pack"],
        ),
        (r"chart_count(9, 11) >= 10", vec!["Alpha Pack"]),
        (
            r#"chart_count("DANCE_SINGLE", 9, 11) == 12"#,
            vec!["Alpha Pack"],
        ),
        (r#"display_name == "Alpha Pack""#, vec!["Alpha Pack"]),
        (r#"display_name.startsWith("Beta")"#, vec!["Beta Pack"]),
        (r#"display_name.contains("amma")"#, vec!["Gamma Pack"]),
        (r"song_count >= 5", vec!["Beta Pack"]),
        (
            r#"publish_time >= timestamp("2026-12-02T00:00:00Z")"#,
            vec!["Gamma Pack", "Beta Pack"],
        ),
        (
            r#""indexers/arrowcloud" in indexers && size(indexers) == 2"#,
            vec!["Beta Pack", "Alpha Pack"],
        ),
        (r#""DANCE_SINGLE" in steps_types"#, vec!["Alpha Pack"]),
        (r"size(steps_types) == 1", vec!["Alpha Pack"]),
    ] {
        let answer = server
            .member()
            .call("ListPublications", json!({"filter": filter}))
            .await
            .unwrap_or_else(|failure| panic!("{filter}: {failure}"));
        assert_eq!(names(&answer), expected, "{filter}");
    }
    for (order, expected) in [
        ("display_name", ["Alpha Pack", "Beta Pack", "Gamma Pack"]),
        ("-song_count", ["Beta Pack", "Alpha Pack", "Gamma Pack"]),
        ("publish_time", ["Alpha Pack", "Beta Pack", "Gamma Pack"]),
    ] {
        let answer = server
            .member()
            .call("ListPublications", json!({"order_by": order}))
            .await
            .unwrap();
        assert_eq!(names(&answer), expected, "{order}");
    }
    let newest = names(
        &server
            .member()
            .call("ListPublications", json!({}))
            .await
            .unwrap(),
    );
    assert_eq!(newest, ["Gamma Pack", "Beta Pack", "Alpha Pack"]);

    let missing = server
        .member()
        .call(
            "ListPublications",
            json!({"filter": r#"in_ranking("indexers/arrowcloud/rankings/nope")"#}),
        )
        .await
        .unwrap_err();
    assert_eq!(missing.reason, "NOT_FOUND", "{missing}");
}

#[tokio::test]
async fn a_publication_links_to_its_pack_after_an_import() {
    let (_arrowcloud, _smo, server) = filter_server().await;
    let names = |answer: &Json| result_names(answer);
    let alpha = result_paths(
        &server
            .member()
            .call(
                "ListPublications",
                json!({"filter": r#"display_name == "Alpha Pack""#}),
            )
            .await
            .unwrap(),
    )
    .remove(0);
    let got = server
        .member()
        .call("GetPublication", json!({"path": alpha}))
        .await
        .unwrap();
    assert!(got.get("pack").is_none(), "{got}");

    TestSong::new("One").write(&server.packs().join("Alpha Pack"));
    TestSong::new("Two").write(&server.packs().join("Alpha Pack"));
    server.refresh().await;
    let pack = server
        .list("ListPacks", json!({}))
        .await
        .into_iter()
        .find(|pack| pack["displayName"] == "Alpha Pack")
        .unwrap()["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let got = server
        .member()
        .call("GetPublication", json!({"path": alpha}))
        .await
        .unwrap();
    assert_eq!(got["pack"], pack);
    let entry = got["rankingEntries"].as_array().unwrap()[0].clone();
    assert_eq!(entry["pack"], pack);
    let without = names(
        &server
            .member()
            .call("ListPublications", json!({"filter": "pack == null"}))
            .await
            .unwrap(),
    );
    assert!(!without.contains(&"Alpha Pack".to_owned()), "{without:?}");
    let with = server
        .member()
        .call(
            "ListPublications",
            json!({"filter": format!(r#"pack == "{pack}""#)}),
        )
        .await
        .unwrap();
    assert_eq!(names(&with), ["Alpha Pack"]);
}

#[tokio::test]
async fn discovery_ac12_a_site_that_is_down_keeps_its_packs_and_is_named() {
    let smo = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Old Pack", 1, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Old Pack", 1, 1000, 2026, 12, 1)]),
        ..SiteData::default()
    }))
    .await;
    let server = smo_server(&smo).await;
    wait_for_count(&server, "ListPublications", json!({}), 1).await;
    let database = server.folder().join("config/grooverr.db");
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config
                .indexer_sites
                .insert("stepmania-online", "http://127.0.0.1:1".to_owned());
            let conn = rusqlite::Connection::open(&database).unwrap();
            conn.execute(
                "UPDATE site_answer SET read_time = '2000-01-01T00:00:00.000Z' WHERE query = 'all-packs'",
                [],
            )
            .unwrap();
        })
        .await;
    let answer = server
        .member()
        .call("ListPublications", json!({}))
        .await
        .unwrap();
    assert_eq!(result_names(&answer), ["Old Pack"]);
    let unreachable = answer["unreachable"].as_array().unwrap();
    assert!(unreachable.iter().any(|path| path == SMO), "{answer}");

    server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": SMO, "indexer": {"enabled": false}, "update_mask": "enabled"}),
        )
        .await
        .unwrap();
    wait_for_count(&server, "ListPublications", json!({}), 0).await;
}

#[tokio::test]
async fn discovery_ac13_after_the_first_reading_lists_ask_no_site_also_after_a_new_start() {
    let folder = tempfile::tempdir().unwrap();
    let smo = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Pack", 1, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Pack", 1, 1000, 2026, 12, 1)]),
        ..SiteData::default()
    }))
    .await;
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    let running = grooverr::server::start::start(config.clone())
        .await
        .unwrap();
    let server = TestServer::with(running, folder).await;
    wait_for_count(&server, "ListPublications", json!({}), 1).await;
    let asked = smo.requests().len();
    for filter in ["", r#"search("pack")"#, "pack == null"] {
        server
            .member()
            .call("ListPublications", json!({"filter": filter}))
            .await
            .unwrap();
    }
    assert_eq!(smo.requests().len(), asked);

    let server = server
        .started_again_with(|config| {
            config.catalogue = true;
            config
                .indexer_sites
                .insert("stepmania-online", smo.url.clone());
        })
        .await;
    let answer = server
        .member()
        .call("ListPublications", json!({}))
        .await
        .unwrap();
    assert_eq!(result_names(&answer), ["Pack"]);
    assert_eq!(smo.requests().len(), asked);
}

#[tokio::test]
async fn the_worker_reads_again_when_the_oldest_answer_gets_old() {
    let folder = tempfile::tempdir().unwrap();
    let smo = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Pack", 1, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Pack", 1, 1000, 2026, 12, 1)]),
        ..SiteData::default()
    }))
    .await;
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_cache = Duration::from_millis(100);
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    wait_for_count(&server, "ListPublications", json!({}), 1).await;
    let asked = smo.requests().len();
    server
        .until(|| async { smo.requests().len() > asked })
        .await;
}

#[tokio::test]
async fn a_site_that_waits_does_not_make_the_worker_loop() {
    let folder = tempfile::tempdir().unwrap();
    let smo = FakeSite::start(|_| Reply::status(503).header("Retry-After", "60")).await;
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_backoff = Duration::from_millis(1);
    config.indexer_retry_cap = Duration::from_millis(4);
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let asked = smo.requests().len();
    assert!(asked <= 2, "{asked}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(smo.requests().len(), asked);
    let answer = server
        .member()
        .call("ListPublications", json!({}))
        .await
        .unwrap();
    assert_eq!(result_names(&answer), Vec::<String>::new());
}

#[tokio::test]
async fn the_server_stops_while_the_worker_reads_a_site() {
    let site = FakeSite::start(|_| Reply::status(404)).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_delay = Duration::from_hours(1);
    config.indexer_sites = grooverr_indexers::sites()
        .keys()
        .map(|id| (*id, site.url.clone()))
        .collect();
    let server = TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await;
    // All sites have one address here, so the limit for one site makes them wait for an hour.
    tokio::time::timeout(Duration::from_secs(5), async {
        while site.paths().len() < 5 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the worker asks the sites");
    tokio::time::timeout(Duration::from_secs(5), server.stop())
        .await
        .expect("the server stops");
}
