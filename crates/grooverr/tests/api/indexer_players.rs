//! The players of sites: to find, choose and read them (ADR-0046).

use std::time::Duration;

use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::support::{
    TestServer,
    arrowcloud::{Cloud, CloudPlay, CloudPlayer, INDEXER},
    config,
    files::download_release,
    site::FakeSite,
    smo,
    songs::song_zip,
};

const BOB: &str = "indexers/arrowcloud/players/b0b";
const EVE: &str = "indexers/arrowcloud/players/e5e";
const HASH: &str = "1111111111111111";
const OTHER: &str = "2222222222222222";
/// 2026-12-30.
const DAY_MS: i64 = 1_798_588_800_000;

/// A site with Bob, who has five plays, and Eve, who has one.
async fn cloud() -> Cloud {
    let plays = (1..=5).map(|id| {
        let hash = if id == 3 { OTHER } else { HASH };
        CloudPlay::new(id, hash, DAY_MS + i64::try_from(id).unwrap() * 60_000)
    });
    let mut plays = plays.collect::<Vec<_>>();
    plays[3].judgments = None;
    Cloud::start(vec![
        CloudPlayer {
            id: "b0b",
            alias: "Bob",
            plays,
        },
        CloudPlayer {
            id: "e5e",
            alias: "Eve Bobson",
            plays: vec![CloudPlay::new(9, HASH, DAY_MS)],
        },
    ])
    .await
}

async fn server_with(cloud: &Cloud, catalogue: bool) -> TestServer {
    let folder = tempfile::tempdir().unwrap();
    let mut config = config(folder.path());
    config.indexer_sites = [("arrowcloud", cloud.site.url.clone())].into();
    config.catalogue = catalogue;
    config.join_pause = Duration::from_millis(10);
    TestServer::with(start(config).await.unwrap(), folder).await
}

async fn monitor(server: &TestServer, path: &str, monitored: bool) -> Json {
    let request = json!({"path": path, "indexer_player": {"monitored": monitored}});
    server
        .editor()
        .call("UpdateIndexerPlayer", request)
        .await
        .unwrap()
}

/// Waits until all plays of the player are read.
async fn read(server: &TestServer, path: &str) -> Json {
    let get = async || server.call("GetIndexerPlayer", json!({"path": path})).await;
    server
        .until(async || get().await["state"] == "ACTIVE")
        .await;
    get().await
}

async fn plays(server: &TestServer, parent: &str) -> Vec<String> {
    let request = json!({"parent": parent, "max_page_size": 1000});
    let plays = server.list("ListIndexerPlays", request).await;
    let id = |play: &Json| {
        let path = play["path"].as_str().unwrap();
        path.rsplit_once('/').unwrap().1.to_owned()
    };
    plays.iter().map(id).collect()
}

/// How many rows the database has of players of sites, and of their plays.
async fn rows(server: &TestServer) -> (i64, i64) {
    let count = server.running.app.db.read(|conn| {
        let sql =
            "SELECT (SELECT count(*) FROM indexer_player), (SELECT count(*) FROM indexer_play)";
        Ok(conn.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?)
    });
    count.await.unwrap()
}

#[tokio::test]
async fn discovery_ac31_a_search_saves_nobody() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    let search = json!({"parent": "indexers/-", "filter": r#"search("bob")"#});
    let found = server.call("ListIndexerPlayers", search.clone()).await;
    let players = found["results"].as_array().unwrap();
    assert_eq!(players.len(), 2, "{found}");
    assert_eq!(players[0]["path"], BOB, "the exact name is first");
    assert_eq!(players[0]["playCount"], 5);
    assert_eq!(players[0]["monitored"], false);
    assert!(players[0].get("state").is_none());
    let one = server.call("GetIndexerPlayer", json!({"path": BOB})).await;
    assert_eq!(
        (&one["displayName"], &one["regionCode"]),
        (&json!("Bob"), &json!("SE"))
    );
    assert_eq!(one["siteUrl"], "https://arrowcloud.dance/user/b0b");
    assert_eq!(rows(&server).await, (0, 0));
    let all = json!({"parent": "indexers/-"});
    assert_eq!(
        server.list("ListIndexerPlayers", all).await,
        Vec::<Json>::new()
    );

    cloud.set_down(true);
    let failed = server.call("ListIndexerPlayers", search).await;
    assert_eq!(failed["unreachable"], json!([INDEXER]));
}

#[tokio::test]
async fn discovery_ac34_each_play_once_and_the_last_first() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    let chosen = monitor(&server, BOB, true).await;
    assert_eq!(
        (&chosen["state"], &chosen["monitored"]),
        (&json!("CREATING"), &json!(true))
    );
    let player = read(&server, BOB).await;
    assert!(player["readTime"].is_string());
    assert_eq!(plays(&server, BOB).await, ["5", "4", "3", "2", "1"]);
    assert_eq!(plays(&server, "indexers/-/players/-").await.len(), 5);
    let bare = server
        .call("GetIndexerPlay", json!({"path": format!("{BOB}/plays/4")}))
        .await;
    assert!(bare.get("scorePercent").is_none(), "{bare}");
    assert_eq!(bare["unresolvedChart"], HASH);
    assert_eq!(bare["receiveTime"], "2026-12-30T00:04:00Z");
    let full = server
        .call("GetIndexerPlay", json!({"path": format!("{BOB}/plays/5")}))
        .await;
    assert_eq!(
        (&full["scorePercent"], &full["level"]),
        (&json!(95.5), &json!(9))
    );
    let unread = json!({"parent": EVE});
    assert_eq!(
        server.call_err("ListIndexerPlays", unread).await.reason,
        "NOT_FOUND"
    );
}

#[tokio::test]
async fn discovery_ac32_a_player_that_nobody_chooses_leaves_nothing() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    let (ann, _) = server.player("Ann", "users/member").await;
    monitor(&server, BOB, true).await;
    let link = json!({"path": ann, "player": {"indexer_players": [BOB]}});
    let linked = server.call("UpdatePlayer", link).await;
    assert_eq!(linked["indexerPlayers"], json!([BOB]));
    read(&server, BOB).await;
    let left = monitor(&server, BOB, false).await;
    assert_eq!(left["state"], "ACTIVE", "Ann still needs them");
    assert_eq!(rows(&server).await, (1, 5));
    let unlink = json!({"path": ann, "player": {}, "update_mask": "indexerPlayers"});
    let unlinked = server.call("UpdatePlayer", unlink).await;
    assert!(unlinked.get("indexerPlayers").is_none());
    assert_eq!(rows(&server).await, (0, 0));
}

#[tokio::test]
async fn discovery_ac33_a_player_is_read_once_a_day() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    monitor(&server, BOB, true).await;
    read(&server, BOB).await;
    let pages = cloud.pages_of("b0b");
    let site = cloud.site.url.clone();
    let server = server
        .started_again_with(|config| config.indexer_sites = [("arrowcloud", site)].into())
        .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(cloud.pages_of("b0b"), pages, "not by itself");

    cloud.add("b0b", CloudPlay::new(6, HASH, DAY_MS + 3_600_000));
    let refreshed = server
        .call("RefreshIndexerPlayer", json!({"path": BOB}))
        .await;
    assert_eq!(refreshed["state"], "UPDATING");
    read(&server, BOB).await;
    assert_eq!(plays(&server, BOB).await[0], "6");
    // The first page has one play that is new and one from before. The play of the last reading itself is not older than it.
    assert!(
        cloud.pages_of("b0b") <= pages + 2,
        "it stops at what it knows"
    );
    let unread = json!({"path": EVE});
    let failure = server.call_err("RefreshIndexerPlayer", unread).await;
    assert_eq!(failure.reason, "INVALID_FIELD");
}

#[tokio::test]
async fn players_ac20_a_stop_loses_no_play() {
    for first_stop in 0..3 {
        for second_stop in 0..3 {
            let cloud = cloud().await;
            let server = server_with(&cloud, false).await;
            monitor(&server, BOB, true).await;
            read(&server, BOB).await;
            monitor(&server, BOB, false).await;

            cloud.set_pages_left(Some(first_stop + 1));
            monitor(&server, BOB, true).await;
            let site = cloud.site.url.clone();
            let again = async |server: TestServer| {
                let asked = cloud.site.paths().len();
                server
                    .until(async || cloud.site.paths().len() > asked)
                    .await;
                let site = site.clone();
                let start = |config: &mut grooverr::server::config::Config| {
                    config.indexer_sites = [("arrowcloud", site)].into();
                };
                server.started_again_with(start).await
            };
            let server = again(server).await;
            cloud.set_pages_left(None);
            read(&server, BOB).await;
            assert_eq!(
                plays(&server, BOB).await,
                ["5", "4", "3", "2", "1"],
                "{first_stop}"
            );

            // Three pages of new plays, and a stop between them.
            for id in 11..=15 {
                let time = DAY_MS + i64::try_from(id).unwrap() * 3_600_000;
                cloud.add("b0b", CloudPlay::new(id, HASH, time));
            }
            cloud.set_pages_left(Some(second_stop));
            server
                .call("RefreshIndexerPlayer", json!({"path": BOB}))
                .await;
            let server = again(server).await;
            cloud.set_pages_left(None);
            read(&server, BOB).await;
            let found = plays(&server, BOB).await;
            let wanted = ["15", "14", "13", "12", "11", "5", "4", "3", "2", "1"];
            assert_eq!(found, wanted, "{first_stop} {second_stop}");
        }
    }
}

#[tokio::test]
async fn players_ac21_a_site_gets_no_key_and_no_play() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    let (ann, _) = server.player("Ann", "users/member").await;
    let link = json!({"path": ann, "player": {"indexer_players": [BOB]}});
    server.call("UpdatePlayer", link).await;
    read(&server, BOB).await;
    let asked = cloud.site.asked();
    assert_ne!(asked, []);
    for asked in asked {
        assert_eq!((asked.method.as_str(), asked.body.as_str()), ("GET", ""));
        let headers = asked.headers.to_lowercase();
        assert!(!headers.contains("authorization") && !headers.contains("cookie"));
        assert!(!headers.contains("ann"));
    }
}

#[tokio::test]
async fn a_play_that_is_deleted_on_the_site_goes_away() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    monitor(&server, BOB, true).await;
    read(&server, BOB).await;
    cloud.delete(2);
    // All plays are read again once a week at most.
    server
        .call("RefreshIndexerPlayer", json!({"path": BOB}))
        .await;
    read(&server, BOB).await;
    assert_eq!(plays(&server, BOB).await.len(), 5);
    let caller = grooverr::server::caller::Caller::server();
    let old = server.running.app.db.write(&caller, |tx, _| {
        let sql = "UPDATE indexer_player SET full_read_time = '2026-01-01T00:00:00.000Z'";
        Ok(tx.execute(sql, [])?)
    });
    old.await.unwrap();
    server
        .call("RefreshIndexerPlayer", json!({"path": BOB}))
        .await;
    read(&server, BOB).await;
    assert_eq!(plays(&server, BOB).await, ["5", "4", "3", "1"]);
}

#[tokio::test]
async fn a_player_that_is_gone_from_the_site_keeps_the_plays() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    monitor(&server, BOB, true).await;
    read(&server, BOB).await;
    cloud.remove_player("b0b");
    server
        .call("RefreshIndexerPlayer", json!({"path": BOB}))
        .await;
    let get = async || server.call("GetIndexerPlayer", json!({"path": BOB})).await;
    server
        .until(async || get().await["state"] == "FAILED")
        .await;
    assert_eq!(
        get().await["problems"][0]["reason"],
        "INDEXER_PLAYER_MISSING"
    );
    assert_eq!(plays(&server, BOB).await.len(), 5);
    let issues = server.list("ListHealthIssues", json!({})).await;
    assert!(
        issues.iter().any(|issue| issue["resource"] == BOB),
        "{issues:?}"
    );
    let indexer = server.call("GetIndexer", json!({"path": INDEXER})).await;
    assert_eq!(indexer["state"], "ACTIVE", "the site itself works");
}

#[tokio::test]
async fn an_indexer_that_is_off_reads_nobody() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    let set = async |enabled: bool| {
        let request = json!({"path": INDEXER, "indexer": {"enabled": enabled}});
        server.admin().call("UpdateIndexer", request).await.unwrap();
    };
    monitor(&server, BOB, true).await;
    read(&server, BOB).await;
    set(false).await;
    let pages = cloud.pages_of("b0b");
    server
        .call("RefreshIndexerPlayer", json!({"path": BOB}))
        .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(cloud.pages_of("b0b"), pages);
    let all = json!({"parent": "indexers/-"});
    assert_eq!(
        server.list("ListIndexerPlayers", all).await,
        Vec::<Json>::new()
    );
    let of_all = plays(&server, "indexers/-/players/-").await;
    assert_eq!(of_all, Vec::<String>::new());
    assert_eq!(plays(&server, BOB).await.len(), 5, "what was read stays");
    set(true).await;
    read(&server, BOB).await;
    assert!(cloud.pages_of("b0b") > pages);
}

#[tokio::test]
async fn who_can_choose_a_player() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    server.player("Ann", "users/member").await;
    let (zoe, _) = server.player("Zoe", "users/editor").await;
    let request = json!({"path": BOB, "indexer_player": {"monitored": true}});
    let failure = server.call_err("UpdateIndexerPlayer", request).await;
    assert_eq!(failure.reason, "ROLE_TOO_LOW");
    let other = json!({"path": zoe, "player": {"indexer_players": [BOB]}});
    let failure = server.call_err("UpdatePlayer", other).await;
    assert_eq!(failure.reason, "ROLE_TOO_LOW");
    let own = |paths: Json| json!({"path": "players/me", "player": {"indexer_players": paths}});
    let failure = server
        .call_err("UpdatePlayer", own(json!([BOB, EVE])))
        .await;
    assert_eq!(failure.reason, "INVALID_FIELD", "{failure}");
    let nobody = format!("{INDEXER}/players/nobody");
    let failure = server.call_err("UpdatePlayer", own(json!([nobody]))).await;
    assert_eq!(failure.reason, "NOT_FOUND", "{failure}");
    let other_site = "indexers/stepmania-online/players/b0b";
    let failure = server
        .call_err("GetIndexerPlayer", json!({"path": other_site}))
        .await;
    assert_eq!(failure.reason, "NOT_FOUND", "{failure}");
    assert_eq!(rows(&server).await, (0, 0));
}

/// The hash of the chart of `TestSong`.
const TEST_SONG: &str = "995f5aeb1187a4a4";

/// A site with files, whose only pack is the one of `ArrowCloud`.
async fn files_site() -> FakeSite {
    FakeSite::start(smo::handler(smo::SiteData {
        pack_list: smo::pack_list(&[(1, "Cloud Pack", 3, 1000, "null")]),
        details: smo::details(&[smo::detail_row(1, "Cloud Pack", 3, 1000, 2026, 12, 1)]),
        archive: song_zip("Cloud Pack", &["Cloud Song 0"]),
        ..smo::SiteData::default()
    }))
    .await
}

#[tokio::test]
async fn discovery_ac30_ac35_from_a_play_to_the_song_in_the_library() {
    let cloud = cloud().await;
    cloud.set_pack(&[TEST_SONG, HASH, OTHER]);
    cloud.add("e5e", CloudPlay::new(10, TEST_SONG, DAY_MS + 7_200_000));
    let files = files_site().await;
    let folder = tempfile::tempdir().unwrap();
    let mut config = config(folder.path());
    let sites = [("arrowcloud", &cloud.site), ("stepmania-online", &files)];
    config
        .indexer_sites
        .extend(sites.map(|(id, site)| (id, site.url.clone())));
    config.catalogue = true;
    config.join_pause = Duration::from_millis(10);
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    for player in [BOB, EVE] {
        monitor(&server, player, true).await;
        read(&server, player).await;
    }
    let songs = async |filter: &str| {
        let request = json!({"parent": "publications/-", "filter": filter});
        let songs = server.list("ListPublicationSongs", request).await;
        let title = |song: &Json| song["displayName"].as_str().unwrap().to_owned();
        songs.iter().map(title).collect::<Vec<_>>()
    };
    let by = |player: &str| format!(r#"played_by("{player}")"#);
    server
        .until(async || songs(&by(BOB)).await.len() == 2)
        .await;
    assert_eq!(
        songs(&by(BOB)).await,
        ["Cloud Song 1", "Cloud Song 2"],
        "the last one first"
    );
    assert_eq!(songs(&by(EVE)).await, ["Cloud Song 0", "Cloud Song 1"]);
    let all = by("indexers/-/players/-");
    assert_eq!(
        songs(&all).await,
        ["Cloud Song 0", "Cloud Song 1", "Cloud Song 2"]
    );
    let packs = server
        .list("ListPublications", json!({"filter": all}))
        .await;
    assert_eq!(packs.len(), 1);
    let nobody = json!({"filter": by(&format!("{INDEXER}/players/nobody"))});
    let failure = server.call_err("ListPublications", nobody).await;
    assert_eq!(failure.reason, "NOT_FOUND");

    let play = json!({"path": format!("{EVE}/plays/10")});
    let before = server.call("GetIndexerPlay", play.clone()).await;
    assert_eq!(before["unresolvedChart"], TEST_SONG);
    let song = json!({"path": before["publicationSong"]});
    let song = server.call("GetPublicationSong", song).await;
    assert_eq!(
        song["displayName"], "Cloud Song 0",
        "the play names the same song as the catalogue"
    );
    download_release(&server, song["releases"][0].as_str().unwrap()).await;
    server.refresh().await;
    let after = server.call("GetIndexerPlay", play).await;
    assert_eq!(after["chart"], format!("charts/{TEST_SONG}"));
    assert!(
        after["song"].as_str().unwrap().starts_with("packs/"),
        "{after}"
    );
}

#[tokio::test]
async fn a_reading_of_a_player_is_a_job_that_says_if_somebody_asked() {
    let cloud = cloud().await;
    let server = server_with(&cloud, false).await;
    let jobs = async || {
        let filter = r#"type == "INDEXER_REFRESH" && state == "SUCCEEDED""#;
        server.list("ListJobs", json!({"filter": filter})).await
    };
    monitor(&server, BOB, true).await;
    read(&server, BOB).await;
    server.until(async || jobs().await.len() == 1).await;
    let first = jobs().await.remove(0);
    assert_eq!(
        (&first["resource"], &first["requested"]),
        (&json!(INDEXER), &json!(false))
    );

    server
        .editor()
        .call("RefreshIndexerPlayer", json!({"path": BOB}))
        .await
        .unwrap();
    server.until(async || jobs().await.len() == 2).await;
    assert_eq!(jobs().await[0]["requested"], true);
}
