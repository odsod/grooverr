//! The songs of the catalogue and the plays of their charts (ADR-0037).

use std::{
    fmt::Write as _,
    io,
    sync::{Arc, Mutex},
};

use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, config as test_config,
    etterna::{EtternaPack, etterna_site},
    files::{download_release, songs_in},
    site::{FakeSite, Reply},
    smo::{self, SiteData},
    songs::TestSong,
};

const ZENIUS: &str = "indexers/zenius-i-vanisher";
const ARROWCLOUD: &str = "indexers/arrowcloud";

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl io::Write for Log {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Log {
    fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.0.lock().unwrap())).unwrap()
    }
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

fn arrowcloud_reply(path: &str) -> Reply {
    if path.starts_with("/pack/401/recent-plays") {
        let now = jiff::Timestamp::now();
        let at = |hours: i64| {
            let time = now
                .checked_sub(jiff::SignedDuration::from_hours(hours))
                .unwrap();
            format!("{time:.3}")
        };
        return Reply::ok(
            json!({
                "asOf": at(0),
                "data": [
                    {
                        "playId": 1,
                        "chart": {
                            "hash": "1111111111111111",
                            "title": "Chart One",
                            "artist": "Someone",
                            "stepsType": "dance-single",
                            "difficulty": "Hard",
                            "meter": 9
                        },
                        "user": {"id": "PLAYER-ID-SECRET-123", "alias": "ALIAS-SECRET-456"},
                        "leaderboards": [{"score": 987_654_321}],
                        "createdAt": at(24)
                    },
                    {
                        "playId": 2,
                        "chart": {
                            "hash": "2222222222222222",
                            "title": "Chart Two",
                            "artist": "Someone",
                            "stepsType": "dance-single",
                            "difficulty": "Hard",
                            "meter": 11
                        },
                        "user": {"id": "PLAYER-ID-SECRET-123", "alias": "ALIAS-SECRET-456"},
                        "leaderboards": [{"score": 123_456_789}],
                        "createdAt": at(30)
                    },
                    {
                        "playId": 3,
                        "chart": {
                            "hash": "1111111111111111",
                            "title": "Chart One",
                            "artist": "Someone",
                            "stepsType": "dance-single",
                            "difficulty": "Hard",
                            "meter": 9
                        },
                        "user": {"id": "PLAYER-ID-SECRET-789", "alias": "ALIAS-SECRET-456"},
                        "leaderboards": [{"score": 555_555_555}],
                        "createdAt": at(48)
                    }
                ],
                "meta": {"hasNextPage": false, "limit": 100, "page": 1, "total": 3, "totalPages": 1}
            })
            .to_string(),
        );
    }
    if path.contains("page=1") && path.starts_with("/packs?") {
        Reply::ok(
            json!({
                "data": [{
                    "id": 401,
                    "name": "Alpha Pack",
                    "simfileCount": 2,
                    "popularity": 100.0,
                    "popularityUpdatedAt": "2026-12-29T07:00:00.000Z",
                    "difficulty": null
                }],
                "meta": {"page": 1, "limit": 100, "total": 1, "totalPages": 1, "hasNextPage": false}
            })
            .to_string(),
        )
    } else {
        Reply::status(404)
    }
}

fn smo_reply() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Alpha Pack", 2, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Alpha Pack", 2, 1000, 2026, 12, 1)]),
        ..SiteData::default()
    })
}

async fn stats_server(arrowcloud: &FakeSite, smo: &FakeSite) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config
        .indexer_sites
        .insert("arrowcloud", arrowcloud.url.clone());
    config
        .indexer_sites
        .insert("stepmania-online", smo.url.clone());
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server
        .until(|| async {
            let answer = server
                .member()
                .call("ListPublications", json!({}))
                .await
                .unwrap();
            result_names(&answer) == ["Alpha Pack"]
        })
        .await;
    server
}

async fn publication_path(server: &TestServer, name: &str) -> String {
    server
        .member()
        .call(
            "ListPublications",
            json!({"filter": format!(r#"display_name == "{name}""#)}),
        )
        .await
        .unwrap()["results"][0]["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn discovery_ac15_plays_leave_no_player_data_and_count_plays() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(move || writer.clone());
    let _guard = tracing::subscriber::set_default(subscriber.finish());

    let arrowcloud = FakeSite::start(arrowcloud_reply).await;
    let smo = FakeSite::start(smo_reply()).await;
    let server = stats_server(&arrowcloud, &smo).await;
    let publication = publication_path(&server, "Alpha Pack").await;
    let answer = server
        .member()
        .call(
            "GetPublicationStats",
            json!({"path": format!("{publication}/stats")}),
        )
        .await
        .unwrap();
    assert_eq!(answer["path"], format!("{publication}/stats"));
    let stats = &answer["indexerStats"][0];
    assert_eq!(stats["indexer"], ARROWCLOUD, "{answer}");
    assert!(stats.get("startTime").is_some(), "{answer}");
    assert!(stats.get("endTime").is_some(), "{answer}");
    let charts = stats["charts"].as_array().unwrap();
    assert_eq!(charts.len(), 2, "{answer}");
    assert_eq!(charts[0]["displayName"], "Chart One");
    assert_eq!(charts[0]["playCount"], 2);
    assert_eq!(charts[0]["playerCount"], 2);
    assert_eq!(charts[0]["level"], 9);
    assert_eq!(charts[0]["unresolvedChart"], "1111111111111111");
    assert!(charts[0].get("chart").is_none());
    assert_eq!(charts[1]["displayName"], "Chart Two");
    assert_eq!(charts[1]["playCount"], 1);
    assert_eq!(charts[1]["playerCount"], 1);
    assert_eq!(charts[1]["unresolvedChart"], "2222222222222222");

    let text = answer.to_string();
    let log_text = log.take();
    let db = server.folder().join("config/grooverr.db");
    let mut database = std::fs::read(&db).unwrap();
    let wal = server.folder().join("config/grooverr.db-wal");
    if wal.exists() {
        database.extend(std::fs::read(&wal).unwrap());
    }
    let database = String::from_utf8_lossy(&database);
    for secret in [
        "PLAYER-ID-SECRET-123",
        "PLAYER-ID-SECRET-789",
        "ALIAS-SECRET-456",
        "987654321",
        "123456789",
        "555555555",
    ] {
        assert!(!text.contains(secret), "{secret}: {text}");
        assert!(!log_text.contains(secret), "{secret}: {log_text}");
        assert!(!database.contains(secret), "{secret} in the database");
    }

    let asked = arrowcloud.requests().len();
    server
        .admin()
        .call(
            "UpdateIndexer",
            json!({"path": ARROWCLOUD, "indexer": {"enabled": false}, "update_mask": "enabled"}),
        )
        .await
        .unwrap();
    let off = server
        .member()
        .call(
            "GetPublicationStats",
            json!({"path": format!("{publication}/stats")}),
        )
        .await
        .unwrap();
    assert!(off.get("indexerStats").is_none(), "{off}");
    assert_eq!(arrowcloud.requests().len(), asked);
}

#[tokio::test]
async fn stats_count_seven_days_and_stop_at_one_thousand() {
    let now = jiff::Timestamp::now();
    let at = move |minutes: i64| {
        let time = now
            .checked_sub(jiff::SignedDuration::from_mins(minutes))
            .unwrap();
        format!("{time:.3}")
    };
    let old = at(7 * 24 * 60 + 10);
    let arrowcloud = FakeSite::start(move |path| {
        if path.starts_with("/packs?") {
            return Reply::ok(json!({
                "data": [{"id": 401, "name": "Alpha Pack", "simfileCount": 2, "popularity": 100.0,
                    "popularityUpdatedAt": "2026-12-29T07:00:00.000Z", "difficulty": null}],
                "meta": {"page": 1, "limit": 100, "total": 1, "totalPages": 1, "hasNextPage": false}
            }).to_string());
        }
        if path == "/pack/401/recent-plays?page=1&limit=100" {
            return Reply::ok(
                json!({
                    "data": [
                        {"chart": {"hash": "1111111111111111", "title": "One", "meter": 5}, "user": {"id": "a"}, "createdAt": at(10)},
                        {"chart": {"hash": "1111111111111111", "title": "One", "meter": 5}, "user": {"id": "b"}, "createdAt": at(20)},
                        {"chart": {"hash": "1111111111111111", "title": "One", "meter": 5}, "user": {"id": "c"}, "createdAt": old}
                    ],
                    "meta": {"hasNextPage": true}
                })
                .to_string(),
            );
        }
        Reply::status(404)
    })
    .await;
    let smo = FakeSite::start(smo_reply()).await;
    let server = stats_server(&arrowcloud, &smo).await;
    let publication = publication_path(&server, "Alpha Pack").await;
    let answer = server
        .member()
        .call(
            "GetPublicationStats",
            json!({"path": format!("{publication}/stats")}),
        )
        .await
        .unwrap();
    let stats = &answer["indexerStats"][0];
    assert_eq!(stats["charts"][0]["playCount"], 2, "{answer}");
    assert_eq!(stats["charts"][0]["playerCount"], 2, "{answer}");
    assert_eq!(
        arrowcloud
            .paths()
            .iter()
            .filter(|path| path.starts_with("/pack/401/recent-plays"))
            .count(),
        1
    );
}

#[tokio::test]
async fn stats_at_one_thousand_plays_start_at_the_oldest() {
    let now = jiff::Timestamp::now();
    let at = move |minutes: i64| {
        let time = now
            .checked_sub(jiff::SignedDuration::from_mins(minutes))
            .unwrap();
        format!("{time:.3}")
    };
    let expected_oldest = at(999);
    let arrowcloud = FakeSite::start(move |path| {
        if path.starts_with("/packs?") {
            return Reply::ok(json!({
                "data": [{"id": 401, "name": "Alpha Pack", "simfileCount": 2, "popularity": 100.0,
                    "popularityUpdatedAt": "2026-12-29T07:00:00.000Z", "difficulty": null}],
                "meta": {"page": 1, "limit": 100, "total": 1, "totalPages": 1, "hasNextPage": false}
            }).to_string());
        }
        if let Some(rest) = path.strip_prefix("/pack/401/recent-plays?page=") {
            let page = rest
                .split_once("&limit=100")
                .and_then(|(page, _)| page.parse::<i64>().ok())
                .unwrap_or(0);
            if (1..=10).contains(&page) {
                let first = (page - 1) * 100;
                let data = (0..100)
                    .map(|offset| {
                        let index = first + offset;
                        json!({
                            "chart": {"hash": "aaaaaaaaaaaaaaaa", "title": "One", "meter": 5},
                            "user": {"id": index % 2},
                            "createdAt": at(index)
                        })
                    })
                    .collect::<Vec<_>>();
                return Reply::ok(
                    json!({
                        "data": data,
                        "meta": {"hasNextPage": page < 20}
                    })
                    .to_string(),
                );
            }
        }
        Reply::status(404)
    })
    .await;
    let smo = FakeSite::start(smo_reply()).await;
    let server = stats_server(&arrowcloud, &smo).await;
    let publication = publication_path(&server, "Alpha Pack").await;
    let answer = server
        .member()
        .call(
            "GetPublicationStats",
            json!({"path": format!("{publication}/stats")}),
        )
        .await
        .unwrap();
    let stats = &answer["indexerStats"][0];
    assert_eq!(stats["charts"][0]["playCount"], 1000, "{answer}");
    assert_eq!(stats["charts"][0]["playerCount"], 2, "{answer}");
    let start: jiff::Timestamp = stats["startTime"].as_str().unwrap().parse().unwrap();
    let expected: jiff::Timestamp = expected_oldest.parse().unwrap();
    assert_eq!(start, expected);
    let asked = arrowcloud
        .paths()
        .iter()
        .filter(|path| path.starts_with("/pack/401/recent-plays"))
        .count();
    assert_eq!(asked, 10);
}

fn zenius_latest() -> String {
    r#"<html><body><table>
        <tr><td><a href="viewsimfile.php?simfileid=101" title="Latest Song / Artist One">Latest Song</a></td>
            <td><a href="viewsimfilecategory.php?categoryid=10">Pack One</a></td><td><span>5 hours ago</span></td></tr>
    </table></body></html>"#
        .to_owned()
}

fn zenius_listing() -> String {
    r#"<html><body><select><option value="0">Select</option>
        <option value="10">Pack One</option></select></body></html>"#
        .to_owned()
}

fn zenius_top(heading: &str, rows: &[(u64, &str, &str, u64, &str, &str)]) -> String {
    let rows = rows.iter().fold(String::new(), |mut out, row| {
        let (id, title, artist, category, pack, downloads) = row;
        let _ = write!(
            out,
            r#"<tr><td class="border"><a href="viewsimfile.php?simfileid={id}" title="{title} / {artist}">{title}</a></td><td class="border"><a href="viewsimfilecategory.php?categoryid={category}">{pack}</a></td><td class="border right">{downloads}</td></tr>"#
        );
        out
    });
    format!(
        r#"<html><body><table><tr><th colspan="3">{heading}</th></tr>{rows}</table></body></html>"#
    )
}

fn zenius_search(rows: &str) -> String {
    format!(r"<div><h2>Search Results</h2></div><table><tbody>{rows}</tbody></table>")
}

fn zenius_search_row(id: u64, title: &str, artist: &str, category: u64, pack: &str) -> String {
    format!(
        r#"<tr><td><a href="viewsimfile.php?simfileid={id}" title="{title} / {artist}">{title}</a></td>
        <td>2/4/6/8/-/-</td><td>-/5/7/-/-/-</td>
        <td><a href="viewsimfilecategory.php?categoryid={category}">{pack}</a></td></tr>"#
    )
}

fn zenius_category() -> String {
    r#"<html><body><h1>Pack One</h1>
        <a href="download.php?type=ddrpack&amp;categoryid=10" title="2.50mb - 3 downloads">Download Pack</a>
        <table><tr>
            <td><strong><a href="viewsimfile.php?simfileid=101" title="Latest Song / Artist One">Latest Song</a></strong></td>
            <td><a href="simfiles_getstepchart.php?simfileid=101&amp;difficulty=basic&amp;style=dance-single">4</a></td>
        </tr></table></body></html>"#
        .to_owned()
}

async fn zenius_site() -> FakeSite {
    let official = zenius_top(
        "Top Official Simfiles",
        &[(40, "Top Song", "Top Artist", 10, "Pack One", "48,920")],
    );
    let user = zenius_top(
        "Top User Simfiles",
        &[(41, "User Song", "User Artist", 10, "Pack One", "1,000")],
    );
    let search = zenius_search(&zenius_search_row(
        102,
        "Neon Song",
        "Neon Artist",
        10,
        "Pack One",
    ));
    FakeSite::start_asked(move |asked| {
        if asked.method == "POST" && asked.path == "/simfiles_search_ajax.php" {
            return Reply::ok(search.clone());
        }
        match asked.path.as_str() {
            "/simfiles.php?category=latest-user" => Reply::ok(zenius_latest()),
            "/simfiles.php?category=simfiles" => Reply::ok(zenius_listing()),
            "/simfiles.php?category=top-official" => Reply::ok(official.clone()),
            "/simfiles.php?category=top-user" => Reply::ok(user.clone()),
            "/viewsimfilecategory.php?categoryid=10" => Reply::ok(zenius_category()),
            "/viewsimfile.php?simfileid=101" => Reply::ok(
                r#"<html><body><h1>Latest Song / Artist One</h1>
                <a href="viewsimfilecategory.php?categoryid=10">Pack One</a>
                <table><tr><td>BPM</td><td>131</td></tr>
                <tr><td>Single Basic</td><td><span>Done - Level 4</span></td></tr></table></body></html>"#,
            ),
            _ => Reply::status(404),
        }
    })
    .await
}

#[tokio::test]
async fn songs_from_two_sites_join_and_download_by_the_first_release() {
    let smo = FakeSite::start(smo::smo_pack_site("Shared Pack", 1)).await;
    let etterna = etterna_site(
        vec![EtternaPack {
            id: 7,
            name: "Shared Pack".to_owned(),
            file_name: "Shared Pack.zip".to_owned(),
            song_count: 2,
            play_count: 10,
            size: "2.00 MB".to_owned(),
            songs: vec![
                json!({
                    "id": 21, "name": "First Song", "artist": "Artist One",
                    "author": "Charter One", "length": "1:52",
                    "min_bpm": "150", "max_bpm": "190",
                    "packs": [{"id": 7, "name": "Shared Pack"}]
                }),
                json!({
                    "id": 22, "name": "Second Song", "artist": "Artist Two",
                    "packs": [{"id": 7, "name": "Shared Pack"}]
                }),
            ],
        }],
        smo::sample_archive("Shared Pack"),
    )
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_sites = [
        ("etterna-online", etterna.url.clone()),
        ("stepmania-online", smo.url.clone()),
    ]
    .into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server
        .until(|| async {
            let answer = server
                .member()
                .call("ListPublications", json!({}))
                .await
                .unwrap();
            result_names(&answer) == ["Shared Pack"]
        })
        .await;
    let publication = publication_path(&server, "Shared Pack").await;
    let songs = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({"parent": publication, "filter": "song == null"}),
        )
        .await
        .unwrap();
    assert_eq!(
        result_names(&songs),
        ["First Song", "Second Song"],
        "{songs}"
    );
    let first = &songs["results"][0];
    let releases = first["releases"].as_array().unwrap();
    // Each site once, and no release of the whole pack.
    assert_eq!(releases.len(), 2, "{first}");
    for release in releases {
        assert!(
            release.as_str().unwrap().contains("/releases/song-"),
            "{first}"
        );
    }
    let second = &songs["results"][1];
    assert_eq!(second["artist"], "Artist Two", "{second}");

    let etterna_songs = || {
        etterna
            .paths()
            .into_iter()
            .filter(|path| path.starts_with("/api/packs/7/songs"))
            .count()
    };
    let smo_pages = || {
        smo.paths()
            .into_iter()
            .filter(|path| path == "/pack/1")
            .count()
    };
    assert_eq!(etterna_songs(), 1);
    assert_eq!(smo_pages(), 1);
    server
        .member()
        .call("ListPublicationSongs", json!({"parent": publication}))
        .await
        .unwrap();
    assert_eq!(etterna_songs(), 1);
    assert_eq!(smo_pages(), 1);

    let release = releases[0].as_str().unwrap();
    let done = download_release(&server, release).await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    let library = songs_in(&server.packs().join("Shared Pack"));
    assert_eq!(library, ["First Song"], "{library:?}");
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one full flow of the songs")]
async fn songs_in_ranking_search_link_and_loose_song_of_zenius() {
    let zenius = zenius_site().await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_sites = [("zenius-i-vanisher", zenius.url.clone())].into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server
        .until(|| async {
            let answer = server
                .member()
                .call("ListPublications", json!({}))
                .await
                .unwrap();
            result_names(&answer) == ["Pack One"]
        })
        .await;
    let ranking = format!("{ZENIUS}/rankings/top-official");
    let songs = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({
                "parent": "publications/-",
                "filter": format!(r#"in_ranking("{ranking}") && song == null"#)
            }),
        )
        .await
        .unwrap();
    assert_eq!(result_names(&songs), ["Top Song"], "{songs}");
    let missing = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({
                "parent": "publications/-",
                "filter": r#"in_ranking("indexers/zenius-i-vanisher/rankings/nope")"#
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(missing.reason, "NOT_FOUND", "{missing}");
    let wildcard = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({
                "parent": "publications/-",
                "filter": r#"in_ranking("indexers/-/rankings/-")"#
            }),
        )
        .await
        .unwrap();
    assert!(
        result_names(&wildcard).contains(&"Top Song".to_owned()),
        "{wildcard}"
    );
    let top = &songs["results"][0];
    assert_eq!(top["artist"], "Top Artist", "{top}");
    assert!(top.get("song").is_none(), "{top}");
    assert_eq!(
        top["releases"][0],
        format!("{ZENIUS}/releases/song-40"),
        "{top}"
    );
    assert_eq!(top["rankingEntries"][0]["displayName"], "Top Song", "{top}");
    assert_eq!(
        top["releasePreview"],
        format!("{ZENIUS}/releases/song-40/preview"),
        "{top}"
    );

    let searched = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({"parent": "publications/-", "filter": r#"search("neon")"#}),
        )
        .await
        .unwrap();
    assert_eq!(result_names(&searched), ["Neon Song"], "{searched}");
    let asked = zenius
        .paths()
        .iter()
        .filter(|path| *path == "/simfiles_search_ajax.php")
        .count();
    assert!(asked >= 2, "{:?}", zenius.paths());
    server
        .member()
        .call(
            "ListPublicationSongs",
            json!({"parent": "publications/-", "filter": r#"search("neon")"#}),
        )
        .await
        .unwrap();
    assert_eq!(
        zenius
            .paths()
            .iter()
            .filter(|path| *path == "/simfiles_search_ajax.php")
            .count(),
        asked
    );

    TestSong::new("Top Song")
        .with_artist("Top Artist")
        .write(&server.packs().join("Pack One"));
    server.refresh().await;
    let linked = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({
                "parent": "publications/-",
                "filter": format!(r#"in_ranking("{ranking}") && song != null"#)
            }),
        )
        .await
        .unwrap();
    assert_eq!(result_names(&linked), ["Top Song"], "{linked}");
    assert!(
        linked["results"][0]["song"]
            .as_str()
            .unwrap()
            .starts_with("packs/"),
        "{linked}"
    );
    let unlinked = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({
                "parent": "publications/-",
                "filter": format!(r#"in_ranking("{ranking}") && song == null"#)
            }),
        )
        .await
        .unwrap();
    assert!(result_names(&unlinked).is_empty(), "{unlinked}");
}

#[tokio::test]
async fn a_site_down_keeps_the_songs_of_the_other_and_is_named() {
    let smo = FakeSite::start(smo::smo_pack_site("Shared Pack", 1)).await;
    let smo_url = smo.url.clone();
    let etterna = etterna_site(
        vec![EtternaPack {
            id: 7,
            name: "Shared Pack".to_owned(),
            file_name: "Shared Pack.zip".to_owned(),
            song_count: 1,
            play_count: 10,
            size: "2.00 MB".to_owned(),
            songs: vec![json!({
                "id": 21, "name": "Only Etterna", "artist": "Artist",
                "packs": [{"id": 7, "name": "Shared Pack"}]
            })],
        }],
        Vec::new(),
    )
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_sites = [
        ("etterna-online", etterna.url.clone()),
        ("stepmania-online", smo.url.clone()),
    ]
    .into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server
        .until(|| async {
            let answer = server
                .member()
                .call("ListPublications", json!({}))
                .await
                .unwrap();
            result_names(&answer) == ["Shared Pack"]
        })
        .await;
    let down = FakeSite::start(|_| Reply::status(503)).await;
    let down_url = down.url.clone();
    let server = server
        .started_again_with(move |config| {
            config.catalogue = true;
            config.indexer_sites = [
                ("etterna-online", down_url.clone()),
                ("stepmania-online", smo_url.clone()),
            ]
            .into();
        })
        .await;
    let publication = publication_path(&server, "Shared Pack").await;
    let answer = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({"parent": publication, "filter": "song == null"}),
        )
        .await
        .unwrap();
    assert!(
        result_names(&answer).contains(&"First Song".to_owned()),
        "{answer}"
    );
    // The other sites have no saved list either, but this pack is not from them.
    assert_eq!(
        answer["unreachable"],
        json!(["indexers/etterna-online"]),
        "{answer}"
    );
}

#[tokio::test]
async fn one_title_joins_across_sites_but_two_artists_on_one_site_stay_two() {
    let smo_rows = [
        smo::SmoRow {
            id: 91,
            title: "Other Artist Song",
            artist: Some("onoken"),
            length: "1:00",
            bpm: "120",
            credit: "",
            styles: "dance-single",
            meters: "5",
        },
        smo::SmoRow {
            id: 92,
            title: "Soda Pop",
            artist: Some("Three"),
            length: "1:00",
            bpm: "120",
            credit: "",
            styles: "dance-single",
            meters: "5",
        },
    ];
    let smo_site = FakeSite::start(smo::handler(SiteData {
        pack_list: smo::pack_list(&[(1, "Join Pack", 2, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Join Pack", 2, 1000, 2026, 12, 1)]),
        pages: vec![(
            "/pack/1".to_owned(),
            smo::smo_pack_page("Join Pack", &smo_rows),
        )],
        ..SiteData::default()
    }))
    .await;
    let etterna = etterna_site(
        vec![EtternaPack {
            id: 7,
            name: "Join Pack".to_owned(),
            file_name: "Join Pack.zip".to_owned(),
            song_count: 3,
            play_count: 10,
            size: "2.00 MB".to_owned(),
            songs: vec![
                json!({"id": 21, "name": "Other Artist Song", "artist": "Junk", "packs": [{"id": 7, "name": "Join Pack"}]}),
                json!({"id": 22, "name": "Soda Pop", "artist": "One", "packs": [{"id": 7, "name": "Join Pack"}]}),
                json!({"id": 23, "name": "Soda Pop", "artist": "Two", "packs": [{"id": 7, "name": "Join Pack"}]}),
            ],
        }],
        Vec::new(),
    )
    .await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = test_config(folder.path());
    config.catalogue = true;
    config.indexer_sites = [
        ("etterna-online", etterna.url.clone()),
        ("stepmania-online", smo_site.url.clone()),
    ]
    .into();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server
        .until(|| async {
            let answer = server
                .member()
                .call("ListPublications", json!({}))
                .await
                .unwrap();
            result_names(&answer) == ["Join Pack"]
        })
        .await;
    let publication = publication_path(&server, "Join Pack").await;
    let answer = server
        .member()
        .call(
            "ListPublicationSongs",
            json!({"parent": publication, "filter": "song == null"}),
        )
        .await
        .unwrap();
    let songs = answer["results"].as_array().unwrap();
    assert_eq!(songs.len(), 3, "{answer}");
    let other = songs
        .iter()
        .filter(|song| song["displayName"] == "Other Artist Song")
        .collect::<Vec<_>>();
    assert_eq!(other.len(), 1, "{answer}");
    assert_eq!(other[0]["artist"], "Junk", "{other:?}");
    let soda = songs
        .iter()
        .filter(|song| song["displayName"] == "Soda Pop")
        .collect::<Vec<_>>();
    assert_eq!(soda.len(), 2, "{answer}");
    let mut artists = soda
        .iter()
        .map(|song| song["artist"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    artists.sort();
    assert_eq!(artists, ["One", "Two"], "{answer}");
}
