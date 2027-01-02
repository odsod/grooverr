//! The catalogue of packs, joined from the sites that are on (ADR-0037).

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, config as test_config,
    files::{create_release, download_release, files_under, songs_in, wait_state},
    simfile_archive::{self, ArchivePack},
    site::{FakeSite, Reply},
    smo::{self, SiteData},
    songs::{TestSong, song_zip},
};

const SMO: &str = "sites/stepmania-online";

async fn smo_server(site: &FakeSite) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config
        .site_urls
        .insert("stepmania-online", site.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn arrowcloud_server(arrowcloud: &FakeSite, smo: &FakeSite) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config
        .site_urls
        .insert("arrowcloud", arrowcloud.url.clone());
    config.site_urls.insert("stepmania-online", smo.url.clone());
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
    config.site_urls.insert("stepmania-online", smo.url.clone());
    config
        .site_urls
        .insert("simfile-archive", archive.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    server
        .until_read(&["sites/simfile-archive", "sites/stepmania-online"])
        .await;
    wait_for_count(&server, "ListPublications", json!({}), 1).await;
    let publications = server.list("ListPublications", json!({})).await;
    let publication = &publications[0];
    assert_eq!(publication["displayName"], "Shared Pack");
    let releases = publication["releases"].as_array().unwrap();
    assert_eq!(releases.len(), 2, "{publication}");
    assert_eq!(
        releases[0], "sites/simfile-archive/releases/pack-a",
        "{publication}"
    );
    assert_eq!(
        releases[1], "sites/stepmania-online/releases/pack-1",
        "{publication}"
    );

    server
        .admin()
        .call(
            "UpdateSite",
            json!({"path": SMO, "site": {"priority": 1}, "update_mask": "priority"}),
        )
        .await
        .unwrap();
    server
        .until(|| async {
            let publications = server.list("ListPublications", json!({})).await;
            publications[0]["releases"][0].as_str()
                == Some("sites/stepmania-online/releases/pack-1")
        })
        .await;
}

/// A server whose catalogue has one pack with two songs, and a library that has some songs in a folder of the same name.
pub async fn shared_pack_server(folder_name: &str, own: &[&'static str]) -> TestServer {
    let archive = song_zip("In the archive", &["First Song", "Second Song"]);
    let catalog = simfile_archive::catalog(&[ArchivePack {
        id: "a",
        name: "Shared Pack",
        songs: 2,
        file: "shared.zip",
        bytes: 1000,
    }]);
    let site = FakeSite::start(move |path| match path {
        "/catalog.json" => Reply::ok(catalog.clone()),
        _ => Reply::ok(archive.clone()),
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls.insert("simfile-archive", site.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    for song in own {
        TestSong::new(song).write(&server.packs().join(folder_name));
    }
    server.refresh().await;
    let linked = json!({"filter": "pack != null"});
    wait_for_count(&server, "ListPublications", linked, 1).await;
    server
}

pub const SHARED: &str = "sites/simfile-archive/releases/pack-a";

async fn only_pack(server: &TestServer) -> Json {
    server.list("ListPacks", json!({})).await.remove(0)
}

#[tokio::test]
async fn library_ac20_a_pack_of_a_person_is_linked_and_then_completed() {
    let server = shared_pack_server("Shared-Pack!", &["First Song"]).await;
    let pack = only_pack(&server).await;
    let publication = async || server.list("ListPublications", json!({})).await.remove(0);
    let unlinked = json!({"filter": "pack != null && pack_release == null"});
    let unlinked = server.list("ListPublications", unlinked).await;
    assert_eq!(unlinked.len(), 1, "nobody guesses it");
    let before = files_under(&server.packs());
    let update = |release: &str| json!({"path": "publications/shared-pack", "release": release});

    let wrong = update("sites/simfile-archive/releases/pack-b");
    let failure = server.editor().call("LinkPublication", wrong).await;
    let failure = failure.unwrap_err();
    assert_eq!(failure.status, 400, "{}", failure.json);
    let refused = server.member().call("LinkPublication", update(SHARED));
    assert_eq!(refused.await.unwrap_err().status, 403);

    let set_state = |state: &str| {
        let conn = rusqlite::Connection::open(server.folder().join("config/grooverr.db")).unwrap();
        conn.execute("UPDATE library SET state = ?", [state])
            .unwrap();
    };
    // The server looks for new songs by itself, and would set the state back.
    let no_refresh = server.running.app.refreshing.lock().await;
    set_state("CREATING");
    let early = server.editor().call("LinkPublication", update(SHARED));
    assert_eq!(early.await.unwrap_err().reason, "BUSY");
    set_state("ACTIVE");
    drop(no_refresh);

    let linked = server.editor().call("LinkPublication", update(SHARED));
    assert_eq!(linked.await.unwrap()["packRelease"], SHARED);
    let incomplete = only_pack(&server).await;
    assert_eq!(incomplete["incomplete"], true, "{incomplete}");
    assert_eq!(incomplete["createTime"], pack["createTime"]);
    assert_eq!(files_under(&server.packs()), before);

    let done = download_release(&server, SHARED).await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert_eq!(songs_in(&server.packs().join("Shared-Pack!")).len(), 2);
    assert!(!server.packs().join("Shared Pack").exists());
    assert_eq!(only_pack(&server).await["incomplete"], false);
    assert_eq!(publication().await["packRelease"], SHARED);

    let clear = json!({"path": "publications/shared-pack"});
    let cleared = server.editor().call("LinkPublication", clear).await;
    assert!(cleared.unwrap().get("packRelease").is_none());
}

#[tokio::test]
async fn library_ac21_another_copy_of_a_pack_adds_nothing() {
    let server = shared_pack_server("Shared Pack", &["First Song", "Other Name"]).await;
    let before = files_under(&server.packs());
    let made = create_release(&server, SHARED).await;
    let failed = wait_state(&server, made["path"].as_str().unwrap(), "FAILED").await;
    let message = failed["problems"][0]["message"].as_str().unwrap();
    assert!(message.contains("`Other Name`"), "{failed}");
    assert_eq!(files_under(&server.packs()), before);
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
    server
        .until_read(&["sites/arrowcloud", "sites/stepmania-online"])
        .await;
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
async fn discovery_ac16_level_filter_leaves_out_packs_with_unknown_levels() {
    let (_arrowcloud, _smo, server) = filter_server().await;
    let all = server
        .member()
        .call("ListPublications", json!({}))
        .await
        .unwrap();
    let beta = all["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|publication| publication["displayName"] == "Beta Pack")
        .unwrap();
    assert!(beta.get("levels").is_none(), "{beta}");
    let answer = server
        .member()
        .call(
            "ListPublications",
            json!({"filter": "chart_count(9, 11) >= 10"}),
        )
        .await
        .unwrap();
    assert_eq!(result_names(&answer), ["Alpha Pack"], "{answer}");
}

#[tokio::test]
async fn itgdb_reads_the_full_pack_list_to_the_last_page() {
    let site = FakeSite::start_asked(|asked| {
        let nav = r#"<a href="/pack_search/">Search</a>
            <a href="/pack_search/?q=&search_by=name&page=1">1</a>
            <a href="/pack_search/?q=&search_by=name&page=2">2</a>
            <a href="/pack_search/?q=&search_by=name&page=3">3</a>
            <a href="/pack_search/?q=&search_by=name&page=4">4</a>"#;
        let page = |rows| Reply::ok(format!("{}{nav}", crate::support::itgdb::pack_list(rows)));
        match asked.path.as_str() {
            "/pack_search/?q=&search_by=name&page=1" => page(&[(1, "ITG Pack", "Dec 25, 2026", 1)]),
            "/pack_search/?q=&search_by=name&page=2" => {
                page(&[(2, "Other Pack", "Dec 25, 2026", 1)])
            }
            "/pack_search/?q=&search_by=name&page=3" => {
                page(&[(3, "Third Pack", "Dec 25, 2026", 1)])
            }
            "/pack_search/?q=&search_by=name&page=4" => {
                page(&[(4, "Fourth Pack", "Dec 25, 2026", 1)])
            }
            _ => Reply::status(404),
        }
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls.insert("itgdb", site.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    server
        .until(|| async {
            server
                .member()
                .call("ListPublications", json!({}))
                .await
                .unwrap()["totalSize"]
                == 4
        })
        .await;
    let paths = site.paths();
    for page in 1..=4 {
        let path = format!("/pack_search/?q=&search_by=name&page={page}");
        assert!(paths.contains(&path), "{paths:?}");
    }
    assert_eq!(
        paths.iter().filter(|path| path.contains("&page=")).count(),
        4,
        "{paths:?}"
    );
}

#[tokio::test]
async fn publications_filter_and_order_by_every_thing_in_the_comment() {
    let (_arrowcloud, _smo, server) = filter_server().await;
    let names = |answer: &Json| result_names(answer);
    for (filter, expected) in [
        (r#"search("alpha")"#, vec!["Alpha Pack"]),
        (r"chart_count(9, 11) >= 10", vec!["Alpha Pack"]),
        (
            r#"chart_count("DANCE_SINGLE", 9, 11) == 12"#,
            vec!["Alpha Pack"],
        ),
        (r#"display_name == "Alpha Pack""#, vec!["Alpha Pack"]),
        (r#"display_name.startsWith("Beta")"#, vec!["Beta Pack"]),
        (r#"display_name.contains("amma")"#, vec!["Gamma Pack"]),
        (r"song_count >= 5", vec!["Beta Pack"]),
        (r"size_bytes < 1500", vec!["Gamma Pack", "Alpha Pack"]),
        (
            r#"publish_time >= timestamp("2026-12-02T00:00:00Z")"#,
            vec!["Gamma Pack", "Beta Pack"],
        ),
        (
            r#""sites/arrowcloud" in sites && size(sites) == 2"#,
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
        ("size_bytes", ["Gamma Pack", "Alpha Pack", "Beta Pack"]),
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
    let some = names(
        &server
            .member()
            .call(
                "ListPublications",
                json!({"filter": r#"path in ["publications/beta-pack", "publications/gamma-pack"]"#}),
            )
            .await
            .unwrap(),
    );
    assert_eq!(some, ["Gamma Pack", "Beta Pack"], "{some:?}");

    let missing = server
        .member()
        .call(
            "ListPublications",
            json!({"filter": r#"event == "events/nope""#}),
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
                .site_urls
                .insert("stepmania-online", "http://127.0.0.1:1".to_owned());
            let conn = rusqlite::Connection::open(&database).unwrap();
            conn.execute(
                "UPDATE site_answer SET read_time = '2000-01-01T00:00:00.000Z' WHERE query = 'all-packs'",
                [],
            )
            .unwrap();
        })
        .await;
    server.until(|| async { names_site(&server).await }).await;
    let answer = server.call("ListPublications", json!({})).await;
    assert_eq!(result_names(&answer), ["Old Pack"]);

    server
        .admin()
        .call(
            "UpdateSite",
            json!({"path": SMO, "site": {"enabled": false}, "update_mask": "enabled"}),
        )
        .await
        .unwrap();
    wait_for_count(&server, "ListPublications", json!({}), 0).await;
}

/// If `ListPublications` says that the part of the site is missing or old.
async fn names_site(server: &TestServer) -> bool {
    let answer = server.call("ListPublications", json!({})).await;
    has_site(&answer)
}

fn has_site(answer: &serde_json::Value) -> bool {
    answer["unreachable"]
        .as_array()
        .is_some_and(|paths| paths.iter().any(|path| path == SMO))
}

async fn site_state(server: &TestServer) -> serde_json::Value {
    server.call("GetSite", json!({"path": SMO})).await["state"].clone()
}

#[tokio::test]
async fn discovery_ac37_a_site_is_named_as_being_read_until_its_packs_are_in_the_catalogue() {
    let reply = smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Slow Pack", 1, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Slow Pack", 1, 1000, 2026, 12, 1)]),
        ..SiteData::default()
    });
    let smo = FakeSite::start(move |path| reply(path).slow(2, Duration::from_millis(300))).await;
    let server = smo_server(&smo).await;
    assert_eq!(site_state(&server).await, "CREATING");
    assert!(names_site(&server).await);

    // At no moment does an answer without the pack look complete.
    let songs = json!({"parent": "publications/-"});
    let done = || async {
        let of_songs = server.call("ListPublicationSongs", songs.clone()).await;
        let answer = server.call("ListPublications", json!({})).await;
        let is_read = !has_site(&answer);
        assert!(has_site(&of_songs) || is_read, "{of_songs}");
        if is_read {
            assert_eq!(result_names(&answer), ["Slow Pack"]);
            assert_eq!(site_state(&server).await, "ACTIVE");
        }
        is_read
    };
    server.until(done).await;

    // One that is off is not waited for. One that is on again is, until its packs are back.
    let turn = async |enabled: bool| {
        let request = json!({"path": SMO, "site": {"enabled": enabled}});
        server.admin().call("UpdateSite", request).await.unwrap()
    };
    assert_eq!(turn(false).await["state"], "ACTIVE");
    wait_for_count(&server, "ListPublications", json!({}), 0).await;
    assert!(!names_site(&server).await);
    assert_eq!(turn(true).await["state"], "CREATING");
    server.until(done).await;

    // The daily reading is not named, because the last lists are complete.
    let database = rusqlite::Connection::open(server.folder().join("config/grooverr.db")).unwrap();
    database
        .execute(
            "UPDATE catalogue_site SET read_time = '2026-01-01T00:00:00Z'",
            [],
        )
        .unwrap();
    assert!(!names_site(&server).await);
    assert_eq!(site_state(&server).await, "ACTIVE");

    // To look again leaves the packs there, and says that newer ones can come.
    let refresh = json!({"path": SMO});
    let site = server.call("RefreshSite", refresh).await;
    assert_eq!(site["state"], "UPDATING", "{site}");
    let answer = server.call("ListPublications", json!({})).await;
    assert!(has_site(&answer), "{answer}");
    assert_eq!(result_names(&answer), ["Slow Pack"]);
    server.until(done).await;
}

#[tokio::test]
async fn discovery_ac37_a_site_that_fails_before_it_was_read_is_named_as_down() {
    let smo = FakeSite::start(|_| Reply::status(500)).await;
    let server = smo_server(&smo).await;
    server
        .until(|| async { site_state(&server).await == "SUSPENDED" })
        .await;
    let answer = server.call("ListPublications", json!({})).await;
    assert!(has_site(&answer), "{answer}");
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
    config.site_urls.insert("stepmania-online", smo.url.clone());
    let running = grooverr::server::start::start(config.clone())
        .await
        .unwrap();
    let server = TestServer::with(running, folder).await;
    server.until_read(&["sites/stepmania-online"]).await;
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
            config.site_urls.insert("stepmania-online", smo.url.clone());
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
    config.site_urls.insert("stepmania-online", smo.url.clone());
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
    config.site_backoff = Duration::from_millis(1);
    config.site_retry_cap = Duration::from_millis(4);
    config.site_urls.insert("stepmania-online", smo.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    let site = json!({"path": "sites/stepmania-online"});
    server
        .until(|| async { server.call("GetSite", site.clone()).await["state"] == "SUSPENDED" })
        .await;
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
    config.site_delay = Duration::from_hours(1);
    config.site_urls = grooverr_sites::base_urls()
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

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of a blocked site")]
async fn discovery_ac19_a_blocked_site_keeps_its_lists_and_asks_again_after_its_time_also_after_a_start()
 {
    use std::sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    };
    let mode = Arc::new(AtomicU8::new(0));
    let control = Arc::clone(&mode);
    let normal = smo::handler(SiteData::default());
    let changed = smo::handler(SiteData {
        pack_list: smo::pack_list(&[(2, "Changed Pack", 1, 1000, "null")]),
        details: smo::details(&[smo::detail_row(2, "Changed Pack", 1, 1000, 2026, 12, 1)]),
        ..SiteData::default()
    });
    let site = FakeSite::start(move |path| match control.load(Ordering::Relaxed) {
        1 => Reply::status(403),
        2 => changed(path),
        _ => normal(path),
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.join_pause = Duration::from_millis(100);
    config.site_urls = [("stepmania-online", site.url.clone())].into();
    let server = TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await;
    wait_for_count(&server, "ListPublications", json!({}), 3).await;

    mode.store(1, Ordering::Relaxed);
    server.call("RefreshSite", json!({"path": SMO})).await;
    server
        .until(|| async {
            server.call("GetSite", json!({"path": SMO})).await["state"] == "SUSPENDED"
        })
        .await;
    let blocked = server.call("GetSite", json!({"path": SMO})).await;
    assert_eq!(
        blocked["problems"][0]["reason"], "SITE_BLOCKED",
        "{blocked}"
    );
    let retry: jiff::Timestamp = blocked["retryTime"].as_str().unwrap().parse().unwrap();
    let wait = Duration::try_from(retry.duration_since(jiff::Timestamp::now())).unwrap();
    assert!(
        wait >= Duration::from_hours(20).saturating_sub(Duration::from_mins(1)),
        "{wait:?}"
    );
    assert!(
        wait <= Duration::from_hours(28) + Duration::from_mins(1),
        "{wait:?}"
    );
    let kept = server.list("ListPublications", json!({})).await;
    let mut names = kept
        .iter()
        .map(|item| item["displayName"].as_str().unwrap_or_default().to_owned())
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, ["Alpha", "Beta", "Gamma"], "{kept:?}");
    let asked = site.requests().len();

    let url = site.url.clone();
    mode.store(2, Ordering::Relaxed);
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.join_pause = Duration::from_millis(100);
            config.site_urls = [("stepmania-online", url)].into();
        })
        .await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(
        site.requests().len(),
        asked,
        "a start before its time asks nothing"
    );
    assert_eq!(server.list("ListPublications", json!({})).await.len(), 3);

    let database = server.folder().join("config/grooverr.db");
    let url = site.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.join_pause = Duration::from_millis(100);
            config.site_urls = [("stepmania-online", url)].into();
            let conn = rusqlite::Connection::open(database).unwrap();
            conn.execute(
                "UPDATE site SET retry_time = '2000-01-01T00:00:00.000Z' WHERE path = ?",
                [SMO],
            )
            .unwrap();
        })
        .await;
    server
        .until(|| async {
            server
                .list("ListPublications", json!({}))
                .await
                .iter()
                .any(|item| item["displayName"] == "Changed Pack")
        })
        .await;
    assert!(site.requests().len() > asked);
    // The pack can be there before the last of the lists.
    server
        .until(|| async { site_state(&server).await == "ACTIVE" })
        .await;
    let active = server.call("GetSite", json!({"path": SMO})).await;
    assert!(active.get("retryTime").is_none(), "{active}");
}

#[tokio::test]
async fn discovery_ac20_a_slow_site_and_a_blocked_site_do_not_hold_up_a_third_or_a_person() {
    let slow =
        FakeSite::start(|_| Reply::ok("x".repeat(200)).slow(2, Duration::from_secs(15))).await;
    let blocked = FakeSite::start(|_| Reply::status(403)).await;
    let third = FakeSite::start(smo::handler(SiteData::default())).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.join_pause = Duration::from_millis(100);
    config.site_urls = [
        ("itgdb", slow.url.clone()),
        ("etterna-online", blocked.url.clone()),
        ("stepmania-online", third.url.clone()),
    ]
    .into();
    let server = TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await;
    tokio::time::timeout(Duration::from_secs(3), async {
        server
            .until(|| async {
                server
                    .list("ListPublications", json!({}))
                    .await
                    .iter()
                    .any(|item| item["displayName"] == "Alpha")
            })
            .await;
    })
    .await
    .expect("the third site shows while the others stall");
    let started = std::time::Instant::now();
    let answer = server
        .member()
        .call("ListPublications", json!({}))
        .await
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(1));
    assert!(result_names(&answer).contains(&"Alpha".to_owned()));
    tokio::time::timeout(Duration::from_secs(2), server.stop())
        .await
        .expect("a stop ends the slow worker at once");
}

#[tokio::test]
async fn a_list_that_is_gone_is_asked_only_once() {
    let site = FakeSite::start(|_| Reply::status(404)).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls = [("etterna-online", site.url.clone())].into();
    let server = TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await;
    server.until(|| async { !site.requests().is_empty() }).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(site.requests().len(), 1, "{:?}", site.paths());
    let _ = server.stop().await;
}

const SHEET_EVENTS_HEADER: &str = "Date,Pack,Songs,Organizer,Location,Minmax lvl (target),Minmax lvl (total),BPM,Difficulties,Comments,Type,Type";
const SHEET_INDEX_HEADER: &str = "Date,Pack name,Songcount,Stepartist(s),Target block,Content Type";

async fn sheet_server(
    events: String,
    index: String,
    adjust: impl FnOnce(&mut grooverr::server::config::Config),
) -> TestServer {
    let site = FakeSite::start(move |path| {
        if path == "/export?format=csv&gid=363173862" {
            Reply::ok(events.clone())
        } else if path == "/export?format=csv&gid=424051864" {
            Reply::ok(index.clone())
        } else {
            Reply::status(404)
        }
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls.insert("itg-packs", site.url.clone());
    adjust(&mut config);
    let running = grooverr::server::start::start(config).await.unwrap();
    TestServer::with(running, folder).await
}

fn events_csv(rows: &[&str]) -> String {
    format!("{SHEET_EVENTS_HEADER}\n{}\n", rows.join("\n"))
}

fn index_csv(rows: &[&str]) -> String {
    format!("{SHEET_INDEX_HEADER}\n{}\n", rows.join("\n"))
}

#[tokio::test]
async fn sheet_events_parts_numbers_states_and_corrections() {
    // The states follow from the day on which the test runs.
    let year = jiff::Timestamp::now().in_tz("UTC").unwrap().year();
    let [last_year, this_year, next_year] = [-1, 0, 1].map(|years| (year + years).to_string());
    let events = events_csv(&[
        "Unknown Year",
        "?,No Year Pack,1,,,,,,,,,",
        &last_year,
        "Jan 1-Jan 2,Old Event,1,,,,,,,,,",
        &this_year,
        "Jan 1-Dec 31,Now Event,1,,,,,,,,,",
        "Apr,Month Event,1,,,,,,,,,",
        "Mar 9-12,Spring Event,1,Someone,Online,,,,,,,,",
        "Dec 16,In The Golf,1,Someone,Online,,,,,,,,",
        "ITL Online 2026,ITL Online 2026,1,,,,,,,,,",
        "ITL Online 2026 Unlocks,ITL Online 2026 Unlocks,1,,,,,,,,,",
        "Rumble in the Prairie,Rumble in the Prairie,1,,,,,,,,,",
        "Rumble in the Prairie 2,Rumble in the Prairie 2,1,,,,,,,,,",
        &next_year,
        "Jan 1-Jan 2,Next Event,1,,,,,,,,,",
    ]);
    let spring = format!("{year},Spring Event,1,D.Vogan & Various,1,Technical/Stamina");
    let index = index_csv(&[&spring, "2026,Jump & Spin,1,Jump & Spin,1,"]);
    let server = sheet_server(events, index, |_| {}).await;
    server
        .until(|| async {
            server.member().call("ListEvents", json!({})).await.unwrap()["results"]
                .as_array()
                .unwrap()
                .len()
                == 10
        })
        .await;
    let answer = server.member().call("ListEvents", json!({})).await.unwrap();
    let names = result_names(&answer);
    // Both are on now. The year of In The Golf is always 2026, so it comes after an event of this year.
    assert_eq!(names[0], "Now Event", "{answer}");
    assert_eq!(names[1], "In The Golf", "{answer}");
    assert_eq!(names[2], "Next Event", "{answer}");
    let has = |name: &str| names.iter().any(|each| each == name);
    assert!(!has("ITL Online 2026 Unlocks"), "{answer}");
    assert!(has("Rumble in the Prairie 2"), "{answer}");
    let events = answer["results"].as_array().unwrap();
    let find = |name: &str| {
        events
            .iter()
            .find(|event| event["displayName"] == name)
            .unwrap()
    };
    let golf = find("In The Golf");
    assert_eq!(golf["state"], "CURRENT", "{golf}");
    assert_eq!(golf["organizer"], "ArrowCloud", "{golf}");
    assert_eq!(golf["location"], "Online", "{golf}");
    assert_eq!(golf["pageUrl"], "https://golf.arrowcloud.dance", "{golf}");
    let old = find("Old Event");
    assert_eq!(old["state"], "PAST", "{old}");
    let now = find("Now Event");
    assert_eq!(now["state"], "CURRENT", "{now}");
    let next = find("Next Event");
    assert_eq!(next["state"], "UPCOMING", "{next}");
    let month = find("Month Event");
    assert!(month.get("state").is_none(), "{month}");
    assert_eq!(month["year"], year, "{month}");
    assert!(month.get("startDate").is_none(), "{month}");
    let no_year = find("No Year Pack");
    assert!(no_year.get("year").is_none(), "{no_year}");
    let spring = find("Spring Event");
    assert_eq!(spring["startDate"], format!("{year}-03-09"), "{spring}");
    assert_eq!(spring["endDate"], format!("{year}-03-12"), "{spring}");
    assert_eq!(spring["organizer"], "Someone", "{spring}");
    server
        .until(|| async {
            server
                .member()
                .call("ListStepArtists", json!({"filter": r#"search("d.vogan")"#}))
                .await
                .unwrap()["results"]
                .as_array()
                .unwrap()
                .len()
                == 1
        })
        .await;
    let artists = server
        .member()
        .call("ListStepArtists", json!({}))
        .await
        .unwrap();
    assert_eq!(result_names(&artists), ["D.Vogan"], "{artists}");
    let artist = &artists["results"][0];
    assert_eq!(artist["path"], "step-artists/d-vogan", "{artist}");
    assert_eq!(artist["knownAliases"], json!(["DVogan"]), "{artist}");
    let by_alias = server
        .member()
        .call("ListStepArtists", json!({"filter": r#"search("d.vogan")"#}))
        .await
        .unwrap();
    assert_eq!(result_names(&by_alias), ["D.Vogan"], "{by_alias}");
}

fn itgdb_list_with(row: &str) -> String {
    format!(r"<!DOCTYPE html><html><body><table><tbody>{row}</tbody></table></body></html>")
}

fn itgdb_row(id: u64, name: &str, author: &str, badges: &[&str], songs: i32) -> String {
    let badges = badges
        .iter()
        .map(|badge| {
            format!(
                r#"<span class="badge rounded-pill category-badge" data-bs-title="{badge}">{}</span>"#,
                &badge[..1]
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        r#"<tr>
  <td class="bn-cell"></td>
  <td class="lh-sm text-start"><a href="/packs/{id}/">{name}</a> {badges}</td>
  <td>{author}</td>
  <td class="text-start small">Dec 25, 2026<br />{songs} <span class="opacity-50">songs</span></td>
  <td class="song-meter"></td>
</tr>"#
    )
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of the catalogue")]
async fn tags_events_authors_and_the_pack_link_from_all_sources() {
    let itgdb = FakeSite::start_asked(crate::support::itgdb::handler(
        crate::support::itgdb::ItgdbData {
            newest: itgdb_list_with(&itgdb_row(
                1,
                "ITL Online 2026 Pack",
                "Some Author",
                &["Technical", "Compilation", "DDR Scale"],
                2,
            )),
            search: itgdb_list_with(&itgdb_row(
                1,
                "ITL Online 2026 Pack",
                "Some Author",
                &["Technical", "Compilation", "DDR Scale"],
                2,
            )),
            pages: Vec::new(),
        },
    ))
    .await;
    let events = events_csv(&["2026", "Mar 9-Jun 10,ITL Online 2026,1,,,,,,,,,"]);
    let index = index_csv(&["2026,ITL Online 2026 Pack,2,Alice,1,Technical/Stamina"]);
    let sheet = FakeSite::start(move |path| {
        if path == "/export?format=csv&gid=363173862" {
            Reply::ok(events.clone())
        } else if path == "/export?format=csv&gid=424051864" {
            Reply::ok(index.clone())
        } else {
            Reply::status(404)
        }
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls.insert("itg-packs", sheet.url.clone());
    config.site_urls.insert("itgdb", itgdb.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    wait_for_count(&server, "ListPublications", json!({}), 1).await;
    server
        .until(|| async {
            server
                .member()
                .call("ListStepArtists", json!({}))
                .await
                .unwrap()["results"]
                .as_array()
                .unwrap()
                .len()
                >= 2
        })
        .await;
    let publication = &server.list("ListPublications", json!({})).await[0];
    assert_eq!(
        publication["tags"],
        json!(["compilation", "ddr-scale", "stream", "technical"]),
        "{publication}"
    );
    assert_eq!(
        publication["event"], "events/itl-online-2026",
        "{publication}"
    );
    let artists = publication["stepArtists"].as_array().unwrap();
    assert!(
        artists.contains(&json!("step-artists/alice")),
        "{publication}"
    );
    assert!(
        artists.contains(&json!("step-artists/some-author")),
        "{publication}"
    );
    let filtered = server
        .list(
            "ListPublications",
            json!({"filter": r#""technical" in tags"#}),
        )
        .await;
    assert_eq!(filtered.len(), 1, "{filtered:?}");
    assert_eq!(filtered[0]["displayName"], "ITL Online 2026 Pack");
    let sized = server
        .list("ListPublications", json!({"filter": "size(tags) == 4"}))
        .await;
    assert_eq!(sized.len(), 1, "{sized:?}");
    assert_eq!(sized[0]["displayName"], "ITL Online 2026 Pack");

    // A pack of the library with one song less still links to the publication.
    TestSong::new("Only One").write(&server.packs().join("ITL Online 2026 Pack"));
    server.refresh().await;
    let pack = server.list("ListPacks", json!({})).await.pop().unwrap();
    let pack_path = pack["path"].as_str().unwrap().to_owned();
    assert_eq!(pack["tags"], publication["tags"], "{pack}");
    assert_eq!(pack["event"], "events/itl-online-2026", "{pack}");
    let by_event = server
        .list(
            "ListPacks",
            json!({"filter": r#"event == "events/itl-online-2026""#}),
        )
        .await;
    assert_eq!(by_event.len(), 1, "{by_event:?}");
    let by_tag = server
        .list("ListPacks", json!({"filter": r#""technical" in tags"#}))
        .await;
    assert_eq!(by_tag.len(), 1, "{by_tag:?}");
    let linked = server
        .list(
            "ListPublications",
            json!({"filter": format!(r#"pack == "{pack_path}""#)}),
        )
        .await;
    assert_eq!(linked.len(), 1, "{linked:?}");
    assert_eq!(linked[0]["path"], publication["path"], "{linked:?}");

    let none = TestSong::new("Lonely");
    none.write(&server.packs().join("No Site Pack"));
    server.refresh().await;
    let lonely = server
        .list(
            "ListPacks",
            json!({"filter": r#"display_name == "No Site Pack""#}),
        )
        .await
        .pop()
        .unwrap();
    assert!(lonely.get("tags").is_none(), "{lonely}");
    assert!(lonely.get("event").is_none(), "{lonely}");
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of the catalogue")]
async fn step_artists_link_credits_and_has_songs_by_asks_once() {
    let smo = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Alice Pack", 2, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Alice Pack", 2, 1000, 2026, 12, 1)]),
        credit:
            r#"{"results":[{"id":1,"name":"Alice Pack","songs_count":2,"matching_songs":["One"]}]}"#
                .to_owned(),
        ..SiteData::default()
    }))
    .await;
    let events = events_csv(&["2026", "Jan 1-Jan 2,Some Event,1,,,,,,,,,"]);
    let index = index_csv(&[
        "2026,Alice Pack,2,Alice,1,Technical",
        "2026,Bob Pack,1,Bob,1,Technical",
        "2026,Other Pack,1,Alice!,1,Technical",
    ]);
    let sheet = FakeSite::start(move |path| {
        if path == "/export?format=csv&gid=363173862" {
            Reply::ok(events.clone())
        } else if path == "/export?format=csv&gid=424051864" {
            Reply::ok(index.clone())
        } else {
            Reply::status(404)
        }
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls.insert("itg-packs", sheet.url.clone());
    config.site_urls.insert("stepmania-online", smo.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    server
        .until_read(&["sites/itg-packs", "sites/stepmania-online"])
        .await;
    wait_for_count(&server, "ListPublications", json!({}), 1).await;
    server
        .until(|| async {
            server
                .member()
                .call("ListStepArtists", json!({"filter": r#"search("alice")"#}))
                .await
                .unwrap()["results"]
                .as_array()
                .unwrap()
                .len()
                == 1
        })
        .await;

    let answer = server
        .member()
        .call(
            "ListPublications",
            json!({"filter": r#"has_songs_by("step-artists/alice")"#}),
        )
        .await
        .unwrap();
    let found = answer["results"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{answer:?}");
    assert_eq!(found[0]["displayName"], "Alice Pack");
    let unreachable = answer["unreachable"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        !unreachable.iter().any(|path| path == "sites/itg-packs"),
        "{answer}"
    );
    let sheet = server
        .call("GetSite", json!({"path": "sites/itg-packs"}))
        .await;
    assert_eq!(sheet["state"], "ACTIVE", "{sheet}");
    assert!(sheet.get("problems").is_none(), "{sheet}");
    let credit_asks = || {
        smo.paths()
            .into_iter()
            .filter(|path| path.ends_with("&type=credit&exact=1"))
            .count()
    };
    // Once for each spelling: "Alice" and "Alice!".
    assert_eq!(credit_asks(), 2, "{:?}", smo.paths());
    let again = server
        .list(
            "ListPublications",
            json!({"filter": r#"has_songs_by("step-artists/alice")"#}),
        )
        .await;
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!(credit_asks(), 2, "{:?}", smo.paths());

    TestSong::new("Both")
        .with_step_artist("Alice & Bob")
        .write(&server.packs().join("Bob Pack"));
    TestSong::new("Unknown Part")
        .with_step_artist("Alice & Nobody")
        .with_charts(vec![("dance-single", "Hard", 8, "1000\n0001\n1000\n0001")])
        .write(&server.packs().join("Unknown Pack"));
    server.refresh().await;
    let charts = server.list("ListCharts", json!({})).await;
    let both_chart = charts
        .iter()
        .find(|chart| chart["displayName"] == "Both")
        .unwrap();
    assert_eq!(
        both_chart["steps"][0]["stepArtists"],
        json!(["step-artists/alice", "step-artists/bob"]),
        "{both_chart}"
    );
    let unknown_chart = charts
        .iter()
        .find(|chart| chart["displayName"] == "Unknown Part")
        .unwrap();
    assert!(
        unknown_chart["steps"][0].get("stepArtists").is_none(),
        "{unknown_chart}"
    );
    let by_step = server
        .list(
            "ListCharts",
            json!({"filter": r#"steps.exists(s, "step-artists/alice" in s.step_artists)"#}),
        )
        .await;
    assert_eq!(by_step.len(), 1, "{by_step:?}");
    assert_eq!(by_step[0]["displayName"], "Both");
    let by_size = server
        .list(
            "ListCharts",
            json!({"filter": r"steps.exists(s, s.step_artists.size() > 1)"}),
        )
        .await;
    assert_eq!(by_size.len(), 1, "{by_size:?}");
    assert_eq!(by_size[0]["displayName"], "Both");
}

#[tokio::test]
async fn discovery_ac14_a_pack_in_the_library_before_the_event_finds_it_in_both() {
    let itgdb = FakeSite::start_asked(crate::support::itgdb::handler(
        crate::support::itgdb::ItgdbData {
            newest: itgdb_list_with(&itgdb_row(
                1,
                "ITL Online 2026 Pack",
                "Some Author",
                &["Technical"],
                1,
            )),
            search: itgdb_list_with(&itgdb_row(
                1,
                "ITL Online 2026 Pack",
                "Some Author",
                &["Technical"],
                1,
            )),
            pages: Vec::new(),
        },
    ))
    .await;
    let events = events_csv(&["2026", "Mar 9-Jun 10,ITL Online 2026,1,,,,,,,,,"]);
    let index = index_csv(&["2026,ITL Online 2026 Pack,1,Alice,1,Technical"]);
    let site = FakeSite::start(move |path| {
        if path == "/export?format=csv&gid=363173862" {
            Reply::ok(events.clone())
        } else if path == "/export?format=csv&gid=424051864" {
            Reply::ok(index.clone())
        } else {
            Reply::status(404)
        }
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    TestSong::new("First Song").write(&folder.path().join("packs/ITL Online 2026 Pack"));
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls.insert("itg-packs", site.url.clone());
    config.site_urls.insert("itgdb", itgdb.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    server
        .until(|| async {
            let packs = server.list("ListPacks", json!({})).await;
            packs
                .first()
                .is_some_and(|pack| pack.get("event").is_some() && pack.get("tags").is_some())
        })
        .await;
    let pack = server.list("ListPacks", json!({})).await.remove(0);
    assert_eq!(pack["event"], "events/itl-online-2026", "{pack}");
    let by_event = server
        .list(
            "ListPacks",
            json!({"filter": r#"event == "events/itl-online-2026""#}),
        )
        .await;
    assert_eq!(by_event.len(), 1, "{by_event:?}");
    let pack_path = pack["path"].as_str().unwrap().to_owned();
    let found = server
        .list(
            "ListPublications",
            json!({"filter": format!(r#"pack == "{pack_path}""#)}),
        )
        .await;
    assert_eq!(found.len(), 1, "{found:?}");
    let by_publication_event = server
        .list(
            "ListPublications",
            json!({"filter": r#"event == "events/itl-online-2026""#}),
        )
        .await;
    assert_eq!(by_publication_event.len(), 1, "{by_publication_event:?}");
}

#[tokio::test]
async fn discovery_ac17_library_pack_keeps_tags_and_event_with_sites_down_and_restart() {
    let itgdb = FakeSite::start_asked(crate::support::itgdb::handler(
        crate::support::itgdb::ItgdbData {
            newest: itgdb_list_with(&itgdb_row(
                1,
                "ITL Online 2026 Pack",
                "Some Author",
                &["Technical"],
                1,
            )),
            search: itgdb_list_with(&itgdb_row(
                1,
                "ITL Online 2026 Pack",
                "Some Author",
                &["Technical"],
                1,
            )),
            pages: Vec::new(),
        },
    ))
    .await;
    let events = events_csv(&["2026", "Mar 9-Jun 10,ITL Online 2026,1,,,,,,,,,"]);
    let index = index_csv(&["2026,ITL Online 2026 Pack,1,Alice,1,Technical"]);
    let sheet = FakeSite::start(move |path| {
        if path == "/export?format=csv&gid=363173862" {
            Reply::ok(events.clone())
        } else if path == "/export?format=csv&gid=424051864" {
            Reply::ok(index.clone())
        } else {
            Reply::status(404)
        }
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    TestSong::new("Song").write(&folder.path().join("packs/ITL Online 2026 Pack"));
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls.insert("itg-packs", sheet.url.clone());
    config.site_urls.insert("itgdb", itgdb.url.clone());
    let running = grooverr::server::start::start(config).await.unwrap();
    let server = TestServer::with(running, folder).await;
    server.until_read(&["sites/itg-packs", "sites/itgdb"]).await;
    server
        .until(|| async {
            let publications = server.list("ListPublications", json!({})).await;
            publications.len() == 1 && publications[0].get("pack").is_some()
        })
        .await;
    let before = server.list("ListPacks", json!({})).await.remove(0);
    let pack_path = before["path"].as_str().unwrap().to_owned();
    assert_eq!(before["event"], "events/itl-online-2026", "{before}");
    assert_eq!(before["tags"], json!(["technical"]), "{before}");
    let database = server.folder().join("config/grooverr.db");
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.site_urls = config
                .site_urls
                .keys()
                .map(|id| (*id, "http://127.0.0.1:1".to_owned()))
                .collect();
            let conn = rusqlite::Connection::open(&database).unwrap();
            conn.execute(
                "UPDATE site_answer SET read_time = '2000-01-01T00:00:00.000Z'",
                [],
            )
            .unwrap();
        })
        .await;
    let after = server.list("ListPacks", json!({})).await.remove(0);
    assert_eq!(after["event"], "events/itl-online-2026", "{after}");
    assert_eq!(after["tags"], json!(["technical"]), "{after}");
    let found = server
        .list(
            "ListPublications",
            json!({"filter": format!(r#"pack == "{pack_path}""#)}),
        )
        .await;
    assert_eq!(found.len(), 1, "{found:?}");
}

#[tokio::test]
async fn the_sheet_site_can_be_turned_off_and_its_events_go() {
    let events = events_csv(&["2026", "Mar 9-Jun 10,ITL Online 2026,1,,,,,,,,,"]);
    let index = index_csv(&["2026,ITL Online 2026 Pack,1,Alice,1,Technical"]);
    let server = sheet_server(events, index, |_| {}).await;
    server
        .until(|| async {
            server
                .list("ListEvents", json!({}))
                .await
                .iter()
                .any(|event| event["displayName"] == "ITL Online 2026")
        })
        .await;
    server
        .admin()
        .call(
            "UpdateSite",
            json!({"path": "sites/itg-packs", "site": {"enabled": false}}),
        )
        .await
        .unwrap();
    server
        .until(|| async {
            server
                .list("ListEvents", json!({}))
                .await
                .iter()
                .all(|event| event["displayName"] != "ITL Online 2026")
        })
        .await;
    let site = server
        .call("GetSite", json!({"path": "sites/itg-packs"}))
        .await;
    assert_eq!(site["enabled"], false, "{site}");
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of the catalogue")]
async fn the_sheet_down_changed_and_back_keeps_the_old_answer_and_the_next_start_asks_nothing() {
    use std::sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    };
    let mode = Arc::new(AtomicU8::new(0));
    let events = events_csv(&["2026", "Mar 9-Jun 10,ITL Online 2026,1,,,,,,,,,"]);
    let changed = "Wrong,Header\n".to_owned();
    let hole = Arc::clone(&mode);
    let site = FakeSite::start(move |path| match hole.load(Ordering::Relaxed) {
        1 => Reply::status(503),
        2 => Reply::ok(changed.clone()),
        _ => {
            if path == "/export?format=csv&gid=363173862" {
                Reply::ok(events.clone())
            } else if path == "/export?format=csv&gid=424051864" {
                Reply::ok(index_csv(&[
                    "2026,ITL Online 2026 Pack,1,Alice,1,Technical",
                ]))
            } else {
                Reply::status(404)
            }
        }
    })
    .await;
    let folder = tempfile::tempdir().unwrap();
    let database = folder.path().join("config/grooverr.db");
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_urls.insert("itg-packs", site.url.clone());
    let running = grooverr::server::start::start(config.clone())
        .await
        .unwrap();
    let server = TestServer::with(running, folder).await;
    let has_itl = |events: &[Json]| {
        events
            .iter()
            .any(|event| event["displayName"] == "ITL Online 2026")
    };
    server
        .until(|| async { has_itl(&server.list("ListEvents", json!({})).await) })
        .await;
    let asked = site
        .paths()
        .iter()
        .filter(|path| path.starts_with("/export"))
        .count();

    // A second start with a fresh answer asks nothing.
    let mut server = server
        .started_again_with(|config| {
            config.catalogue = true;
            config.site_urls.insert("itg-packs", site.url.clone());
        })
        .await;
    assert_eq!(
        site.paths()
            .iter()
            .filter(|path| path.starts_with("/export"))
            .count(),
        asked
    );
    assert!(has_itl(&server.list("ListEvents", json!({})).await));

    // Down and changed keep the old answer.
    for wrong in [1, 2] {
        mode.store(wrong, Ordering::Relaxed);
        server = server
            .started_again_with(|config| {
                config.catalogue = true;
                config.site_urls.insert("itg-packs", site.url.clone());
                let conn = rusqlite::Connection::open(&database).unwrap();
                conn.execute(
                    "UPDATE site_answer SET read_time = '2000-01-01T00:00:00.000Z' WHERE source = 'sites/itg-packs'",
                    [],
                )
                .unwrap();
            })
            .await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        let events = server.list("ListEvents", json!({})).await;
        assert!(has_itl(&events), "{events:?}");
    }
    // Back gives the new answer with its dates.
    mode.store(0, Ordering::Relaxed);
    server = server
        .started_again_with(|config| {
            config.catalogue = true;
            config.site_urls.insert("itg-packs", site.url.clone());
            let conn = rusqlite::Connection::open(&database).unwrap();
            conn.execute(
                "UPDATE site_answer SET read_time = '2000-01-01T00:00:00.000Z' WHERE source = 'sites/itg-packs'",
                [],
            )
            .unwrap();
        })
        .await;
    server
        .until(|| async {
            server
                .list("ListEvents", json!({}))
                .await
                .first()
                .is_some_and(|event| event["displayName"] == "In The Golf")
                && server
                    .list("ListEvents", json!({}))
                    .await
                    .iter()
                    .any(|event| {
                        event["displayName"] == "ITL Online 2026"
                            && event["startDate"] == "2026-03-09"
                    })
        })
        .await;
    let _ = server;
}

#[tokio::test]
async fn sheet_merges_rows_of_one_event_and_events_with_only_signs() {
    let events = events_csv(&[
        "Unknown Year",
        "Jan 1,French Coast Stamina,1,Old Org,Old Place,,,,,,,,",
        "2016",
        "Dec 1-Dec 2,French Coast Stamina,1,,,,,,,,,",
        "2025",
        "Jan 1-Jan 2,ITG Eurocup,1,Org,Place,,,,,,,,",
        "2026",
        "Feb 1-Feb 2,ITG Eurocup,1,,,,,,,,,",
        "Mar 1,!!!,1,,,,,,,,,",
        "2017",
        "Jul 23,SRPG 1 (ECS6 Qualifiers) (Base Pack Only),1,,,,,,,,,",
        "Q3,Old Cup,1,,,,,,,,,",
        "Mar 2,???,1,,,,,,,,,",
    ]);
    let index = index_csv(&[
        "2026,First Pack,1,Spooty,1,Technical",
        "2026,Second Pack,1,Spooty!,1,Technical",
        "2026,Third Pack,1,Spooty,1,Technical",
    ]);
    let server = sheet_server(events, index, |_| {}).await;
    server
        .until(|| async {
            server.list("ListEvents", json!({})).await.len() == 7
                && server.list("ListStepArtists", json!({})).await.len() == 1
        })
        .await;
    let events = server.list("ListEvents", json!({})).await;
    let find = |name: &str| {
        events
            .iter()
            .find(|event| event["displayName"] == name)
            .unwrap_or_else(|| panic!("{name} missing: {events:?}"))
    };
    let french = find("French Coast Stamina");
    assert_eq!(french["year"], 2016, "{french}");
    assert_eq!(french["startDate"], "2016-12-01", "{french}");
    assert_eq!(french["endDate"], "2016-12-02", "{french}");
    assert_eq!(french["organizer"], "Old Org", "{french}");
    assert_eq!(french["location"], "Old Place", "{french}");
    let itg = find("ITG Eurocup");
    assert_eq!(itg["year"], 2026, "{itg}");
    assert_eq!(itg["startDate"], "2026-02-01", "{itg}");
    assert_eq!(itg["endDate"], "2026-02-02", "{itg}");
    assert_eq!(itg["organizer"], "Org", "{itg}");
    assert_eq!(itg["location"], "Place", "{itg}");
    assert_eq!(find("Stamina RPG 1")["path"], "events/stamina-rpg-1");
    let old = find("Old Cup");
    assert_eq!(old["state"], "PAST", "{old}");
    assert!(old.get("startDate").is_none(), "{old}");
    let signs = events
        .iter()
        .filter(|event| event["displayName"] == "!!!" || event["displayName"] == "???")
        .collect::<Vec<_>>();
    assert_eq!(signs.len(), 2, "{events:?}");
    assert_ne!(signs[0]["path"], signs[1]["path"], "{signs:?}");
    for sign in signs {
        assert!(
            sign["path"].as_str().unwrap().starts_with("events/"),
            "{sign}"
        );
        assert_eq!(sign["path"].as_str().unwrap().len(), "events/".len() + 6);
    }
    let artists = server.list("ListStepArtists", json!({})).await;
    assert_eq!(artists[0]["displayName"], "Spooty", "{artists:?}");
    assert_eq!(
        artists[0]["knownAliases"],
        json!(["Spooty!"]),
        "{artists:?}"
    );
}

/// Three packs by Ann and Bob, two of them of one event and played, and a site that ranks both people and one more.
async fn numbers_server() -> TestServer {
    let rows = [
        itgdb_row(1, "Cup 2026 One", "Ann", &["Technical"], 1),
        itgdb_row(2, "Cup 2026 Two", "Ann & Bob", &["Technical", "Stamina"], 1),
        itgdb_row(3, "Other", "Bob", &["Stamina"], 1),
    ]
    .concat()
    // Not all came out on one day.
    .replacen("Dec 25, 2026", "Dec 1, 2026", 1);
    let itgdb = FakeSite::start_asked(crate::support::itgdb::handler(
        crate::support::itgdb::ItgdbData {
            newest: itgdb_list_with(&rows),
            search: itgdb_list_with(&rows),
            pages: Vec::new(),
        },
    ))
    .await;
    let arrowcloud = FakeSite::start(|path| {
        let pack = |id: u64, name: &str, plays: u64| {
            json!({"id": id, "name": name, "simfileCount": 1, "popularity": 1.0, "difficulty": null,
                "popularityTrend": {"bucketDays": 7, "plays": [plays], "players": [1]}})
        };
        if path.starts_with("/packs?") {
            let data = [pack(1, "Cup 2026 One", 9), pack(2, "Cup 2026 Two", 5)];
            return Reply::ok(json!({"data": data, "meta": {"hasNextPage": false}}).to_string());
        }
        Reply::status(404)
    })
    .await;
    let itgcontent = FakeSite::start(|path| match path {
        "/booster/authors.json" => {
            let author = |name: &str, score: u64| {
                json!({"name": name, "packs": 1, "popular": 1, "score": score, "last": "2026-12-17"})
            };
            let authors = [author("Bob", 30), author("Cleo", 20), author("Ann", 10)];
            Reply::ok(json!({"built": "2026-12-28", "since": "2024-12-28", "packs": 3, "authors": authors}).to_string())
        }
        _ => Reply::status(404),
    })
    .await;
    let events = events_csv(&["2026", "Mar 9-Jun 10,Cup 2026,2,,,,,,,,,"]);
    let server = sheet_server(events, index_csv(&[]), |config| {
        for (site, url) in [
            ("itgdb", &itgdb.url),
            ("arrowcloud", &arrowcloud.url),
            ("itgcontent", &itgcontent.url),
        ] {
            config.site_urls.insert(site, url.clone());
        }
    })
    .await;
    let ready = "arrowcloud_weekly_play_count == 14 && itgcontent_score == 10";
    server
        .until(|| async {
            let artists = json!({"filter": ready});
            let found = server.member().call("ListStepArtists", artists).await;
            found.is_ok_and(|found| found["totalSize"] == 1)
                && server.list("ListPublications", json!({})).await.len() == 3
                && !server
                    .list("ListEvents", json!({"filter": "publication_count == 2"}))
                    .await
                    .is_empty()
        })
        .await;
    server
}

#[tokio::test]
async fn step_artists_and_events_count_their_packs_and_sort_by_them() {
    let server = numbers_server().await;
    let artist = async |id: &str| {
        let request = json!({"path": format!("step-artists/{id}")});
        server
            .member()
            .call("GetStepArtist", request)
            .await
            .unwrap()
    };
    let ann = artist("ann").await;
    assert_eq!(ann["publicationCount"], 2, "{ann}");
    assert_eq!(ann["arrowcloudWeeklyPlayCount"], 14, "{ann}");
    // The most frequent first.
    assert_eq!(ann["tags"], json!(["technical", "stamina"]), "{ann}");
    assert_eq!(ann["latestPublishTime"], "2026-12-25T00:00:00Z", "{ann}");
    assert_eq!(ann["libraryPublicationCount"].as_i64().unwrap_or(0), 0);
    let bob = artist("bob").await;
    assert_eq!(bob["publicationCount"], 2, "{bob}");
    assert_eq!(bob["arrowcloudWeeklyPlayCount"], 5, "{bob}");
    let cleo = artist("cleo").await;
    assert_eq!(cleo["publicationCount"].as_i64().unwrap_or(0), 0, "{cleo}");
    // Not known is not zero.
    assert!(cleo.get("arrowcloudWeeklyPlayCount").is_none(), "{cleo}");
    assert!(cleo.get("latestPublishTime").is_none(), "{cleo}");

    let names = async |method: &str, request: Json| {
        result_names(&server.member().call(method, request).await.unwrap())
    };
    assert_eq!(bob["itgcontentScore"], 30.0, "{bob}");
    let ranked = "itgcontent_score != null";
    assert_eq!(
        names(
            "ListStepArtists",
            json!({"filter": ranked, "order_by": "-itgcontent_score"})
        )
        .await,
        ["Bob", "Cleo", "Ann"]
    );
    let played = json!({"filter": ranked, "order_by": "-arrowcloud_weekly_play_count"});
    assert_eq!(
        names("ListStepArtists", played).await,
        ["Ann", "Bob", "Cleo"]
    );
    let recent = json!({"filter": r#""stamina" in tags && latest_publish_time >= timestamp("2026-12-20T00:00:00Z")"#});
    assert_eq!(names("ListStepArtists", recent).await, ["Ann", "Bob"]);

    // The library changes, and no site is read for it.
    TestSong::new("One").write(&server.packs().join("Cup 2026 One"));
    server.refresh().await;
    assert_eq!(artist("ann").await["libraryPublicationCount"], 1);
    let owned = json!({"filter": "library_publication_count > 0"});
    assert_eq!(names("ListStepArtists", owned.clone()).await, ["Ann"]);
    let events = server.list("ListEvents", owned).await;
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0]["publicationCount"], 2, "{events:?}");
    assert_eq!(events[0]["libraryPublicationCount"], 1, "{events:?}");
    assert_eq!(events[0]["arrowcloudWeeklyPlayCount"], 14, "{events:?}");
    let sorted = server
        .list(
            "ListEvents",
            json!({"order_by": "-arrowcloud_weekly_play_count"}),
        )
        .await;
    assert_eq!(sorted[0]["path"], events[0]["path"], "{sorted:?}");
}

/// The spreadsheet repeats the name of a pack when nobody said who made it, but `ITGdb` names a person.
#[tokio::test]
async fn a_person_can_give_a_pack_their_own_name() {
    let row = itgdb_list_with(&itgdb_row(1, "Ann", "Ann", &[], 2));
    let itgdb = FakeSite::start_asked(crate::support::itgdb::handler(
        crate::support::itgdb::ItgdbData {
            newest: row.clone(),
            search: row,
            pages: Vec::new(),
        },
    ))
    .await;
    let index = index_csv(&["2026,Ann,2,Ann,1,", "2026,Loud Steps,2,Loud Steps,1,"]);
    let server = sheet_server(events_csv(&[]), index, |config| {
        config.site_urls.insert("itgdb", itgdb.url.clone());
    })
    .await;
    server
        .until(|| async { !server.list("ListPublications", json!({})).await.is_empty() })
        .await;
    server.until_read(&["sites/itg-packs", "sites/itgdb"]).await;
    let publication = &server.list("ListPublications", json!({})).await[0];
    assert_eq!(
        publication["stepArtists"],
        json!(["step-artists/ann"]),
        "{publication}"
    );
    let artists = server
        .member()
        .call("ListStepArtists", json!({}))
        .await
        .unwrap();
    assert_eq!(result_names(&artists), ["Ann"], "{artists}");
}

/// One pack of `ArrowCloud`, and the site that offers it.
fn one_played_pack(bucket_days: u64) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| {
        let pack = json!({"id": 402, "name": "Alpha Pack", "simfileCount": 2, "popularity": 6433.24, "difficulty": null,
            "popularityTrend": {"bucketDays": bucket_days, "plays": [4, 7], "players": [1, 3]}});
        match path {
            "/packs?page=1&limit=100&orderBy=popularity&orderDirection=desc" => {
                Reply::ok(json!({"data": [pack], "meta": {"hasNextPage": true}}).to_string())
            }
            "/packs?page=2&limit=100&orderBy=popularity&orderDirection=desc" => {
                Reply::ok(json!({"data": [], "meta": {"hasNextPage": false}}).to_string())
            }
            _ => Reply::status(404),
        }
    }
}

async fn alpha_site() -> FakeSite {
    FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Alpha Pack", 2, 1000, "null")]),
        ..SiteData::default()
    }))
    .await
}

/// The only pack, when both sites have said all of it. They answer in any order.
async fn counted_pack(server: &TestServer) -> Json {
    let counted = json!({"filter": "arrowcloud_popularity != null && publish_time != null"});
    wait_for_count(server, "ListPublications", counted.clone(), 1).await;
    server.list("ListPublications", counted).await.remove(0)
}

fn lists_asked(site: &FakeSite) -> usize {
    let paths = site.paths();
    let lists = paths.iter().filter(|path| path.starts_with("/packs?"));
    lists.count()
}

#[tokio::test]
async fn numbers_of_a_week_are_only_from_weeks_of_seven_days() {
    for (days, plays) in [(7, json!(7)), (30, Json::Null)] {
        let arrowcloud = FakeSite::start(one_played_pack(days)).await;
        let server = arrowcloud_server(&arrowcloud, &alpha_site().await).await;
        let pack = counted_pack(&server).await;
        assert_eq!(pack["arrowcloudPopularity"], 6433.24, "{pack}");
        assert_eq!(pack["arrowcloudWeeklyPlayCount"], plays, "{pack}");
        let has_weeks = pack.get("arrowcloudWeeklyPlayCounts").is_some();
        assert_eq!(has_weeks, days == 7, "{pack}");
    }
}

#[tokio::test]
async fn the_numbers_of_a_site_are_asked_once_and_stay_while_it_is_down() {
    let down = Arc::new(AtomicBool::new(false));
    let is_down = Arc::clone(&down);
    let fake = one_played_pack(7);
    let arrowcloud = FakeSite::start(move |path| {
        if is_down.load(Ordering::Relaxed) {
            Reply::status(503).header("Retry-After", "60")
        } else {
            fake(path)
        }
    })
    .await;
    let smo = alpha_site().await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    let before = counted_pack(&server).await;
    // One list with two pages.
    assert_eq!(lists_asked(&arrowcloud), 2, "{:?}", arrowcloud.paths());

    let (url, smo_url) = (arrowcloud.url.clone(), smo.url.clone());
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.site_urls.insert("arrowcloud", url);
            config.site_urls.insert("stepmania-online", smo_url);
        })
        .await;
    assert_eq!(counted_pack(&server).await, before);
    assert_eq!(lists_asked(&arrowcloud), 2, "{:?}", arrowcloud.paths());

    down.store(true, Ordering::Relaxed);
    let path = json!({"path": "sites/arrowcloud"});
    server.call("RefreshSite", path.clone()).await;
    server
        .until(|| async { server.call("GetSite", path.clone()).await["state"] == "SUSPENDED" })
        .await;
    let site = server.call("GetSite", path).await;
    assert_eq!(site["problems"][0]["reason"], "SITE_DOWN", "{site}");
    assert_eq!(counted_pack(&server).await, before);
    let answer = server.call("ListPublications", json!({})).await;
    let unreachable = answer["unreachable"].as_array().unwrap();
    assert!(unreachable.contains(&json!("sites/arrowcloud")), "{answer}");
}

#[tokio::test]
async fn a_site_with_numbers_that_is_off_is_not_asked_until_it_is_on() {
    let arrowcloud = FakeSite::start(one_played_pack(7)).await;
    let smo = alpha_site().await;
    let (url, smo_url) = (arrowcloud.url.clone(), smo.url.clone());
    let server = TestServer::start().await;
    let turn = |enabled: bool| json!({"path": "sites/arrowcloud", "site": {"enabled": enabled}, "update_mask": "enabled"});
    server
        .admin()
        .call("UpdateSite", turn(false))
        .await
        .unwrap();
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.site_urls.insert("arrowcloud", url);
            config.site_urls.insert("stepmania-online", smo_url);
        })
        .await;
    let alpha = json!({"filter": r#"display_name == "Alpha Pack""#});
    wait_for_count(&server, "ListPublications", alpha.clone(), 1).await;
    let pack = server.list("ListPublications", alpha).await.remove(0);
    assert!(pack.get("arrowcloudPopularity").is_none(), "{pack}");
    assert!(arrowcloud.requests().is_empty(), "{:?}", arrowcloud.paths());

    server.admin().call("UpdateSite", turn(true)).await.unwrap();
    assert_eq!(counted_pack(&server).await["arrowcloudWeeklyPlayCount"], 7);
}

#[tokio::test]
async fn a_list_of_step_artists_that_nobody_can_read_is_a_changed_site() {
    let itgcontent = FakeSite::start(|_| Reply::ok("not json")).await;
    let server = sheet_server(events_csv(&[]), index_csv(&[]), |config| {
        config
            .site_urls
            .insert("itgcontent", itgcontent.url.clone());
    })
    .await;
    let path = json!({"path": "sites/itgcontent"});
    server
        .until(|| async { server.call("GetSite", path.clone()).await["state"] == "FAILED" })
        .await;
    let site = server.call("GetSite", path).await;
    let reason = &site["problems"][0]["reason"];
    assert_eq!(reason, "SITE_CHANGED", "{site}");
    assert_eq!(itgcontent.paths(), ["/booster/authors.json"]);
}
