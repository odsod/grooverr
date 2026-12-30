//! Rankings from `ArrowCloud`, and their links to releases and the library.

use std::{
    fmt::Write as _,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use grooverr::server::{config::Config, start::start};
use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, config as test_config,
    etterna::{EtternaPack, etterna_site},
    files::{download_release, release_preview},
    site::{FakeSite, Reply},
    smo::{pack_ranges, smo_pack_site},
    songs::TestSong,
};

const ARROWCLOUD: &str = "indexers/arrowcloud";
const RANKING: &str = "indexers/arrowcloud/rankings/popular-packs";
const WEEK: &str = "indexers/arrowcloud/rankings/popular-packs-week";
const SMO: &str = "indexers/stepmania-online";
const ZENIUS: &str = "indexers/zenius-i-vanisher";
const ZIV_TOP_OFFICIAL: &str = "indexers/zenius-i-vanisher/rankings/top-official";
const ZIV_TOP_USER: &str = "indexers/zenius-i-vanisher/rankings/top-user";
const ITGCONTENT: &str = "indexers/itgcontent";
const ETTERNA: &str = "indexers/etterna-online";
const ETTERNA_POPULAR: &str = "indexers/etterna-online/rankings/popular-packs";
const ITG_ARTISTS: &str = "indexers/itgcontent/rankings/step-artists";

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

fn smo_pack_list(rows: &[(u64, &str, i32)]) -> String {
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

fn smo_handler(pack_list: String) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| match path {
        "/api/packs" => Reply::ok(pack_list.clone()),
        path if path.starts_with("/api/packs/datatables") => Reply::ok(r#"{"data":[]}"#),
        path if path.starts_with("/api/search/") => Reply::ok(r#"{"results":[]}"#),
        _ => Reply::status(404),
    }
}

fn zenius_top_page(heading: &str, rows: &[(u64, &str, &str, u64, &str, &str)]) -> String {
    let rows = rows.iter().fold(String::new(), |mut out, row| {
        let (id, title, artist, category, pack, downloads) = row;
        let _ = write!(
            out,
            r#"<tr><td class="border"><a href="viewsimfile.php?simfileid={id}" title="{title} / {artist}">{title}</a></td><td class="border"><a href="viewsimfilecategory.php?categoryid={category}">{pack}</a></td><td class="border right">{downloads}</td></tr>"#
        );
        out
    });
    format!(
        r#"<html><body><table width="100%"><tr><th colspan="3">{heading}</th></tr><tr><th class="small">Name</th><th class="small">Category</th><th class="small">Downloads</th></tr>{rows}</table></body></html>"#
    )
}

fn zenius_default_top() -> String {
    zenius_top_page(
        "Top Official Simfiles",
        &[(90, "Other Song", "Other Artist", 90, "Other Pack", "1,000")],
    )
}

fn zenius_site(
    official: String,
    user: String,
    listing: String,
) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| match path {
        "/simfiles.php?category=top-official" => Reply::ok(official.clone()),
        "/simfiles.php?category=top-user" => Reply::ok(user.clone()),
        "/simfiles.php?category=simfiles" => Reply::ok(listing.clone()),
        "/simfiles.php?category=latest-user" => {
            Reply::ok("<html><body><table></table></body></html>")
        }
        _ => Reply::status(404),
    }
}

fn zenius_handler(listing: String) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let top = zenius_default_top();
    zenius_site(top.clone(), top, listing)
}

async fn server_with_all(
    arrowcloud: &str,
    itgcontent: &str,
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
        ("itgcontent", itgcontent.to_owned()),
    ]
    .into();
    adjust(&mut config);
    let running = start(config).await.unwrap();
    TestServer::with(running, folder).await
}

async fn server_with(
    arrowcloud: &str,
    stepmania: &str,
    zenius: &str,
    adjust: impl FnOnce(&mut Config),
) -> TestServer {
    let itgcontent = FakeSite::start(itg_handler(default_itg_authors(), itg_rips_body(&[]))).await;
    server_with_all(arrowcloud, &itgcontent.url, stepmania, zenius, adjust).await
}

async fn server_for(arrowcloud: &FakeSite) -> TestServer {
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(9, "Other Pack", 1)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(90, "Other Pack")]))).await;
    server_with(&arrowcloud.url, &smo.url, &zenius.url, |_| {}).await
}

fn default_itg_authors() -> String {
    itg_authors_body(&[("Other", 10)])
}

fn itg_authors_body(authors: &[(&str, i64)]) -> String {
    let authors = authors
        .iter()
        .map(|(name, score)| {
            json!({
                "name": name,
                "packs": 9,
                "popular": 9,
                "score": score,
                "last": "2026-12-17",
            })
        })
        .collect::<Vec<_>>();
    json!({
        "built": "2026-12-28",
        "since": "2024-12-28",
        "packs": 1690,
        "authors": authors,
    })
    .to_string()
}

fn itg_rips_body(rips: &[Json]) -> String {
    json!({"rips": rips, "total": 201, "page": 1, "size": 10}).to_string()
}

fn rip(
    id: &str,
    at: i64,
    eras: &[&str],
    lo: i32,
    hi: i32,
    authors: &[&str],
    songs: &[(&str, &str, &str)],
) -> Json {
    let songs = songs
        .iter()
        .enumerate()
        .map(|(index, (title, artist, pack))| {
            json!({
                "title": title,
                "artist": artist,
                "credit": "Alice",
                "meter": 12,
                "pack": pack,
                "id": 3817 + index,
                "folder": title,
            })
        })
        .collect::<Vec<_>>();
    json!({
        "id": id,
        "at": at,
        "eras": eras,
        "lo": lo,
        "hi": hi,
        "full": false,
        "authors": authors,
        "songs": songs,
    })
}

fn itg_handler(authors: String, rips: String) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| match path {
        "/booster/authors.json" => Reply::ok(authors.clone()),
        "/api/rips" => Reply::ok(rips.clone()),
        _ => Reply::status(404),
    }
}

async fn ranking_server(itgcontent: &FakeSite) -> TestServer {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(9, "Other Pack", 1)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(90, "Other Pack")]))).await;
    server_with_all(
        &arrowcloud.url,
        &itgcontent.url,
        &smo.url,
        &zenius.url,
        |_| {},
    )
    .await
}

async fn zenius_top_server(
    official: String,
    user: String,
    listing: String,
    smo_packs: &[(u64, &str, i32)],
) -> (FakeSite, TestServer) {
    let zenius = FakeSite::start(zenius_site(official, user, listing)).await;
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let itgcontent = FakeSite::start(itg_handler(default_itg_authors(), itg_rips_body(&[]))).await;
    let smo = FakeSite::start(smo_handler(smo_pack_list(smo_packs))).await;
    let server = server_with_all(
        &arrowcloud.url,
        &itgcontent.url,
        &smo.url,
        &zenius.url,
        |_| {},
    )
    .await;
    (zenius, server)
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
        .call("ListRankings", json!({"parent": ARROWCLOUD}))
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
    assert_eq!(first["weeklyPlayCounts"], json!(numbers(7)), "{first}");
    assert_eq!(first["weeklyPlayerCounts"], json!(numbers(3)), "{first}");
    assert!(first.get("playCount").is_none(), "{first}");
    let quiet = &results(&entries)[2];
    assert!(quiet.get("weeklyPlayCounts").is_none(), "{quiet}");
    assert!(quiet.get("weeklyPlayerCounts").is_none(), "{quiet}");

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
    assert_eq!(first["weeklyPlayCounts"], json!(numbers(12)), "{first}");
    assert_eq!(first["weeklyPlayerCounts"], json!(numbers(4)), "{first}");
    assert!(first.get("score").is_none(), "{first}");
    let second = &results(&week_entries)[1];
    assert_eq!(second["playCount"], 7);
    assert_eq!(second["playerCount"], 3);
    assert_eq!(second["weeklyPlayCounts"], json!(numbers(7)), "{second}");
    assert_eq!(second["weeklyPlayerCounts"], json!(numbers(3)), "{second}");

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
async fn weekly_counts_are_only_for_seven_day_buckets() {
    let site = FakeSite::start(|path| {
        if path.contains("page=1") {
            Reply::ok(
                json!({
                    "data": [
                        {
                            "id": 10,
                            "name": "Month Pack",
                            "simfileCount": 1,
                            "popularity": 5.0,
                            "popularityUpdatedAt": "2026-12-29T06:00:00.000Z",
                            "popularityTrend": {
                                "bucketDays": 30,
                                "endsAt": "2026-12-29T06:00:00.000Z",
                                "plays": [4, 5],
                                "players": [1, 2],
                            },
                        },
                        {
                            "id": 11,
                            "name": "Old Shape",
                            "simfileCount": 1,
                            "popularity": 1.0,
                            "popularityUpdatedAt": "2026-12-29T05:00:00.000Z",
                            "popularityTrend": {
                                "endsAt": "2026-12-29T05:00:00.000Z",
                                "plays": [3, 6],
                                "players": [1, 3],
                            },
                        },
                    ],
                    "meta": {"page": 1, "limit": 100, "total": 2, "totalPages": 1, "hasNextPage": false},
                })
                .to_string(),
            )
        } else {
            Reply::status(404)
        }
    })
    .await;
    let server = server_for(&site).await;
    for ranking in [RANKING, WEEK] {
        let entries = server
            .member()
            .call("ListRankingEntries", json!({"parent": ranking}))
            .await
            .unwrap();
        assert_eq!(results(&entries).len(), 2, "{ranking}");
        for entry in results(&entries) {
            assert!(
                entry.get("weeklyPlayCounts").is_none(),
                "{ranking}: {entry}"
            );
            assert!(
                entry.get("weeklyPlayerCounts").is_none(),
                "{ranking}: {entry}"
            );
        }
    }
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
async fn entries_link_to_the_library_now_and_after_a_new_pack() {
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
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(1, "Pack One", 2)]))).await;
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
    assert_eq!(
        unreachable(&answer),
        vec![
            "indexers/etterna-online".to_owned(),
            "indexers/itgdb".to_owned(),
            "indexers/reenigne".to_owned(),
            "indexers/simfile-archive".to_owned(),
        ]
    );
    assert_eq!(
        results(&answer)[0]["releases"],
        json!([
            "indexers/stepmania-online/releases/pack-1",
            "indexers/zenius-i-vanisher/releases/pack-10",
        ])
    );
}

#[tokio::test]
async fn rankings_do_not_ask_itgdb_for_all_packs() {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let itgdb = FakeSite::start(|_| Reply::status(500)).await;
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(9, "Other Pack", 1)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(90, "Other Pack")]))).await;
    let itgcontent = FakeSite::start(itg_handler(default_itg_authors(), itg_rips_body(&[]))).await;
    let server = server_with_all(
        &arrowcloud.url,
        &itgcontent.url,
        &smo.url,
        &zenius.url,
        |config| {
            config.indexer_sites.insert("itgdb", itgdb.url.clone());
        },
    )
    .await;
    let tested = server
        .admin()
        .call("TestIndexer", json!({"path": "indexers/itgdb"}))
        .await
        .unwrap();
    assert_eq!(tested["state"], "SUSPENDED", "{tested}");
    let asked = itgdb.requests().len();
    let answer = server
        .member()
        .call("ListRankingEntries", json!({"parent": RANKING}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 4);
    assert_eq!(itgdb.requests().len(), asked, "{:?}", itgdb.paths());
    assert!(
        !unreachable(&answer).contains(&"indexers/itgdb".to_owned()),
        "{answer}"
    );
}

#[tokio::test]
async fn filters_orders_and_pages_read_every_example() {
    let (_site, server) = default_server().await;
    let list = |filter: &str, order: &str, size: i32, token: &str| {
        let mut request = json!({
            "parent": ARROWCLOUD,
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
    let named = server
        .member()
        .call(
            "ListRankings",
            list(r#"display_name == "Popular packs""#, "", 50, ""),
        )
        .await
        .unwrap();
    assert_eq!(paths(&named), vec![RANKING]);
    for (filter, path) in [("period_days <= 7", WEEK), ("period_days == null", RANKING)] {
        let found = server.call("ListRankings", list(filter, "", 50, "")).await;
        assert_eq!(paths(&found), vec![path], "{filter}");
    }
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
        ("weekly_play_counts.size() >= 12", 2),
        ("weekly_player_counts.size() == 0", 2),
        ("song_count >= 5", 2),
        (r#"display_name.startsWith("Pack")"#, 1),
        (r#"display_name.contains("One")"#, 1),
        (r"song == null", 4),
        (r"size(releases) == 0", 4),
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
    let request = json!({"parent": ARROWCLOUD, "max_page_size": 1});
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
            json!({"parent": ARROWCLOUD, "max_page_size": 1, "page_token": next}),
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
            json!({"parent": ARROWCLOUD, "max_page_size": 1}),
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
    assert_eq!(
        paths(&list),
        vec![
            ZIV_TOP_OFFICIAL.to_owned(),
            ITG_ARTISTS.to_owned(),
            ZIV_TOP_USER.to_owned(),
        ]
    );
    assert_eq!(list["totalSize"], 3);
    assert_eq!(
        unreachable(&list),
        vec![ARROWCLOUD.to_owned(), "indexers/etterna-online".to_owned()]
    );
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
    assert_eq!(
        unreachable(&answer),
        vec![
            "indexers/etterna-online".to_owned(),
            "indexers/itgdb".to_owned(),
            "indexers/reenigne".to_owned(),
            "indexers/simfile-archive".to_owned(),
            SMO.to_owned(),
        ]
    );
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
        .call("ListRankings", json!({"parent": ARROWCLOUD}))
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
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(9, "Other Pack", 1)]))).await;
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

fn zenius_top_pages() -> (String, String) {
    let official = zenius_top_page(
        "Top Official Simfiles",
        &[
            (
                40,
                "Xepher",
                "Tatsh",
                1,
                "DanceDanceRevolution SuperNOVA (AC) (International)",
                "48,920",
            ),
            (
                1,
                "Fascination MAXX",
                "100-200-400",
                1,
                "DanceDanceRevolution SuperNOVA (AC) (International)",
                "42,384",
            ),
        ],
    );
    let user = zenius_top_page(
        "Top User Simfiles",
        &[(
            20816,
            "I know You know",
            "Suke+Suke feat. Ribbon",
            789,
            "DigiMindAxel's original simfiles alpha style",
            "26,543",
        )],
    );
    (official, user)
}

#[tokio::test]
async fn zenius_lists_top_simfiles_by_downloads() {
    let (official, user) = zenius_top_pages();
    let (site, server) = zenius_top_server(
        official,
        user,
        zenius_listing(&[(1, "Other Pack")]),
        &[(1, "Other Pack", 1)],
    )
    .await;
    let list = server
        .member()
        .call("ListRankings", json!({"parent": ZENIUS}))
        .await
        .unwrap();
    assert_eq!(paths(&list), vec![ZIV_TOP_OFFICIAL, ZIV_TOP_USER]);
    assert_eq!(list["totalSize"], 2);
    assert_eq!(unreachable(&list).len(), 0);
    let official = results(&list)
        .into_iter()
        .find(|ranking| ranking["path"] == ZIV_TOP_OFFICIAL)
        .unwrap();
    assert_eq!(official["displayName"], "Official songs");
    assert_eq!(official["entryType"], "SONG");
    assert_eq!(official["entryCount"], 2);
    assert!(
        official["description"]
            .as_str()
            .unwrap()
            .contains("downloads")
    );
    assert_eq!(
        official["pageUrl"],
        "https://zenius-i-vanisher.com/v5.2/simfiles.php?category=top-official"
    );
    let user = results(&list)
        .into_iter()
        .find(|ranking| ranking["path"] == ZIV_TOP_USER)
        .unwrap();
    assert_eq!(user["displayName"], "User songs");
    assert_eq!(user["entryType"], "SONG");
    assert_eq!(user["entryCount"], 1);
    assert_eq!(
        user["pageUrl"],
        "https://zenius-i-vanisher.com/v5.2/simfiles.php?category=top-user"
    );
    assert_eq!(
        site.paths(),
        vec![
            "/simfiles.php?category=top-official".to_owned(),
            "/simfiles.php?category=top-user".to_owned(),
        ]
    );
}

#[tokio::test]
async fn zenius_top_entries_have_song_fields() {
    let (official, user) = zenius_top_pages();
    let (_site, server) = zenius_top_server(
        official,
        user,
        zenius_listing(&[(1, "Other Pack")]),
        &[(1, "Other Pack", 1)],
    )
    .await;
    let entries = server
        .member()
        .call("ListRankingEntries", json!({"parent": ZIV_TOP_OFFICIAL}))
        .await
        .unwrap();
    assert_eq!(
        paths(&entries),
        vec![
            format!("{ZIV_TOP_OFFICIAL}/entries/40"),
            format!("{ZIV_TOP_OFFICIAL}/entries/1"),
        ]
    );
    let first = &results(&entries)[0];
    assert_eq!(first["displayName"], "Xepher");
    assert_eq!(first["type"], "SONG");
    assert_eq!(first["position"], 1);
    assert_eq!(first["artist"], "Tatsh");
    assert_eq!(
        first["packDisplayName"],
        "DanceDanceRevolution SuperNOVA (AC) (International)"
    );
    assert_eq!(first["score"], json!(48920.0));
    assert!(first.get("playCount").is_none(), "{first}");
    assert!(first.get("pack").is_none(), "{first}");
    let entries = server
        .member()
        .call("ListRankingEntries", json!({"parent": ZIV_TOP_USER}))
        .await
        .unwrap();
    assert_eq!(
        paths(&entries),
        vec![format!("{ZIV_TOP_USER}/entries/20816")]
    );
    let first = &results(&entries)[0];
    assert_eq!(first["displayName"], "I know You know");
    assert_eq!(first["artist"], "Suke+Suke feat. Ribbon");
    assert_eq!(first["score"], json!(26543.0));
}

#[tokio::test]
async fn zenius_top_entries_link_to_the_library() {
    let song = TestSong::new("Song One").with_artist("Bob");
    let official = zenius_top_page(
        "Top Official Simfiles",
        &[
            (101, "Song One", "Bob", 10, "Pack One", "1,000"),
            (102, "Missing Song", "Nobody", 11, "Missing Pack", "900"),
        ],
    );
    let user = zenius_top_page(
        "Top User Simfiles",
        &[(103, "Other Song", "Other Artist", 10, "Pack One", "800")],
    );
    let (_site, server) = zenius_top_server(
        official,
        user,
        zenius_listing(&[(10, "Pack One")]),
        &[(1, "Pack One", 1)],
    )
    .await;
    song.write(&server.packs().join("Pack One"));
    server.refresh().await;
    let song_path = server
        .list("ListSongs", json!({"parent": "packs/-"}))
        .await
        .into_iter()
        .find(|song| song["displayName"] == "Song One")
        .unwrap()["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let answer = server
        .member()
        .call("ListRankingEntries", json!({"parent": ZIV_TOP_OFFICIAL}))
        .await
        .unwrap();
    let entries = results(&answer);
    assert_eq!(entries[0]["song"], song_path);
    assert!(entries[0].get("pack").is_none(), "{}", entries[0]);
    assert_eq!(
        entries[0]["releases"],
        json!(["indexers/zenius-i-vanisher/releases/song-101"])
    );
    assert!(entries[1].get("song").is_none(), "{}", entries[1]);
    assert_eq!(
        entries[1]["releases"],
        json!(["indexers/zenius-i-vanisher/releases/song-102"])
    );
}

#[tokio::test]
async fn zenius_top_songs_do_not_ask_for_packs() {
    let (official, user) = zenius_top_pages();
    let zenius = FakeSite::start(zenius_site(
        official,
        user,
        zenius_listing(&[(1, "Other Pack")]),
    ))
    .await;
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let itgcontent = FakeSite::start(itg_handler(default_itg_authors(), itg_rips_body(&[]))).await;
    let smo = FakeSite::start(|_| Reply::status(503).header("Retry-After", "60")).await;
    let server = server_with_all(
        &arrowcloud.url,
        &itgcontent.url,
        &smo.url,
        &zenius.url,
        |_| {},
    )
    .await;
    let answer = server
        .member()
        .call("ListRankingEntries", json!({"parent": ZIV_TOP_OFFICIAL}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 2);
    assert_eq!(unreachable(&answer).len(), 0);
    let entry = server
        .member()
        .call(
            "GetRankingEntry",
            json!({"path": format!("{ZIV_TOP_OFFICIAL}/entries/40")}),
        )
        .await
        .unwrap();
    assert_eq!(entry["displayName"], "Xepher");
    assert!(smo.requests().is_empty(), "{:?}", smo.paths());
}

#[tokio::test]
async fn an_off_zenius_indexer_offers_no_ranking_or_release() {
    let (official, user) = zenius_top_pages();
    let (_site, server) = zenius_top_server(
        official,
        user,
        zenius_listing(&[(1, "Other Pack")]),
        &[(1, "Other Pack", 1)],
    )
    .await;
    server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": ZENIUS, "indexer": {"enabled": false}, "update_mask": "enabled"}),
        )
        .await
        .unwrap();
    let list = server
        .member()
        .call("ListRankings", json!({"parent": "indexers/-"}))
        .await
        .unwrap();
    assert!(
        results(&list)
            .iter()
            .all(|ranking| !ranking["path"].as_str().unwrap().starts_with(ZENIUS))
    );
    let failure = server
        .member()
        .call("ListRankingEntries", json!({"parent": ZIV_TOP_OFFICIAL}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND", "{failure}");
    let failure = server
        .member()
        .call(
            "GetRankingEntry",
            json!({"path": format!("{ZIV_TOP_OFFICIAL}/entries/40")}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND", "{failure}");
}

#[tokio::test]
async fn zenius_top_page_without_a_table_is_changed() {
    let user = zenius_top_page(
        "Top User Simfiles",
        &[(1, "Other Song", "Other Artist", 1, "Other Pack", "1,000")],
    );
    for official in [
        "<html><body>gone</body></html>".to_owned(),
        r"<html><body><table><tr><th>Downloads</th></tr></table></body></html>".to_owned(),
    ] {
        let (_site, server) = zenius_top_server(
            official,
            user.clone(),
            zenius_listing(&[(1, "Other Pack")]),
            &[(1, "Other Pack", 1)],
        )
        .await;
        let failure = server
            .member()
            .call("GetRanking", json!({"path": ZIV_TOP_OFFICIAL}))
            .await
            .unwrap_err();
        assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM", "{failure}");
        assert!(
            failure.json["details"]
                .as_array()
                .unwrap()
                .iter()
                .any(|detail| detail["debug"]["reason"] == "INDEXER_CHANGED"),
            "{failure}"
        );
        let indexer = server
            .member()
            .call("GetIndexer", json!({"path": ZENIUS}))
            .await
            .unwrap();
        assert_eq!(indexer["state"], "FAILED", "{indexer}");
        assert_eq!(
            indexer["problems"][0]["reason"], "INDEXER_CHANGED",
            "{indexer}"
        );
    }
}

#[tokio::test]
async fn itgcontent_lists_step_artists_and_rips() {
    let authors = itg_authors_body(&[("Alice", 410), ("Émile", 300)]);
    let rips = itg_rips_body(&[
        rip(
            "44e9980783b3bda7",
            1_798_521_008_848,
            &["Modern"],
            8,
            14,
            &["Alice"],
            &[
                ("Song One", "Bob", "Pack One"),
                ("Song Two", "Carol", "Pack Two"),
            ],
        ),
        rip(
            "55e9980783b3bda7",
            1_798_434_608_848,
            &["Classic"],
            5,
            9,
            &["Émile"],
            &[("Song Three", "Dana", "Pack Three")],
        ),
    ]);
    let itgcontent = FakeSite::start(itg_handler(authors, rips)).await;
    let server = ranking_server(&itgcontent).await;
    let list = server
        .member()
        .call("ListRankings", json!({"parent": ITGCONTENT}))
        .await
        .unwrap();
    assert_eq!(list["totalSize"], 3);
    let rankings = results(&list);
    let artists = rankings
        .iter()
        .find(|ranking| ranking["path"] == ITG_ARTISTS)
        .unwrap();
    assert_eq!(artists["entryType"], "STEP_ARTIST");
    assert_eq!(artists["entryCount"], 2);
    assert!(
        artists["updateTime"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-28T00:00:00")
    );
    let one_rip = rankings
        .iter()
        .find(|ranking| ranking["path"] == "indexers/itgcontent/rankings/44e9980783b3bda7")
        .unwrap();
    assert_eq!(one_rip["entryType"], "SONG");
    assert_eq!(one_rip["entryCount"], 2);
    assert_eq!(one_rip["displayName"], "Random songs, level 8 to 14");
    assert!(
        one_rip["updateTime"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-29T05:10:08")
    );
    let description = one_rip["description"].as_str().unwrap();
    for part in [
        "level",
        "eras",
        "step artists",
        "no score",
        "Modern",
        "Alice",
    ] {
        assert!(description.contains(part), "{description}");
    }

    let asked = itgcontent.asked();
    assert_eq!(
        asked
            .iter()
            .map(|asked| asked.path.as_str())
            .collect::<Vec<_>>(),
        vec!["/booster/authors.json", "/api/rips"]
    );
    assert!(asked.iter().all(|asked| asked.method == "GET"));
}

#[tokio::test]
async fn itgcontent_lists_rip_entries() {
    let authors = itg_authors_body(&[("Alice", 410), ("Émile", 300)]);
    let rips = itg_rips_body(&[rip(
        "44e9980783b3bda7",
        1_798_521_008_848,
        &["Modern"],
        8,
        14,
        &["Alice"],
        &[
            ("Song One", "Bob", "Pack One"),
            ("Song Two", "Carol", "Pack Two"),
        ],
    )]);
    let itgcontent = FakeSite::start(itg_handler(authors, rips)).await;
    let server = ranking_server(&itgcontent).await;
    let answer = server
        .member()
        .call("ListRankingEntries", json!({"parent": ITG_ARTISTS}))
        .await
        .unwrap();
    let expected = [
        format!(
            "{ITG_ARTISTS}/entries/{}",
            grooverr_core::id::from_name("Alice")
        ),
        format!(
            "{ITG_ARTISTS}/entries/{}",
            grooverr_core::id::from_name("Émile")
        ),
    ];
    assert_eq!(paths(&answer), expected);
    let entries = results(&answer);
    assert_eq!(entries[0]["displayName"], "Alice");
    assert_eq!(entries[0]["type"], "STEP_ARTIST");
    assert_eq!(entries[0]["position"], 1);
    assert_eq!(entries[0]["score"], json!(410.0));
    assert!(entries[0].get("releases").is_none(), "{}", entries[0]);
    assert_eq!(entries[1]["displayName"], "Émile");
    assert_eq!(entries[1]["score"], json!(300.0));
    let rip_path = "indexers/itgcontent/rankings/44e9980783b3bda7";
    let answer = server
        .member()
        .call("ListRankingEntries", json!({"parent": rip_path}))
        .await
        .unwrap();
    assert_eq!(
        paths(&answer),
        vec![
            format!("{rip_path}/entries/1"),
            format!("{rip_path}/entries/2")
        ]
    );
    let entries = results(&answer);
    assert_eq!(entries[0]["displayName"], "Song One");
    assert_eq!(entries[0]["type"], "SONG");
    assert_eq!(entries[0]["position"], 1);
    assert_eq!(entries[0]["artist"], "Bob");
    assert_eq!(entries[0]["packDisplayName"], "Pack One");
    assert!(entries[0].get("score").is_none(), "{}", entries[0]);
    assert_eq!(entries[1]["position"], 2);
    let got = server
        .member()
        .call("GetRanking", json!({"path": rip_path}))
        .await
        .unwrap();
    assert_eq!(got["entryType"], "SONG");
    assert_eq!(got["displayName"], "Random songs, level 8 to 14");
    let got = server
        .member()
        .call(
            "GetRankingEntry",
            json!({"path": format!("{rip_path}/entries/2")}),
        )
        .await
        .unwrap();
    assert_eq!(&got, &entries[1]);
}

#[tokio::test]
async fn song_entries_link_to_the_library_and_filter_step_artists() {
    let song = TestSong::new("Song One")
        .with_artist("Bob")
        .with_step_artist("Alice");
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let authors = itg_authors_body(&[("Alice", 410)]);
    let rips = itg_rips_body(&[rip(
        "44e9980783b3bda7",
        1_798_521_008_848,
        &["Modern"],
        10,
        10,
        &["Alice"],
        &[
            ("Song One", "Bob", "Pack One"),
            ("Missing Song", "Nobody", "Pack One"),
        ],
    )]);
    let itgcontent = FakeSite::start(itg_handler(authors, rips)).await;
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(1, "Pack One", 1)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(10, "Pack One")]))).await;
    let server = server_with_all(
        &arrowcloud.url,
        &itgcontent.url,
        &smo.url,
        &zenius.url,
        |_| {},
    )
    .await;
    song.write(&server.packs().join("Pack One"));
    server.refresh().await;
    let song_path = server
        .list("ListSongs", json!({"parent": "packs/-"}))
        .await
        .into_iter()
        .find(|song| song["displayName"] == "Song One")
        .unwrap()["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let releases = json!([
        "indexers/stepmania-online/releases/pack-1",
        "indexers/zenius-i-vanisher/releases/pack-10",
    ]);

    let rip_path = "indexers/itgcontent/rankings/44e9980783b3bda7";
    let answer = server
        .member()
        .call("ListRankingEntries", json!({"parent": rip_path}))
        .await
        .unwrap();
    let entries = results(&answer);
    assert_eq!(entries[0]["song"], song_path);
    assert!(entries[0].get("pack").is_none(), "{}", entries[0]);
    assert_eq!(entries[0]["releases"], releases);
    assert!(entries[1].get("song").is_none(), "{}", entries[1]);

    let artists = server
        .member()
        .call("ListRankingEntries", json!({"parent": ITG_ARTISTS}))
        .await
        .unwrap();
    let name = results(&artists)[0]["displayName"]
        .as_str()
        .unwrap()
        .to_owned();
    let charts = server
        .member()
        .call(
            "ListCharts",
            json!({"filter": format!("has_step_artist(\"{name}\")")}),
        )
        .await
        .unwrap();
    let charts = results(&charts);
    assert_eq!(charts.len(), 1);
    assert_eq!(charts[0]["displayName"], "Song One");
}

#[tokio::test]
async fn testing_ranking_indexers_asks_one_small_request() {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let itgcontent = FakeSite::start(itg_handler(default_itg_authors(), itg_rips_body(&[]))).await;
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(9, "Other Pack", 1)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(90, "Other Pack")]))).await;
    let server = server_with_all(
        &arrowcloud.url,
        &itgcontent.url,
        &smo.url,
        &zenius.url,
        |_| {},
    )
    .await;
    let cases = [
        (
            ARROWCLOUD,
            &arrowcloud,
            "/packs?page=1&limit=1&orderBy=popularity&orderDirection=desc",
        ),
        (ITGCONTENT, &itgcontent, "/booster/authors.json"),
    ];
    for (path, site, asked) in cases {
        let indexer = server
            .admin()
            .call("TestIndexer", json!({"path": path}))
            .await
            .unwrap();
        assert_eq!(indexer["state"], "ACTIVE", "{indexer}");
        assert_eq!(site.paths(), vec![asked.to_owned()]);
    }
}

#[tokio::test]
async fn a_bad_ranking_answer_is_changed() {
    let itgcontent = FakeSite::start(|_| Reply::ok("not json")).await;
    let server = ranking_server(&itgcontent).await;
    let failure = server
        .member()
        .call("GetRanking", json!({"path": ITG_ARTISTS}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM", "{failure}");
    assert!(
        failure.json["details"]
            .as_array()
            .unwrap()
            .iter()
            .any(|detail| detail["debug"]["reason"] == "INDEXER_CHANGED"),
        "{failure}"
    );
    let indexer = server
        .member()
        .call("GetIndexer", json!({"path": ITGCONTENT}))
        .await
        .unwrap();
    assert_eq!(indexer["state"], "FAILED", "{indexer}");
    assert_eq!(
        indexer["problems"][0]["reason"], "INDEXER_CHANGED",
        "{indexer}"
    );
}

#[tokio::test]
async fn rankings_are_saved_until_a_refresh_and_stay_if_the_site_is_down() {
    let down = Arc::new(AtomicBool::new(false));
    let is_down = Arc::clone(&down);
    let arrowcloud = FakeSite::start(move |path| {
        if is_down.load(Ordering::Relaxed) {
            Reply::status(503).header("Retry-After", "60")
        } else {
            arrowcloud_reply(path)
        }
    })
    .await;
    let server = server_for(&arrowcloud).await;
    let list = json!({"parent": ARROWCLOUD});
    let entries = json!({"parent": RANKING});
    let before = server.call("ListRankings", list.clone()).await;
    let entries_before = server.call("ListRankingEntries", entries.clone()).await;
    assert!(before["results"][0]["readTime"].is_string(), "{before}");
    let asked = arrowcloud.requests().len();

    let url = arrowcloud.url.clone();
    let server = server
        .started_again_with(|config| {
            config.indexer_sites.insert("arrowcloud", url);
        })
        .await;
    assert_eq!(server.call("ListRankings", list.clone()).await, before);
    assert_eq!(arrowcloud.requests().len(), asked);

    down.store(true, Ordering::Relaxed);
    let refresh = json!({"path": ARROWCLOUD});
    server.call("RefreshIndexer", refresh).await;
    let after = server.call("ListRankings", list).await;
    assert_eq!(arrowcloud.requests().len(), asked + 1);
    assert_eq!(after["results"], before["results"]);
    assert_eq!(unreachable(&after), vec![ARROWCLOUD.to_owned()]);
    let entries_after = server.call("ListRankingEntries", entries).await;
    assert_eq!(paths(&entries_after), paths(&entries_before));
    assert!(unreachable(&entries_after).contains(&ARROWCLOUD.to_owned()));
    let ranking = server.call("GetRanking", json!({"path": RANKING})).await;
    assert!(ranking["readTime"].is_string(), "{ranking}");
}

async fn ranking_library_server() -> (FakeSite, TestServer) {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let smo = FakeSite::start(smo_pack_site("Pack One", 1)).await;
    let itgcontent = FakeSite::start(itg_handler(default_itg_authors(), itg_rips_body(&[]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(90, "Other Pack")]))).await;
    let server = server_with_all(
        &arrowcloud.url,
        &itgcontent.url,
        &smo.url,
        &zenius.url,
        |_| {},
    )
    .await;
    (smo, server)
}

#[tokio::test]
async fn from_a_ranking_to_the_library() {
    let (smo, server) = ranking_library_server().await;
    let rankings = server
        .call("ListRankings", json!({"parent": "indexers/-"}))
        .await;
    assert!(results(&rankings).iter().any(|r| r["path"] == RANKING));
    let first_filter = "pack == null && size(releases) > 0";
    let entries = server
        .call(
            "ListRankingEntries",
            json!({"parent": RANKING, "filter": first_filter}),
        )
        .await;
    let entries = results(&entries);
    assert_eq!(entries.len(), 1);
    let entry_path = entries[0]["path"].as_str().unwrap().to_owned();
    let pack_release = "indexers/stepmania-online/releases/pack-1";
    assert_eq!(entries[0]["releases"], json!([pack_release]));

    let pack_filter = format!("pack_release == \"{pack_release}\"");
    let request = json!({"parent": "indexers/-", "filter": pack_filter});
    let songs = results(&server.call("ListReleases", request.clone()).await);
    assert_eq!(songs.len(), 2);
    assert!(songs.iter().all(|song| song.get("song").is_none()));
    let song_path = songs[0]["path"].as_str().unwrap().to_owned();

    let preview = release_preview(&server, &song_path).await;
    assert_ne!(preview["steps"].as_array().unwrap().len(), 0);
    let audio = preview["audioUrl"].as_str().unwrap();
    let sound = server.member().get(audio).await;
    assert_eq!(sound.status(), 200);
    assert!(sound.bytes().await.unwrap().starts_with(b"RIFF"));
    assert_eq!(server.list("ListPacks", json!({})).await.len(), 0);
    let all_songs = json!({"parent": "packs/-"});
    assert_eq!(server.list("ListSongs", all_songs).await.len(), 0);

    let before = pack_ranges(&smo).len();
    let done = download_release(&server, &song_path).await;
    assert_eq!(done["state"], "SUCCEEDED");
    assert_eq!(pack_ranges(&smo).len(), before);
    let songs = results(&server.call("ListReleases", request).await);
    let song = songs.iter().find(|s| s["path"] == song_path).unwrap();
    let packs = server.list("ListPacks", json!({})).await;
    let pack_path = packs[0]["path"].as_str().unwrap().to_owned();
    let known = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(song["song"], known[0]["path"]);
    assert_eq!(song["pack"], pack_path);

    let done = download_release(&server, pack_release).await;
    assert_eq!(done["state"], "SUCCEEDED");
    let songs = server
        .list(
            "ListSongs",
            json!({"parent": pack_path, "include_copies": true}),
        )
        .await;
    let mut titles = songs
        .iter()
        .map(|song| song["displayName"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    titles.sort();
    assert_eq!(titles, ["First Song", "Second Song"]);
    let entry = server
        .call("GetRankingEntry", json!({"path": entry_path}))
        .await;
    assert_eq!(entry["pack"], pack_path);
    let none = server
        .call(
            "ListRankingEntries",
            json!({"parent": RANKING, "filter": first_filter}),
        )
        .await;
    assert_eq!(results(&none).len(), 0);
}

#[tokio::test]
async fn list_rankings_sorts_by_display_name_by_default() {
    let (_site, server) = default_server().await;
    let list = server
        .call("ListRankings", json!({"parent": "indexers/-"}))
        .await;
    assert_eq!(
        paths(&list),
        vec![ZIV_TOP_OFFICIAL, RANKING, WEEK, ITG_ARTISTS, ZIV_TOP_USER]
    );
}

#[tokio::test]
async fn etterna_lists_popular_packs_and_links_names() {
    let etterna = etterna_site(
        vec![EtternaPack {
            id: 7,
            name: "Shared Pack".to_owned(),
            file_name: "Shared Pack.zip".to_owned(),
            song_count: 2,
            play_count: 100,
            size: "2.00 MB".to_owned(),
            songs: Vec::new(),
        }],
        Vec::new(),
    )
    .await;
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(1, "Shared Pack", 2)]))).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [
        ("etterna-online", etterna.url.clone()),
        ("stepmania-online", smo.url.clone()),
    ]
    .into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    let list = server
        .member()
        .call("ListRankings", json!({"parent": ETTERNA}))
        .await
        .unwrap();
    assert_eq!(paths(&list), vec![ETTERNA_POPULAR]);
    let ranking = &results(&list)[0];
    assert_eq!(ranking["displayName"], "Popular packs");
    assert_eq!(ranking["entryType"], "PACK");
    assert_eq!(ranking["entryCount"], 1);
    assert_eq!(ranking["pageUrl"], "https://etternaonline.com/");
    let entries = server
        .member()
        .call("ListRankingEntries", json!({"parent": ETTERNA_POPULAR}))
        .await
        .unwrap();
    assert_eq!(
        paths(&entries),
        vec![format!("{ETTERNA_POPULAR}/entries/7")]
    );
    let entry = &results(&entries)[0];
    assert_eq!(entry["displayName"], "Shared Pack");
    assert_eq!(entry["type"], "PACK");
    assert_eq!(entry["playCount"], 100);
    assert_eq!(entry["songCount"], 2);
    let releases = entry["releases"].as_array().unwrap();
    assert!(
        releases
            .iter()
            .any(|path| path == "indexers/etterna-online/releases/pack-7"),
        "{entry}"
    );
    assert!(
        releases
            .iter()
            .any(|path| path == "indexers/stepmania-online/releases/pack-1"),
        "{entry}"
    );
}

#[tokio::test]
async fn etterna_down_is_named_once_in_unreachable() {
    let etterna = etterna_site(
        vec![EtternaPack {
            id: 7,
            name: "Shared Pack".to_owned(),
            file_name: "Shared Pack.zip".to_owned(),
            song_count: 2,
            play_count: 100,
            size: "2.00 MB".to_owned(),
            songs: Vec::new(),
        }],
        Vec::new(),
    )
    .await;
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(1, "Shared Pack", 2)]))).await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.indexer_sites = [
        ("etterna-online", etterna.url.clone()),
        ("stepmania-online", smo.url.clone()),
    ]
    .into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server
        .member()
        .call("ListRankings", json!({"parent": ETTERNA}))
        .await
        .unwrap();
    let smo_url = smo.url.clone();
    let down = "http://127.0.0.1:1".to_owned();
    let down_for = down.clone();
    let server = server
        .started_again_with(move |config| {
            config.indexer_sites =
                [("etterna-online", down_for), ("stepmania-online", smo_url)].into();
        })
        .await;
    let answer = server
        .member()
        .call("ListRankingEntries", json!({"parent": ETTERNA_POPULAR}))
        .await
        .unwrap();
    assert_eq!(results(&answer).len(), 1);
    assert_eq!(
        unreachable(&answer)
            .iter()
            .filter(|path| *path == ETTERNA)
            .count(),
        1,
        "{answer}"
    );
}

#[tokio::test]
async fn step_artists_do_not_ask_for_packs() {
    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let smo = FakeSite::start(smo_handler(smo_pack_list(&[(9, "Other Pack", 1)]))).await;
    let zenius = FakeSite::start(zenius_handler(zenius_listing(&[(90, "Other Pack")]))).await;
    let itgcontent = FakeSite::start(itg_handler(default_itg_authors(), itg_rips_body(&[]))).await;
    let server = server_with_all(
        &arrowcloud.url,
        &itgcontent.url,
        &smo.url,
        &zenius.url,
        |_| {},
    )
    .await;
    let answer = server
        .call("ListRankingEntries", json!({"parent": ITG_ARTISTS}))
        .await;
    assert_eq!(results(&answer).len(), 1);
    assert_eq!(smo.requests().len(), 0, "{:?}", smo.paths());
    assert_eq!(zenius.requests().len(), 0, "{:?}", zenius.paths());
}
