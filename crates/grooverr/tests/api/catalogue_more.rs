//! More facts of the catalogue: `ArrowCloud` songs, `StepManiaOnline` levels, weekly plays and empty orders.

use std::time::Duration;

use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, config as test_config,
    etterna::{EtternaPack, etterna_site},
    site::{FakeSite, Reply},
    smo::{self, SiteData, SmoRow},
};

const ARROWCLOUD: &str = "sites/arrowcloud";

fn chart_answers(server: &TestServer) -> std::collections::HashMap<String, String> {
    let conn = rusqlite::Connection::open(server.folder().join("config/grooverr.db")).unwrap();
    let mut statement = conn
        .prepare("SELECT query, answer FROM site_answer WHERE source = ? AND query LIKE 'charts:%'")
        .unwrap();
    let rows = statement
        .query_map([ARROWCLOUD], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

fn arrowcloud_songs() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| {
        if path.starts_with("/packs?") {
            return Reply::ok(
                json!({
                    "data": [{
                        "id": 401,
                        "name": "Alpha Pack",
                        "simfileCount": 2,
                        "popularity": 100.0,
                        "popularityUpdatedAt": "2026-12-29T07:00:00.000Z",
                        "updatedAt": "2026-12-29T06:00:00.000Z",
                        "popularityTrend": {
                            "bucketDays": 7,
                            "plays": [1, 5],
                            "players": [1, 2]
                        },
                        "difficulty": null
                    }],
                    "meta": {"page": 1, "limit": 100, "total": 1, "totalPages": 1, "hasNextPage": false}
                })
                .to_string(),
            );
        }
        if path.starts_with("/pack/401/recent-plays?") {
            return Reply::ok(json!({"data": [], "meta": {"hasNextPage": false}}).to_string());
        }
        if path.starts_with("/simfiles?") {
            return Reply::ok(
                json!({
                    "data": [
                        {
                            "title": "Song One",
                            "artist": "Artist One",
                            "subtitle": "Never kept",
                            "charts": [
                                {
                                    "hash": "1111111111111111",
                                    "stepsType": "dance-single",
                                    "difficulty": "hard",
                                    "meter": 9,
                                    "notes": "Never kept"
                                },
                                {
                                    "hash": "2222222222222222",
                                    "stepsType": "dance-double",
                                    "difficulty": "challenge",
                                    "meter": 12
                                }
                            ],
                            "pack": {"id": 401, "name": "Alpha Pack"},
                            "banner": "never-kept.png"
                        },
                        {
                            "title": "Song Two",
                            "artist": "Artist Two",
                            "charts": [{
                                "hash": "3333333333333333",
                                "stepsType": "dance-single",
                                "difficulty": "easy",
                                "meter": 4
                            }]
                        }
                    ],
                    "meta": {"hasNextPage": false}
                })
                .to_string(),
            );
        }
        Reply::status(404)
    }
}

fn smo_pack() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Alpha Pack", 2, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Alpha Pack", 2, 1000, 2026, 12, 1)]),
        ..SiteData::default()
    })
}

async fn arrowcloud_server(arrowcloud: &FakeSite, smo_site: &FakeSite) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_delay = Duration::from_millis(1);
    config
        .site_urls
        .insert("arrowcloud", arrowcloud.url.clone());
    config
        .site_urls
        .insert("stepmania-online", smo_site.url.clone());
    TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of `ArrowCloud` songs")]
async fn arrowcloud_songs_are_kept_and_fill_the_publication() {
    let arrowcloud = FakeSite::start(arrowcloud_songs()).await;
    let smo = FakeSite::start(smo_pack()).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    server
        .until_read(&["sites/arrowcloud", "sites/stepmania-online"])
        .await;
    server
        .until(|| async {
            chart_answers(&server)
                .get("charts:401")
                .is_some_and(|answer| answer.contains("\"songs\""))
        })
        .await;
    let saved: Json = serde_json::from_str(&chart_answers(&server)["charts:401"]).unwrap();
    assert_eq!(
        saved,
        json!({
            "updatedAt": "2026-12-29T06:00:00.000Z",
            "songs": [
                {
                    "title": "Song One",
                    "artist": "Artist One",
                    "charts": [
                        {
                            "hash": "1111111111111111",
                            "stepsType": "DANCE_SINGLE",
                            "difficulty": "HARD",
                            "level": 9
                        },
                        {
                            "hash": "2222222222222222",
                            "stepsType": "DANCE_DOUBLE",
                            "difficulty": "CHALLENGE",
                            "level": 12
                        }
                    ]
                },
                {
                    "title": "Song Two",
                    "artist": "Artist Two",
                    "charts": [{
                        "hash": "3333333333333333",
                        "stepsType": "DANCE_SINGLE",
                        "difficulty": "EASY",
                        "level": 4
                    }]
                }
            ]
        })
    );

    let publication = "publications/alpha-pack";
    server
        .until(|| async {
            let got = server
                .member()
                .call("GetPublication", json!({"path": publication}))
                .await
                .unwrap();
            got["songsKnown"] == true
        })
        .await;
    let got = server
        .member()
        .call("GetPublication", json!({"path": publication}))
        .await
        .unwrap();
    assert_eq!(got["songsKnown"], true, "{got}");
    assert_eq!(
        got["levels"],
        json!([
            {"stepsType": "DANCE_SINGLE", "level": 4, "chartCount": 1},
            {"stepsType": "DANCE_SINGLE", "level": 9, "chartCount": 1},
            {"stepsType": "DANCE_DOUBLE", "level": 12, "chartCount": 1}
        ]),
        "{got}"
    );
    let mut types: Vec<String> = got["stepsTypes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kind| kind.as_str().unwrap().to_owned())
        .collect();
    types.sort();
    assert_eq!(types, ["DANCE_DOUBLE", "DANCE_SINGLE"], "{got}");

    let songs = server
        .member()
        .call("ListPublicationSongs", json!({"parent": publication}))
        .await
        .unwrap();
    let results = songs["results"].as_array().unwrap();
    assert_eq!(results.len(), 2, "{songs}");
    let one = results
        .iter()
        .find(|song| song["displayName"] == "Song One")
        .unwrap();
    assert_eq!(one["artist"], "Artist One", "{one}");
    assert_eq!(
        one["steps"],
        json!([
            {"stepsType": "DANCE_SINGLE", "difficulty": "HARD", "level": 9},
            {"stepsType": "DANCE_DOUBLE", "difficulty": "CHALLENGE", "level": 12}
        ]),
        "{one}"
    );
    assert_eq!(one["minLevel"], 9, "{one}");
    assert_eq!(one["maxLevel"], 12, "{one}");
    let two = results
        .iter()
        .find(|song| song["displayName"] == "Song Two")
        .unwrap();
    assert_eq!(two["minLevel"], 4, "{two}");
    assert_eq!(two["maxLevel"], 4, "{two}");
    let known = server
        .list("ListPublications", json!({"filter": "songs_known == true"}))
        .await;
    assert_eq!(known.len(), 1, "{known:?}");

    server
        .admin()
        .call(
            "UpdateSite",
            json!({
                "path": ARROWCLOUD,
                "site": {"enabled": false},
                "update_mask": "enabled"
            }),
        )
        .await
        .unwrap();
    server
        .until(|| async {
            server
                .member()
                .call("GetPublication", json!({"path": publication}))
                .await
                .unwrap()["songsKnown"]
                == false
        })
        .await;
    let songs = server
        .member()
        .call("ListPublicationSongs", json!({"parent": publication}))
        .await
        .unwrap();
    assert!(
        songs["results"].as_array().is_none_or(Vec::is_empty),
        "{songs}"
    );
}

#[tokio::test]
async fn an_old_chart_answer_is_read_again() {
    let arrowcloud = FakeSite::start(arrowcloud_songs()).await;
    let smo = FakeSite::start(smo_pack()).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    server
        .until(|| async {
            chart_answers(&server)
                .get("charts:401")
                .is_some_and(|answer| answer.contains("\"songs\""))
        })
        .await;
    let database = server.folder().join("config/grooverr.db");
    {
        let conn = rusqlite::Connection::open(&database).unwrap();
        conn.execute(
            "UPDATE site_answer SET answer = ? WHERE source = ? AND query = 'charts:401'",
            [
                r#"{"updatedAt":"2026-12-29T06:00:00.000Z","hashes":["1111111111111111"]}"#,
                ARROWCLOUD,
            ],
        )
        .unwrap();
    };
    let asked = arrowcloud
        .paths()
        .iter()
        .filter(|path| path.starts_with("/simfiles?"))
        .count();
    let url = arrowcloud.url.clone();
    let smo_url = smo.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.site_delay = Duration::from_millis(1);
            config.site_urls.insert("arrowcloud", url);
            config.site_urls.insert("stepmania-online", smo_url);
        })
        .await;
    server
        .until(|| async {
            arrowcloud
                .paths()
                .iter()
                .filter(|path| path.starts_with("/simfiles?"))
                .count()
                > asked
                && chart_answers(&server)
                    .get("charts:401")
                    .is_some_and(|answer| answer.contains("\"songs\""))
        })
        .await;
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of a pack page")]
async fn stepmaniaonline_pack_page_gives_song_ranges_and_pack_levels() {
    let rows = [
        SmoRow {
            id: 91,
            title: "First Song",
            artist: Some("Artist One"),
            length: "1:52",
            bpm: "150-190",
            credit: "Charter One",
            styles: "dance-single",
            meters: "3, 9",
        },
        SmoRow {
            id: 92,
            title: "Second Song",
            artist: None,
            length: "2:00",
            bpm: "131",
            credit: "",
            styles: "dance-single",
            meters: "4, 17",
        },
    ];
    let mut page = smo::smo_pack_page("Alpha Pack", &rows);
    page = page.replace(
        "</body></html>",
        r"<script>
new Chart(document.getElementById('difficultyChart').getContext('2d'), {
  type: 'bar',
  data: {
    labels: [3, 4, 17],
    datasets: [{
      label: 'Difficulty',
      data: [1, 2, 1],
    }]
  }
});
</script></body></html>",
    );
    let site = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Alpha Pack", 2, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Alpha Pack", 2, 1000, 2026, 12, 1)]),
        pages: vec![("/pack/1".to_owned(), page)],
        ..SiteData::default()
    }))
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_delay = Duration::from_millis(1);
    config
        .site_urls
        .insert("stepmania-online", site.url.clone());
    let server = TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await;
    let publication = "publications/alpha-pack";
    server
        .until(|| async {
            server
                .list("ListPublications", json!({}))
                .await
                .iter()
                .any(|pack| pack["displayName"] == "Alpha Pack")
        })
        .await;
    let answer = server
        .member()
        .call("ListPublicationSongs", json!({"parent": publication}))
        .await
        .unwrap();
    let results = answer["results"].as_array().unwrap();
    assert_eq!(results.len(), 2, "{answer}");
    let first = results
        .iter()
        .find(|song| song["displayName"] == "First Song")
        .unwrap();
    assert_eq!(first["minLevel"], 3, "{first}");
    assert_eq!(first["maxLevel"], 9, "{first}");
    let second = results
        .iter()
        .find(|song| song["displayName"] == "Second Song")
        .unwrap();
    assert_eq!(second["minLevel"], 4, "{second}");
    assert_eq!(second["maxLevel"], 17, "{second}");

    server
        .until(|| async {
            !server
                .list("ListPublications", json!({}))
                .await
                .first()
                .and_then(|pack| pack.get("levels"))
                .is_none_or(Json::is_null)
        })
        .await;
    let got = server
        .member()
        .call("GetPublication", json!({"path": publication}))
        .await
        .unwrap();
    assert_eq!(got["songsKnown"], true, "{got}");
    assert_eq!(
        got["levels"],
        json!([
            {"stepsType": "DANCE_SINGLE", "level": 3, "chartCount": 1},
            {"stepsType": "DANCE_SINGLE", "level": 4, "chartCount": 2},
            {"stepsType": "DANCE_SINGLE", "level": 17, "chartCount": 1}
        ]),
        "{got}"
    );
}

fn weekly_site() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| {
        if path.starts_with("/packs?") {
            let pack = |id: u64, name: &str, updated: &str, trend: Json| {
                let mut value = json!({
                    "id": id,
                    "name": name,
                    "simfileCount": 1,
                    "popularity": 100.0,
                    "popularityUpdatedAt": "2026-12-29T07:00:00.000Z",
                    "updatedAt": updated,
                    "difficulty": null
                });
                if !trend.is_null() {
                    value["popularityTrend"] = trend;
                }
                value
            };
            let trend = |plays: [u64; 2]| {
                json!({
                    "bucketDays": 7,
                    "plays": plays,
                    "players": [1, 2]
                })
            };
            let data = vec![
                pack(1, "Alpha Pack", "2026-12-29T01:00:00.000Z", trend([0, 5])),
                pack(2, "Beta Pack", "2026-12-29T02:00:00.000Z", trend([0, 9])),
                pack(3, "Gamma Pack", "2026-12-29T03:00:00.000Z", Json::Null),
                pack(4, "Delta Pack", "2026-12-29T04:00:00.000Z", Json::Null),
            ];
            return Reply::ok(
                json!({
                    "data": data,
                    "meta": {"page": 1, "limit": 100, "total": 4, "totalPages": 1, "hasNextPage": false}
                })
                .to_string(),
            );
        }
        if path.starts_with("/simfiles?") {
            let pack = path.split("packId=").nth(1).unwrap_or_default();
            let pack = pack.split('&').next().unwrap_or_default();
            let title = match pack {
                "4" => "Song".to_owned(),
                pack => format!("Song of {pack}"),
            };
            let song = |title: &str, hash: String| {
                json!({
                    "title": title,
                    "charts": [{
                        "hash": hash,
                        "stepsType": "dance-single",
                        "difficulty": "hard",
                        "meter": 9
                    }]
                })
            };
            let mut songs = vec![song(&title, format!("{pack:0>16}"))];
            if ["1", "2"].contains(&pack) {
                songs.push(song("In two packs", "f".repeat(16)));
            }
            return Reply::ok(json!({"data": songs, "meta": {"hasNextPage": false}}).to_string());
        }
        if let Some((pack, _)) = path
            .strip_prefix("/pack/")
            .and_then(|rest| rest.split_once("/recent-plays?"))
        {
            let play = |hash: &str| {
                json!({
                    "chart": {"hash": hash, "title": "Song", "meter": 9},
                    "user": {"id": "somebody"},
                    "createdAt": jiff::Timestamp::now().to_string()
                })
            };
            let own = if pack == "2" { 3 } else { 2 };
            let mut plays = vec![play(&format!("{pack:0>16}")); own];
            plays.extend(vec![play(&"f".repeat(16)); 4]);
            return Reply::ok(json!({"data": plays, "meta": {"hasNextPage": false}}).to_string());
        }
        Reply::status(404)
    }
}

fn four_packs() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    smo::handler(SiteData {
        pack_list: smo::pack_list(&[
            (1, "Alpha Pack", 1, 1000, "null"),
            (2, "Beta Pack", 1, 1000, "null"),
            (3, "Gamma Pack", 1, 1000, "null"),
            (4, "Delta Pack", 1, 1000, "null"),
        ]),
        details: smo::details(&[
            smo::detail_row(1, "Alpha Pack", 1, 1000, 2026, 12, 1),
            smo::detail_row(2, "Beta Pack", 1, 1000, 2026, 12, 3),
            smo::detail_row(3, "Gamma Pack", 1, 1000, 2026, 12, 4),
            smo::detail_row(4, "Delta Pack", 1, 1000, 2026, 12, 2),
        ]),
        ..SiteData::default()
    })
}

#[tokio::test]
async fn numbers_of_a_site_are_fields_with_their_orders() {
    let arrowcloud = FakeSite::start(weekly_site()).await;
    let smo = FakeSite::start(four_packs()).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    server
        .until_read(&["sites/arrowcloud", "sites/stepmania-online"])
        .await;
    server
        .until(|| async {
            // The time decides the order of packs with equal numbers, and comes later, with the details.
            let packs = server.list("ListPublications", json!({})).await;
            packs.len() == 4 && packs.iter().all(|pack| pack["publishTime"].is_string())
        })
        .await;
    let all = server.list("ListPublications", json!({})).await;
    let find = |name: &str| {
        all.iter()
            .find(|pack| pack["displayName"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(find("Alpha Pack")["arrowcloudWeeklyPlayCount"], 5);
    assert_eq!(find("Beta Pack")["arrowcloudWeeklyPlayCount"], 9);
    let beta = find("Beta Pack");
    assert_eq!(beta["arrowcloudPopularity"], 100.0, "{beta}");
    assert_eq!(beta["arrowcloudWeeklyPlayerCount"], 2, "{beta}");
    assert_eq!(beta["arrowcloudWeeklyPlayCounts"], json!([0, 9]), "{beta}");
    assert_eq!(
        beta["arrowcloudWeeklyPlayerCounts"],
        json!([1, 2]),
        "{beta}"
    );
    assert!(beta.get("etternaOnlinePlayCount").is_none(), "{beta}");
    assert!(
        find("Gamma Pack")
            .get("arrowcloudWeeklyPlayCount")
            .is_none()
    );
    assert!(
        find("Delta Pack")
            .get("arrowcloudWeeklyPlayCount")
            .is_none()
    );

    let names = |answer: &Json| {
        answer["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pack| pack["displayName"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let highest = server
        .member()
        .call(
            "ListPublications",
            json!({"order_by": "-arrowcloud_weekly_play_count"}),
        )
        .await
        .unwrap();
    assert_eq!(
        names(&highest),
        ["Beta Pack", "Alpha Pack", "Gamma Pack", "Delta Pack"],
        "{highest}"
    );
    let lowest = server
        .member()
        .call(
            "ListPublications",
            json!({"order_by": "arrowcloud_weekly_play_count"}),
        )
        .await
        .unwrap();
    assert_eq!(
        names(&lowest),
        ["Alpha Pack", "Beta Pack", "Gamma Pack", "Delta Pack"],
        "{lowest}"
    );

    // A site that is off takes only its own numbers away.
    server
        .admin()
        .call(
            "UpdateSite",
            json!({"path": "sites/arrowcloud", "site": {"enabled": false}, "update_mask": "enabled"}),
        )
        .await
        .unwrap();
    let counted = json!({"filter": "arrowcloud_popularity != null"});
    server
        .until(|| async {
            server
                .list("ListPublications", counted.clone())
                .await
                .is_empty()
        })
        .await;
    let rest = server.list("ListPublications", json!({})).await;
    assert_eq!(rest.len(), 4, "{rest:?}");
    assert!(rest.iter().all(|pack| pack["songCount"] == 1), "{rest:?}");
}

/// The requests for the songs and the plays of packs, in their order.
fn pack_requests(site: &FakeSite) -> Vec<String> {
    let of_a_pack = |path: &String| path.contains("packId=") || path.contains("/recent-plays");
    site.paths().into_iter().filter(of_a_pack).collect()
}

#[tokio::test]
async fn discovery_ac25_the_most_played_packs_are_counted_first_and_once_a_week() {
    let arrowcloud = FakeSite::start(weekly_site()).await;
    let smo = FakeSite::start(four_packs()).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    server
        .until(|| async { pack_requests(&arrowcloud).len() == 6 })
        .await;
    let asked = pack_requests(&arrowcloud);
    assert!(asked[0].contains("packId=2&"), "{asked:?}");
    // It asks for about as many plays as the pack had.
    assert_eq!(asked[1], "/pack/2/recent-plays?page=1&limit=11");
    assert!(asked[2].contains("packId=1&"), "{asked:?}");
    assert_eq!(asked[3], "/pack/1/recent-plays?page=1&limit=10");
    // Nobody played the others.
    assert!(asked[4].contains("packId=3&"), "{asked:?}");
    assert!(asked[5].contains("packId=4&"), "{asked:?}");
    server
        .until(|| async { chart_answers(&server).len() == 4 })
        .await;

    let age = |days: i64| {
        let conn = rusqlite::Connection::open(server.folder().join("config/grooverr.db")).unwrap();
        let time = jiff::Timestamp::now()
            .checked_sub(jiff::SignedDuration::from_hours(24 * days))
            .unwrap();
        let changed = conn.execute(
            "UPDATE site_answer SET read_time = ? WHERE query = 'plays:1' OR (query = 'plays:2' AND ?)",
            rusqlite::params![format!("{time:.3}"), days < 7],
        );
        changed.unwrap()
    };
    // Both are six days old, and then one is eight days old.
    assert_eq!(age(6), 2);
    assert_eq!(age(8), 1);
    let (url, smo_url) = (arrowcloud.url.clone(), smo.url.clone());
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.site_delay = Duration::from_millis(1);
            config.site_urls.insert("arrowcloud", url);
            config.site_urls.insert("stepmania-online", smo_url);
        })
        .await;
    server
        .until(|| async { pack_requests(&arrowcloud).len() > 6 })
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let asked = pack_requests(&arrowcloud);
    assert_eq!(asked[6..], ["/pack/1/recent-plays?page=1&limit=10"]);
}

#[tokio::test]
async fn plays_on_etterna_online_come_from_its_list_of_all_packs() {
    let pack = |id, name: &str, play_count| EtternaPack {
        id,
        name: name.to_owned(),
        file_name: format!("{id}.zip"),
        song_count: 1,
        play_count,
        size: "2.00 MB".to_owned(),
        songs: Vec::new(),
    };
    let packs = vec![pack(7, "Alpha Pack", 10), pack(8, "Beta Pack", 25)];
    let etterna = etterna_site(packs, Vec::new()).await;
    let url = etterna.url.clone();
    let server = TestServer::start()
        .await
        .started_again_with(move |config| {
            config.catalogue = true;
            config.site_delay = Duration::from_millis(1);
            config.site_urls.insert("etterna-online", url);
        })
        .await;
    let played = json!({"filter": "etterna_online_play_count > 0", "order_by": "-etterna_online_play_count"});
    server
        .until(|| async { server.list("ListPublications", played.clone()).await.len() == 2 })
        .await;
    let list = server.list("ListPublications", played).await;
    let of = |pack: &Json| {
        (
            pack["displayName"].clone(),
            pack["etternaOnlinePlayCount"].clone(),
        )
    };
    let expected = [("Beta Pack", 25), ("Alpha Pack", 10)];
    assert_eq!(
        list.iter().map(of).collect::<Vec<_>>(),
        expected.map(|(name, plays)| (json!(name), json!(plays)))
    );
}

#[tokio::test]
async fn an_older_database_asks_for_the_list_and_not_again_for_charts_and_plays() {
    let arrowcloud = FakeSite::start(weekly_site()).await;
    let smo = FakeSite::start(four_packs()).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    server
        .until(|| async { chart_answers(&server).len() == 4 })
        .await;
    server
        .until(|| async { pack_requests(&arrowcloud).len() == 6 })
        .await;
    let conn = rusqlite::Connection::open(server.folder().join("config/grooverr.db")).unwrap();
    // An older version saved the list of this site under another name and in another form.
    let changed = conn.execute(
        "UPDATE site_answer SET query = 'rankings', answer = '[]'
            WHERE source = 'sites/arrowcloud' AND query = 'all-packs'",
        [],
    );
    assert_eq!(changed.unwrap(), 1);
    drop(conn);
    let asked = arrowcloud.paths().len();
    let (url, smo_url) = (arrowcloud.url.clone(), smo.url.clone());
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.site_delay = Duration::from_millis(1);
            config.site_urls.insert("arrowcloud", url);
            config.site_urls.insert("stepmania-online", smo_url);
        })
        .await;
    server
        .until(|| async {
            let counted = json!({"filter": "arrowcloud_weekly_play_count > 0"});
            server.list("ListPublications", counted).await.len() == 2
        })
        .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let paths = arrowcloud.paths();
    assert_eq!(paths[asked..].len(), 1, "{:?}", &paths[asked..]);
    assert!(paths[asked].starts_with("/packs?"), "{paths:?}");
}

#[tokio::test]
async fn discovery_ac26_songs_have_their_own_plays_and_one_in_two_packs_can_show_once() {
    let arrowcloud = FakeSite::start(weekly_site()).await;
    let smo = FakeSite::start(four_packs()).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    let list = async |filter: &str| {
        let request = json!({"parent": "publications/-", "order_by": "-arrowcloud_weekly_play_count", "filter": filter});
        server.list("ListPublicationSongs", request).await
    };
    server
        .until(|| async {
            let songs = list("arrowcloud_weekly_play_count > 0").await;
            songs.len() == 4
                && list("other_publications.size() == 1").await.len() == 2
                && list("!repeat").await.len() == 5
        })
        .await;
    let plays = |songs: &[Json]| {
        let of = |song: &Json| {
            let name = song["displayName"].as_str().unwrap().to_owned();
            (name, song["arrowcloudWeeklyPlayCount"].as_i64())
        };
        songs.iter().map(of).collect::<Vec<_>>()
    };
    let expected = |name: &str, plays| (name.to_owned(), plays);
    let once = list("!repeat").await;
    let counted = [
        expected("In two packs", Some(4)),
        expected("Song of 2", Some(3)),
        expected("Song of 1", Some(2)),
    ];
    assert_eq!(plays(&once)[..3], counted);
    // Their packs were not counted, which is not the same as no plays.
    assert_eq!(once.len(), 5);
    assert!(plays(&once)[3..].iter().all(|(_, plays)| plays.is_none()));
    let first = once[0]["path"].as_str().unwrap();
    assert!(first.starts_with("publications/beta-pack/"), "{first}");
    assert_eq!(
        once[0]["otherPublications"],
        json!(["publications/alpha-pack"])
    );
    let repeats = list("repeat").await;
    assert_eq!(repeats.len(), 1);
    assert_eq!(
        repeats[0]["otherPublications"],
        json!(["publications/beta-pack"])
    );
    assert_eq!(repeats[0]["arrowcloudWeeklyPlayCount"], 4);
}

#[tokio::test]
async fn songs_have_the_same_order_each_time_and_an_exact_title_is_first() {
    let arrowcloud = FakeSite::start(weekly_site()).await;
    let smo = FakeSite::start(four_packs()).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    let list = async |filter: &str| {
        let request = json!({"parent": "publications/-", "filter": filter});
        let answer = server.member().call("ListPublicationSongs", request).await;
        let answer = answer.unwrap();
        let songs = answer["results"].as_array().cloned().unwrap_or_default();
        songs
            .iter()
            .map(|song| song["displayName"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    server
        .until(|| async { list("max_level == 9").await.len() == 6 })
        .await;
    let first = list("max_level == 9").await;
    for _ in 0..10 {
        assert_eq!(list("max_level == 9").await, first);
    }
    assert_eq!(list(r#"search("song")"#).await[0], "Song");
}

#[tokio::test]
async fn exact_levels_win_over_a_pack_page_range() {
    let arrowcloud = FakeSite::start(arrowcloud_songs()).await;
    let rows = [SmoRow {
        id: 91,
        title: "Song One",
        artist: Some("Artist One"),
        length: "1:52",
        bpm: "150",
        credit: "",
        styles: "dance-single",
        meters: "1, 3",
    }];
    let site = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Alpha Pack", 2, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Alpha Pack", 2, 1000, 2026, 12, 1)]),
        pages: vec![(
            "/pack/1".to_owned(),
            smo::smo_pack_page("Alpha Pack", &rows),
        )],
        ..SiteData::default()
    }))
    .await;
    let server = arrowcloud_server(&arrowcloud, &site).await;
    let publication = "publications/alpha-pack";
    // The lists first, and then the songs of each pack.
    server
        .until_read(&["sites/arrowcloud", "sites/stepmania-online"])
        .await;
    server
        .until(|| async {
            let pack = json!({"path": publication});
            server.call("GetPublication", pack).await["songsKnown"] == true
        })
        .await;
    let songs = server
        .member()
        .call("ListPublicationSongs", json!({"parent": publication}))
        .await
        .unwrap();
    assert_eq!(songs["results"].as_array().unwrap().len(), 2, "{songs}");
    let one = songs["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|song| song["displayName"] == "Song One")
        .unwrap();
    assert_eq!(one["minLevel"], 9, "{one}");
    assert_eq!(one["maxLevel"], 12, "{one}");
}

#[tokio::test]
async fn a_strange_or_multitype_diagram_gives_no_levels_and_no_error() {
    let rows = [SmoRow {
        id: 91,
        title: "Song",
        artist: Some("Artist"),
        length: "1:00",
        bpm: "120",
        credit: "",
        styles: "dance-single, dance-double",
        meters: "1, 9",
    }];
    let page = format!(
        "{}{}",
        smo::smo_pack_page("Alpha Pack", &rows),
        r"<script>
new Chart(ctx, { data: { labels: [1, 9], datasets: [{ data: [2, 2] }] } });
</script>"
    );
    let site = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Alpha Pack", 1, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Alpha Pack", 1, 1000, 2026, 12, 1)]),
        pages: vec![("/pack/1".to_owned(), page)],
        ..SiteData::default()
    }))
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_delay = Duration::from_millis(1);
    config
        .site_urls
        .insert("stepmania-online", site.url.clone());
    let server = TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await;
    let publication = "publications/alpha-pack";
    server
        .until(|| async { server.list("ListPublications", json!({})).await.len() == 1 })
        .await;
    let songs = server
        .member()
        .call("ListPublicationSongs", json!({"parent": publication}))
        .await
        .unwrap();
    assert_eq!(songs["results"].as_array().unwrap().len(), 1, "{songs}");
    server
        .until(|| async {
            server
                .member()
                .call("GetPublication", json!({"path": publication}))
                .await
                .unwrap()["songsKnown"]
                == true
        })
        .await;
    let got = server
        .member()
        .call("GetPublication", json!({"path": publication}))
        .await
        .unwrap();
    assert_eq!(got["songsKnown"], true, "{got}");
    assert!(got.get("levels").is_none(), "{got}");
}

const EVENTS_HEADER: &str = "Date,Pack,Songs,Organizer,Location,Minmax lvl (target),Minmax lvl (total),BPM,Difficulties,Comments,Type,Type";
const INDEX_HEADER: &str = "Date,Pack name,Songcount,Stepartist(s),Target block,Content Type";

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of song filters")]
async fn song_lists_filter_by_event_tag_and_publication_without_asking_sites() {
    let smo_rows = [
        SmoRow {
            id: 91,
            title: "Alpha One",
            artist: Some("Artist"),
            length: "1:00",
            bpm: "120",
            credit: "",
            styles: "dance-single",
            meters: "1, 2",
        },
        SmoRow {
            id: 92,
            title: "Alpha Two",
            artist: Some("Artist"),
            length: "1:00",
            bpm: "120",
            credit: "",
            styles: "dance-single",
            meters: "1, 2",
        },
    ];
    let beta_rows = [SmoRow {
        id: 93,
        title: "Beta One",
        artist: Some("Artist"),
        length: "1:00",
        bpm: "120",
        credit: "",
        styles: "dance-single",
        meters: "1, 2",
    }];
    let smo = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[
            (1, "ITL Online 2026 Alpha", 2, 1000, "null"),
            (2, "Other Beta", 1, 1000, "null"),
            (3, "ITL Online 2026 Gamma", 1, 1000, "null"),
        ]),
        details: smo::details(&[
            smo::detail_row(1, "ITL Online 2026 Alpha", 2, 1000, 2026, 12, 1),
            smo::detail_row(2, "Other Beta", 1, 1000, 2026, 12, 2),
            smo::detail_row(3, "ITL Online 2026 Gamma", 1, 1000, 2026, 12, 3),
        ]),
        pages: vec![
            (
                "/pack/1".to_owned(),
                smo::smo_pack_page("ITL Online 2026 Alpha", &smo_rows),
            ),
            (
                "/pack/2".to_owned(),
                smo::smo_pack_page("Other Beta", &beta_rows),
            ),
        ],
        ..SiteData::default()
    }))
    .await;
    let events = format!("{EVENTS_HEADER}\n2026\nMar 9-Jun 10,ITL Online 2026,1,,,,,,,,,\n");
    let index = format!(
        "{INDEX_HEADER}\n2026,ITL Online 2026 Alpha,2,Alice,1,Technical/Stamina\n2026,Other Beta,1,Bob,1,Speed\n"
    );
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
    config.site_delay = Duration::from_millis(1);
    config.site_urls.insert("stepmania-online", smo.url.clone());
    config.site_urls.insert("itg-packs", sheet.url.clone());
    let server = TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await;
    server
        .until(|| async { server.list("ListPublications", json!({})).await.len() == 3 })
        .await;
    server
        .until(|| async {
            server
                .list("ListPublications", json!({}))
                .await
                .iter()
                .filter(|pack| pack.get("tags").is_some())
                .count()
                == 2
        })
        .await;
    for name in ["ITL Online 2026 Alpha", "Other Beta"] {
        let path = server
            .list("ListPublications", json!({}))
            .await
            .into_iter()
            .find(|pack| pack["displayName"] == name)
            .unwrap()["path"]
            .as_str()
            .unwrap()
            .to_owned();
        server
            .member()
            .call("ListPublicationSongs", json!({"parent": path}))
            .await
            .unwrap();
    }
    server
        .until(|| async {
            let publications = server.list("ListPublications", json!({})).await;
            let alpha = publications
                .iter()
                .find(|pack| pack["displayName"] == "ITL Online 2026 Alpha")
                .unwrap();
            let gamma = publications
                .iter()
                .find(|pack| pack["displayName"] == "ITL Online 2026 Gamma")
                .unwrap();
            alpha["songsKnown"] == true && gamma["songsKnown"] == false
        })
        .await;
    let asked_smo = smo.requests().len();
    let asked_sheet = sheet.requests().len();
    let names = |answer: &Json| {
        answer["results"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|song| song["displayName"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    for (filter, expected) in [
        (
            r#"event == "events/itl-online-2026""#,
            vec!["Alpha One", "Alpha Two"],
        ),
        (r#""technical" in tags"#, vec!["Alpha One", "Alpha Two"]),
        (
            r#"publication == "publications/itl-online-2026-alpha""#,
            vec!["Alpha One", "Alpha Two"],
        ),
        (
            r#"publication == "publications/other-beta""#,
            vec!["Beta One"],
        ),
    ] {
        let answer = server
            .member()
            .call(
                "ListPublicationSongs",
                json!({"parent": "publications/-", "filter": filter}),
            )
            .await
            .unwrap();
        let mut got = names(&answer);
        got.sort_unstable();
        let mut expected = expected;
        expected.sort_unstable();
        assert_eq!(got, expected, "{filter}: {answer}");
    }
    assert_eq!(smo.requests().len(), asked_smo, "{:?}", smo.paths());
    assert_eq!(sheet.requests().len(), asked_sheet);
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of previews")]
async fn a_preview_comes_from_the_first_site_that_works() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    let blocked = Arc::new(AtomicBool::new(false));
    let control = Arc::clone(&blocked);
    let smo_data = smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Alpha Pack", 1, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Alpha Pack", 1, 1000, 2026, 12, 1)]),
        pages: vec![(
            "/pack/1".to_owned(),
            smo::smo_pack_page(
                "Alpha Pack",
                &[SmoRow {
                    id: 91,
                    title: "Song One",
                    artist: Some("Artist One"),
                    length: "1:00",
                    bpm: "120",
                    credit: "",
                    styles: "dance-single",
                    meters: "1, 2",
                }],
            ),
        )],
        ..SiteData::default()
    });
    let smo = FakeSite::start(move |path| {
        if control.load(Ordering::Relaxed) {
            Reply::status(403)
        } else {
            smo_data(path)
        }
    })
    .await;
    let etterna = etterna_site(
        vec![EtternaPack {
            id: 7,
            name: "Alpha Pack".to_owned(),
            file_name: "Alpha Pack.zip".to_owned(),
            song_count: 1,
            play_count: 10,
            size: "2.00 MB".to_owned(),
            songs: vec![json!({
                "id": 40, "name": "Song One", "artist": "Artist One",
                "packs": [{"id": 7, "name": "Alpha Pack"}]
            })],
        }],
        Vec::new(),
    )
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.site_delay = Duration::from_millis(1);
    config.site_urls.insert("stepmania-online", smo.url.clone());
    config
        .site_urls
        .insert("etterna-online", etterna.url.clone());
    let server = TestServer::with(
        grooverr::server::start::start(config).await.unwrap(),
        folder,
    )
    .await;
    server
        .until_read(&["sites/etterna-online", "sites/stepmania-online"])
        .await;
    let stepmania = "sites/stepmania-online";
    let first = json!({"path": stepmania, "site": {"priority": 1}, "update_mask": "priority"});
    server.admin().call("UpdateSite", first).await.unwrap();
    let publication = "publications/alpha-pack";
    server
        .until(|| async {
            server
                .list("ListPublications", json!({}))
                .await
                .iter()
                .any(|pack| pack["displayName"] == "Alpha Pack")
        })
        .await;
    let songs = server
        .member()
        .call("ListPublicationSongs", json!({"parent": publication}))
        .await
        .unwrap();
    let song = songs["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|song| song["displayName"] == "Song One")
        .unwrap()
        .clone();
    assert_eq!(
        song["releasePreview"], "sites/stepmania-online/releases/song-91/preview",
        "{song}"
    );

    blocked.store(true, Ordering::Relaxed);
    server
        .call("RefreshSite", json!({"path": "sites/stepmania-online"}))
        .await;
    server
        .until(|| async {
            server
                .call("GetSite", json!({"path": "sites/stepmania-online"}))
                .await["state"]
                == "SUSPENDED"
        })
        .await;
    let songs = server
        .member()
        .call("ListPublicationSongs", json!({"parent": publication}))
        .await
        .unwrap();
    let song = songs["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|song| song["displayName"] == "Song One")
        .unwrap();
    assert_eq!(
        song["releasePreview"], "sites/etterna-online/releases/song-7-40/preview",
        "{song}"
    );
}

#[tokio::test]
async fn empty_order_by_is_the_same_as_none_in_each_list() {
    let arrowcloud = FakeSite::start(arrowcloud_songs()).await;
    let smo = FakeSite::start(smo_pack()).await;
    let server = arrowcloud_server(&arrowcloud, &smo).await;
    server
        .until(|| async { !server.list("ListPublications", json!({})).await.is_empty() })
        .await;
    let cases = [
        ("ListPacks", json!({})),
        ("ListSongs", json!({"parent": "packs/-"})),
        ("ListCharts", json!({})),
        ("ListReleases", json!({"parent": "sites/-"})),
        ("ListPlays", json!({"parent": "players/-"})),
        ("ListEvents", json!({})),
        ("ListStepArtists", json!({})),
        ("ListPublications", json!({})),
        ("ListPublicationSongs", json!({"parent": "publications/-"})),
    ];
    for (method, request) in cases {
        let none = server
            .member()
            .call(method, request.clone())
            .await
            .unwrap_or_else(|failure| panic!("{method}: {failure}"));
        let mut empty_request = request.clone();
        empty_request["order_by"] = json!("");
        let empty = server
            .member()
            .call(method, empty_request)
            .await
            .unwrap_or_else(|failure| panic!("{method}: {failure}"));
        assert_eq!(empty, none, "{method}");
    }
}

#[tokio::test]
#[ignore = "measure with 11,000 packs and 15,000 songs"]
#[expect(clippy::too_many_lines, reason = "one measurement of both lists")]
async fn measure_large_catalogue_lists() {
    use std::collections::HashMap;
    use std::time::Instant;

    let server = TestServer::start().await;
    let packs = (0..300_u64)
        .map(|pack| {
            let id = pack + 1;
            let name = format!("Pack {id:04}");
            json!({"id": id.to_string(), "publication": {"displayName": name}})
        })
        .collect::<Vec<_>>();
    let list = json!({"releases": [], "packs": packs});
    let mut charts = HashMap::new();
    let mut hash = 1_u64;
    for pack in 1..=300_u64 {
        let songs = (1..=50_u64)
            .map(|song| {
                let charts = [json!({
                    "hash": format!("{hash:016x}"),
                    "stepsType": "DANCE_SINGLE",
                    "difficulty": "HARD",
                    "level": 9
                })];
                hash += 1;
                json!({
                    "title": format!("Song {pack:04}-{song:02}"),
                    "artist": "Artist",
                    "charts": charts
                })
            })
            .collect::<Vec<_>>();
        charts.insert(
            format!("charts:{pack}"),
            json!({
                "updatedAt": "2026-12-29T07:00:00.000Z",
                "songs": songs
            })
            .to_string(),
        );
    }
    let now = grooverr::server::time::now();
    let app = &server.running.app;
    app.db
        .write(&grooverr::server::caller::Caller::server(), move |tx, _| {
            tx.execute("UPDATE site SET enabled = (path = 'sites/arrowcloud')", [])?;
            tx.execute(
                "INSERT OR REPLACE INTO site_answer (source, query, answer, read_time)
                        VALUES ('sites/arrowcloud', 'all-packs', ?, ?)",
                [list.to_string(), now.clone()],
            )?;
            for (query, answer) in charts {
                tx.execute(
                    "INSERT OR REPLACE INTO site_answer (source, query, answer, read_time)
                            VALUES ('sites/arrowcloud', ?, ?, ?)",
                    rusqlite::params![query, answer, now],
                )?;
            }
            for (path, name, slug) in [
                ("events/dance", "Dance", "dance"),
                ("events/other", "Other", "other"),
            ] {
                let value = json!({"path": path, "displayName": name});
                tx.execute(
                    "INSERT OR REPLACE INTO event (path, value, search, slug, ongoing)
                            VALUES (?, ?, ?, ?, 0)",
                    rusqlite::params![path, value.to_string(), name.to_lowercase(), slug],
                )?;
            }
            let mut insert = tx.prepare(
                "INSERT INTO publication (path, value, search, slug, sites, site_packs)
                        VALUES (?, ?, ?, ?, '[\"sites/arrowcloud\"]', ?)",
            )?;
            for id in 1..=11_000_u64 {
                let name = format!("Pack {id:04}");
                let slug = name.to_lowercase().replace(' ', "-");
                let search = name.to_lowercase();
                let path = format!("publications/{slug}");
                let value = json!({
                    "path": path,
                    "displayName": name,
                    "releases": [format!("sites/stepmania-online/releases/pack-{id}")],
                    "songCount": 50,
                    "publishTime": "2026-12-29T07:00:00Z",
                    "event": if id % 2 == 0 { "events/dance" } else { "events/other" },
                    "stepsTypes": ["DANCE_SINGLE"],
                    "levels": [{"stepsType": "DANCE_SINGLE", "level": 9, "chartCount": 50}],
                    "songsKnown": id <= 300
                });
                let site_packs = json!([["sites/arrowcloud", id.to_string()]]).to_string();
                insert.execute(rusqlite::params![
                    path,
                    value.to_string(),
                    search,
                    slug,
                    site_packs
                ])?;
            }
            Ok(())
        })
        .await
        .unwrap();

    let measure = |request: Json| {
        let client = server.member().clone();
        async move {
            let mut times = Vec::new();
            for _ in 0..11 {
                let started = Instant::now();
                let answer = client
                    .call("ListPublications", request.clone())
                    .await
                    .unwrap();
                assert_eq!(answer["totalSize"], 11_000);
                times.push(started.elapsed());
            }
            times[1..].to_vec()
        }
    };
    let mut times = measure(json!({})).await;
    times.sort();
    let pubs = times[times.len() / 2];

    let songs = |filter: Option<&'static str>, total: i32| {
        let client = server.member().clone();
        async move {
            let mut request = json!({"parent": "publications/-", "max_page_size": 50});
            if let Some(filter) = filter {
                request["filter"] = json!(filter);
            }
            let mut times = Vec::new();
            for _ in 0..11 {
                let started = Instant::now();
                let answer = client
                    .call("ListPublicationSongs", request.clone())
                    .await
                    .unwrap();
                assert_eq!(answer["totalSize"], total);
                times.push(started.elapsed());
            }
            times[1..].to_vec()
        }
    };
    let mut none_times = songs(None, 15_000).await;
    let mut event_times = songs(Some(r#"event == "events/dance""#), 7_500).await;
    let mut level_times = songs(Some("min_level <= 11 && max_level >= 9"), 15_000).await;
    for list in [&mut none_times, &mut event_times, &mut level_times] {
        list.sort();
    }
    let none = none_times[none_times.len() / 2];
    let event = event_times[event_times.len() / 2];
    let level = level_times[level_times.len() / 2];
    eprintln!("ListPublications median: {pubs:?}");
    eprintln!("ListPublicationSongs no filter median: {none:?}");
    eprintln!("ListPublicationSongs event median: {event:?}");
    eprintln!("ListPublicationSongs level median: {level:?}");
    assert!(pubs.as_millis() < 200, "{pubs:?}");
    assert!(none.as_millis() < 120, "{none:?}");
    assert!(event.as_millis() < 120, "{event:?}");
    assert!(level.as_millis() < 120, "{level:?}");
}
