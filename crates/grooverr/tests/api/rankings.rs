//! Rankings from `ArrowCloud`, and their links to releases and the catalog.

use std::{fmt::Write as _, time::Duration};

use grooverr::server::{config::Config, start::start};
use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, config as test_config,
    site::{FakeSite, Reply},
    songs::TestSong,
};

const ARROWCLOUD: &str = "indexers/arrowcloud";
const RANKING: &str = "indexers/arrowcloud/rankings/popular-packs";
const WEEK: &str = "indexers/arrowcloud/rankings/popular-packs-week";
const SMO: &str = "indexers/stepmania-online";

fn numbers(last: u64) -> Vec<u64> {
    let mut values = vec![999; 12];
    values[11] = last;
    values
}

fn pack(
    id: u64,
    name: &str,
    count: i32,
    popularity: f64,
    updated: &str,
    trend: Option<(u64, u64)>,
) -> Json {
    let trend = trend.map_or(Json::Null, |(plays, players)| {
        json!({
            "bucketDays": 7,
            "endsAt": updated,
            "plays": numbers(plays),
            "players": numbers(players),
        })
    });
    json!({
        "id": id,
        "name": name,
        "simfileCount": count,
        "popularity": popularity,
        "popularityUpdatedAt": updated,
        "popularityTrend": trend,
    })
}

fn arrowcloud_body(page: u32) -> String {
    match page {
        1 => json!({
            "data": [
                pack(402, "Pack One", 2, 6433.24, "2026-12-29T06:00:15.230Z", Some((7, 3))),
                pack(86, "Beta Pack", 5, 90.5, "2026-12-29T05:00:00.000Z", Some((12, 4))),
            ],
            "meta": {"page": 1, "limit": 100, "total": 4, "totalPages": 2, "hasNextPage": true},
        })
        .to_string(),
        _ => json!({
            "data": [
                pack(42, "Quiet Pack", 9, 5.0, "2026-12-29T07:00:00.000Z", None),
                pack(77, "Fresh Pack", 1, 1.0, "2026-12-28T07:00:00.000Z", None),
            ],
            "meta": {"page": 2, "limit": 100, "total": 4, "totalPages": 2, "hasNextPage": false},
        })
        .to_string(),
    }
}

fn arrowcloud_reply(path: &str) -> Reply {
    if path.contains("page=2") {
        Reply::ok(arrowcloud_body(2))
    } else if path.contains("page=1") {
        Reply::ok(arrowcloud_body(1))
    } else {
        Reply::status(404)
    }
}

fn smo_catalog(rows: &[(u64, &str, i32)]) -> String {
    let mut text =
        String::from("ID, Pack Name, Song Count, Size, Sync, PackType, Substyle, Min Version\n");
    for (id, name, count) in rows {
        writeln!(
            text,
            "{id}, \"{name}\", {count}, 1000, null, pad, technical, Stepmania 5"
        )
        .unwrap();
    }
    text
}

fn zenius_listing(rows: &[(u64, &str)]) -> String {
    let mut options =
        String::from(r#"<html><body><select><option value="0">Select Simfile Category</option>"#);
    for (id, name) in rows {
        write!(options, r#"<option value="{id}">{name}</option>"#).unwrap();
    }
    options.push_str("</select></body></html>");
    options
}

fn smo_handler(catalog: String) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| match path {
        "/api/packs" => Reply::ok(catalog.clone()),
        path if path.starts_with("/api/packs/datatables") => Reply::ok(r#"{"data":[]}"#),
        path if path.starts_with("/api/search/") => Reply::ok(r#"{"results":[]}"#),
        _ => Reply::status(404),
    }
}

fn zenius_handler(listing: String) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| match path {
        "/simfiles.php?category=simfiles" => Reply::ok(listing.clone()),
        "/simfiles.php?category=latest-user" => {
            Reply::ok("<html><body><table></table></body></html>")
        }
        _ => Reply::status(404),
    }
}

async fn server_with(
    arrowcloud: &str,
    stepmania: &str,
    zenius: &str,
    adjust: impl FnOnce(&mut Config),
) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [
        ("arrowcloud", arrowcloud.to_owned()),
        ("stepmania-online", stepmania.to_owned()),
        ("zenius-i-vanisher", zenius.to_owned()),
    ]
    .into();
    adjust(&mut config);
    let running = start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn server_for(arrowcloud: &FakeSite) -> TestServer {
    let smo = FakeSite::start(smo_handler(smo_catalog(&[(9, "Other Pack", 1)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(90, "Other Pack")]))).await;
    server_with(&arrowcloud.url, &smo.url, &zenius.url, |_| {}).await
}

async fn default_server() -> (FakeSite, TestServer) {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let server = server_for(&arrowcloud).await;
    (arrowcloud, server)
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

fn unreachable(answer: &Json) -> Vec<String> {
    answer["unreachable"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|path| path.as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn both_rankings_list_the_arrowcloud_packs() {
    let (site, server) = default_server().await;
    let list = server
        .member()
        .call("ListRankings", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    assert_eq!(paths(&list), vec![RANKING, WEEK]);
    assert_eq!(list["totalSize"], 2);
    assert_eq!(unreachable(&list).len(), 0);
    let popular = results(&list)
        .into_iter()
        .find(|ranking| ranking["path"] == RANKING)
        .unwrap();
    assert_eq!(popular["displayName"], "Popular packs");
    assert_eq!(popular["entryType"], "PACK");
    assert_eq!(popular["entryCount"], 4);
    assert!(
        popular["description"]
            .as_str()
            .unwrap()
            .contains("popularity")
    );
    assert!(
        popular["updateTime"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-29T07:00:00")
    );
    assert!(
        popular["pageUrl"]
            .as_str()
            .unwrap()
            .starts_with("https://arrowcloud.dance/")
    );

    let week = results(&list)
        .into_iter()
        .find(|ranking| ranking["path"] == WEEK)
        .unwrap();
    assert_eq!(week["entryType"], "PACK");
    assert_eq!(week["entryCount"], 2);
    assert!(week["description"].as_str().unwrap().contains("7 days"));

    let entries = server
        .member()
        .call("ListRankingEntries", json!({"parent": RANKING}))
        .await
        .unwrap();
    assert_eq!(
        paths(&entries),
        vec![
            format!("{RANKING}/entries/402"),
            format!("{RANKING}/entries/86"),
            format!("{RANKING}/entries/42"),
            format!("{RANKING}/entries/77"),
        ]
    );
    let first = &results(&entries)[0];
    assert_eq!(first["displayName"], "Pack One");
    assert_eq!(first["type"], "PACK");
    assert_eq!(first["position"], 1);
    assert_eq!(first["score"], json!(6433.24));
    assert_eq!(first["songCount"], 2);
    assert!(first.get("playCount").is_none(), "{first}");

    let week_entries = server
        .member()
        .call("ListRankingEntries", json!({"parent": WEEK}))
        .await
        .unwrap();
    assert_eq!(
        paths(&week_entries),
        vec![format!("{WEEK}/entries/86"), format!("{WEEK}/entries/402"),]
    );
    let first = &results(&week_entries)[0];
    assert_eq!(first["position"], 1);
    assert_eq!(first["playCount"], 12);
    assert_eq!(first["playerCount"], 4);
    assert!(first.get("score").is_none(), "{first}");
    let second = &results(&week_entries)[1];
    assert_eq!(second["playCount"], 7);
    assert_eq!(second["playerCount"], 3);

    let asked = site.paths();
    assert_eq!(
        asked,
        vec![
            "/packs?page=1&limit=100&orderBy=popularity&orderDirection=desc",
            "/packs?page=2&limit=100&orderBy=popularity&orderDirection=desc",
        ]
    );
}

#[tokio::test]
async fn get_ranking_and_entry_return_the_same() {
    let (_site, server) = default_server().await;
    let got = server
        .member()
        .call("GetRanking", json!({"path": WEEK}))
        .await
        .unwrap();
    assert_eq!(got["entryCount"], 2);
    let entry = server
        .member()
        .call(
            "GetRankingEntry",
            json!({"path": format!("{RANKING}/entries/402")}),
        )
        .await
        .unwrap();
    assert_eq!(entry["displayName"], "Pack One");
    assert_eq!(entry["position"], 1);
    assert_eq!(entry["score"], json!(6433.24));
}

#[tokio::test]
async fn entries_link_to_the_catalog_now_and_after_a_new_pack() {
    let (site, server) = default_server().await;
    TestSong::new("One").write(&server.packs().join("Pack One"));
    TestSong::new("Two").write(&server.packs().join("Pack One"));
    server.refresh().await;
    let packs = server.list("ListPacks", json!({})).await;
    let pack_one = packs
        .iter()
        .find(|pack| pack["displayName"] == "Pack One")
        .unwrap()["path"]
        .as_str()
        .unwrap()
        .to_owned();

    let first = server
        .member()
        .call("ListRankingEntries", json!({"parent": RANKING}))
        .await
        .unwrap();
    let one = results(&first)
        .into_iter()
        .find(|entry| entry["displayName"] == "Pack One")
        .unwrap();
    assert_eq!(one["pack"], pack_one);
    let fresh = results(&first)
        .into_iter()
        .find(|entry| entry["displayName"] == "Fresh Pack")
        .unwrap();
    assert!(fresh.get("pack").is_none(), "{fresh}");
    let asked = site.requests().len();

    TestSong::new("One").write(&server.packs().join("Fresh Pack"));
    server.refresh().await;
    let fresh_pack = server
        .list("ListPacks", json!({}))
        .await
        .into_iter()
        .find(|pack| pack["displayName"] == "Fresh Pack")
        .unwrap()["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let second = server
        .member()
        .call("ListRankingEntries", json!({"parent": RANKING}))
        .await
        .unwrap();
    let fresh = results(&second)
        .into_iter()
        .find(|entry| entry["displayName"] == "Fresh Pack")
        .unwrap();
    assert_eq!(fresh["pack"], fresh_pack);
    assert_eq!(site.requests().len(), asked);
}

#[tokio::test]
async fn releases_come_from_both_sites() {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let smo = FakeSite::start(smo_handler(smo_catalog(&[(1, "Pack One", 2)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(10, "Pack One")]))).await;
    let server = server_with(&arrowcloud.url, &smo.url, &zenius.url, |_| {}).await;

    let answer = server
        .member()
        .call(
            "ListRankingEntries",
            json!({"parent": RANKING, "filter": "pack == null && size(releases) > 0"}),
        )
        .await
        .unwrap();
    assert_eq!(paths(&answer), vec![format!("{RANKING}/entries/402")]);
    assert_eq!(unreachable(&answer).len(), 0);
    assert_eq!(
        results(&answer)[0]["releases"],
        json!([
            "indexers/stepmania-online/releases/pack-1",
            "indexers/zenius-i-vanisher/releases/pack-10",
        ])
    );
}

#[tokio::test]
async fn filters_orders_and_pages_read_every_example() {
    let (_site, server) = default_server().await;
    let list = |filter: &str, order: &str, size: i32, token: &str| {
        let mut request = json!({
            "parent": "indexers/-",
            "filter": filter,
            "max_page_size": size,
        });
        if !order.is_empty() {
            request["order_by"] = json!(order);
        }
        if !token.is_empty() {
            request["page_token"] = json!(token);
        }
        request
    };
    let pack_rankings = server
        .member()
        .call("ListRankings", list(r#"entry_type == "PACK""#, "", 50, ""))
        .await
        .unwrap();
    assert_eq!(paths(&pack_rankings), vec![RANKING, WEEK]);
    let events = server
        .member()
        .call(
            "ListRankings",
            list(
                r#"start_time != null && (end_time == null || end_time > timestamp("2026-12-29T00:00:00Z"))"#,
                "",
                50,
                "",
            ),
        )
        .await
        .unwrap();
    assert_eq!(results(&events).len(), 0);
    let named = server
        .member()
        .call(
            "ListRankings",
            list(r#"display_name == "Popular packs""#, "", 50, ""),
        )
        .await
        .unwrap();
    assert_eq!(paths(&named), vec![RANKING]);
    let first = server
        .member()
        .call("ListRankings", list("", "display_name", 1, ""))
        .await
        .unwrap();
    assert_eq!(paths(&first), vec![RANKING]);
    let next = first["nextPageToken"].as_str().unwrap();
    let second = server
        .member()
        .call("ListRankings", list("", "display_name", 1, next))
        .await
        .unwrap();
    assert_eq!(paths(&second), vec![WEEK]);
}

#[tokio::test]
async fn entry_filters_orders_and_pages_read_every_example() {
    let (site, server) = default_server().await;
    let entries = |filter: &str, order: &str, size: i32, token: &str| {
        let mut request = json!({
            "parent": RANKING,
            "filter": filter,
            "max_page_size": size,
        });
        if !order.is_empty() {
            request["order_by"] = json!(order);
        }
        if !token.is_empty() {
            request["page_token"] = json!(token);
        }
        request
    };
    for (filter, expected) in [
        ("position <= 10", 4),
        ("position <= 1", 1),
        ("score >= 90", 2),
        ("play_count >= 7", 0),
        ("player_count >= 3", 0),
        ("song_count >= 5", 2),
        (r#"display_name.startsWith("Pack")"#, 1),
        (r#"display_name.contains("One")"#, 1),
        (r"unresolved_chart == null", 4),
        (r#"steps_type != "DANCE_SINGLE""#, 4),
        (r#"difficulty == "HARD""#, 0),
        (r"chart == null && song == null", 4),
        (r"size(releases) == 0", 4),
        (r"chart != null && level >= 9 && level <= 11", 0),
    ] {
        let answer = server
            .member()
            .call("ListRankingEntries", entries(filter, "", 50, ""))
            .await
            .unwrap();
        assert_eq!(results(&answer).len(), expected, "{filter}");
    }
    let ordered = server
        .member()
        .call("ListRankingEntries", entries("", "-score", 2, ""))
        .await
        .unwrap();
    assert_eq!(
        paths(&ordered),
        vec![
            format!("{RANKING}/entries/402"),
            format!("{RANKING}/entries/86"),
        ]
    );
    let passed = ordered["nextPageToken"].as_str().unwrap();
    let rest = server
        .member()
        .call("ListRankingEntries", entries("", "-score", 2, passed))
        .await
        .unwrap();
    assert_eq!(
        paths(&rest),
        vec![
            format!("{RANKING}/entries/42"),
            format!("{RANKING}/entries/77"),
        ]
    );
    assert_eq!(site.requests().len(), 2);
    let failure = server
        .member()
        .call("ListRankingEntries", entries("nope", "", 50, ""))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FILTER", "{failure}");
    assert_eq!(site.requests().len(), 2);
}

#[tokio::test]
async fn two_calls_ask_arrowcloud_once_and_pages_use_the_cache() {
    let arrowcloud =
        FakeSite::start(move |path| arrowcloud_reply(path).slow(4, Duration::from_millis(20)))
            .await;
    let server = server_for(&arrowcloud).await;
    let client = server.member().clone();
    let request = json!({"parent": "indexers/-", "max_page_size": 1});
    let (first, second) = tokio::join!(
        client.call("ListRankings", request.clone()),
        client.call("ListRankings", request.clone()),
    );
    let first = first.unwrap();
    let second = second.unwrap();
    assert_eq!(first["totalSize"], 2);
    assert_eq!(second["totalSize"], 2);
    let asked = arrowcloud.paths();
    assert_eq!(asked.len(), 2, "{asked:?}");
    let next = first["nextPageToken"].as_str().unwrap();
    let page = client
        .call(
            "ListRankings",
            json!({"parent": "indexers/-", "max_page_size": 1, "page_token": next}),
        )
        .await
        .unwrap();
    assert_eq!(paths(&page), vec![WEEK]);
    assert_eq!(arrowcloud.paths().len(), 2);
}

#[tokio::test]
async fn a_page_size_of_one_asks_arrowcloud_once() {
    let site = FakeSite::start(|path| {
        if path.contains("page=1") {
            Reply::ok(
                json!({
                    "data": [pack(402, "Pack One", 2, 6433.24, "2026-12-29T06:00:15.230Z", None)],
                    "meta": {"page": 1, "limit": 100, "total": 1, "totalPages": 1, "hasNextPage": false},
                })
                .to_string(),
            )
        } else {
            Reply::status(404)
        }
    })
    .await;
    let server = server_for(&site).await;
    let answer = server
        .member()
        .call(
            "ListRankings",
            json!({"parent": "indexers/-", "max_page_size": 1}),
        )
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 1);
    assert_eq!(answer["totalSize"], 2);
    let asked = site.paths();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(
        asked[0].starts_with("/packs?page=1&limit=100&orderBy=popularity&orderDirection=desc"),
        "{asked:?}"
    );
}

#[tokio::test]
async fn a_ranking_site_that_is_down_is_in_unreachable() {
    let arrowcloud = FakeSite::start(|_| Reply::status(503).header("Retry-After", "60")).await;
    let server = server_for(&arrowcloud).await;
    let list = server
        .member()
        .call("ListRankings", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    assert_eq!(results(&list).len(), 0);
    assert_eq!(list["totalSize"], 0);
    assert_eq!(unreachable(&list), vec![ARROWCLOUD.to_owned()]);
    let failure = server
        .member()
        .call("GetRanking", json!({"path": RANKING}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM", "{failure}");
    assert!(
        failure.json["details"]
            .as_array()
            .unwrap()
            .iter()
            .any(|detail| detail["debug"]["reason"] == "SITE_DOWN"),
        "{failure}"
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ARROWCLOUD}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "SUSPENDED", "{indexer}");
    assert_eq!(indexer["problems"][0]["reason"], "SITE_DOWN", "{indexer}");
}

#[tokio::test]
async fn a_release_site_that_is_down_keeps_the_entries() {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let smo = FakeSite::start(|_| Reply::status(503).header("Retry-After", "60")).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(10, "Pack One")]))).await;
    let server = server_with(&arrowcloud.url, &smo.url, &zenius.url, |_| {}).await;
    let answer = server
        .member()
        .call("ListRankingEntries", json!({"parent": RANKING}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 4);
    assert_eq!(unreachable(&answer), vec![SMO.to_owned()]);
    let one = results(&answer)
        .into_iter()
        .find(|entry| entry["displayName"] == "Pack One")
        .unwrap();
    assert_eq!(
        one["releases"],
        json!(["indexers/zenius-i-vanisher/releases/pack-10"])
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": SMO}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "SUSPENDED", "{indexer}");
    assert_eq!(indexer["problems"][0]["reason"], "SITE_DOWN", "{indexer}");
}

#[tokio::test]
async fn an_indexer_that_is_off_is_not_asked() {
    let (arrowcloud, server) = default_server().await;
    server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": ARROWCLOUD, "indexer": {"enabled": false}, "update_mask": "enabled"}),
        )
        .await
        .unwrap();
    let list = server
        .member()
        .call("ListRankings", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    assert_eq!(results(&list).len(), 0);
    assert_eq!(unreachable(&list).len(), 0);
    let missing = server
        .member()
        .call("ListRankingEntries", json!({"parent": RANKING}))
        .await
        .unwrap_err();
    assert_eq!(missing.reason, "NOT_FOUND", "{missing}");
    assert_eq!(arrowcloud.requests().len(), 0);
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ARROWCLOUD}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
}

#[tokio::test]
async fn a_site_without_rankings_is_not_asked_or_marked() {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let smo = FakeSite::start(smo_handler(smo_catalog(&[(9, "Other Pack", 1)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(90, "Other Pack")]))).await;
    let server = server_with(&arrowcloud.url, &smo.url, &zenius.url, |_| {}).await;
    let answer = server
        .member()
        .call("ListRankings", json!({"parent": SMO}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 0);
    assert!(smo.requests().is_empty(), "{:?}", smo.paths());
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": SMO}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
    assert!(indexer.get("problems").is_none(), "{indexer}");
}

#[tokio::test]
async fn list_releases_does_not_ask_arrowcloud() {
    let (arrowcloud, server) = default_server().await;
    server
        .member()
        .call("ListReleases", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    assert!(arrowcloud.requests().is_empty(), "{:?}", arrowcloud.paths());
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ARROWCLOUD}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
}
