//! One play from the file of the game and the copy on a site (ADR-0048).

use std::{path::PathBuf, time::Duration};

use deadsync_judge::ScoreFile;
use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::support::{
    self, TestServer,
    arrowcloud::{Cloud, CloudPlay, CloudPlayer, SITE},
    config, itgmania,
    songs::TestSong,
};

const ANN: &str = "sites/arrowcloud/profiles/a44";
const HASH: &str = "1111111111111111";
const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
/// 2026-12-30.
const DAY_MS: i64 = 1_798_588_800_000;

/// A player here, and the same person on a site.
struct Setup {
    server: TestServer,
    cloud: Cloud,
    player: String,
    folder: PathBuf,
}

/// A file with the same judgments as `CloudPlay::new`.
fn score(played_at_ms: i64) -> ScoreFile {
    ScoreFile {
        played_at_ms,
        score_percent: 95.5,
        grade: "Tier05",
        judgments: [100, 20, 5, 2, 1, 3],
        holds: [8, 10],
        rolls: [1, 2],
        mines: [3, 4],
        hands: 5,
        ..ScoreFile::default()
    }
}

impl Setup {
    async fn new(plays: Vec<CloudPlay>) -> Self {
        let id = "a44";
        let alias = "Ann";
        let cloud = Cloud::start(vec![CloudPlayer { id, alias, plays }]).await;
        let folder = tempfile::tempdir().unwrap();
        let mut config = config(folder.path());
        let site = cloud.site.url.clone();
        config.site_urls.insert("arrowcloud", site);
        let server = TestServer::with(start(config).await.unwrap(), folder).await;
        let (player, folder) = server.player("Ann", "users/member").await;
        Self {
            server,
            cloud,
            player,
            folder,
        }
    }

    async fn write(&self, score: &ScoreFile) -> PathBuf {
        let file = deadsync_judge::write_score(&self.folder, HASH, score).unwrap();
        self.server.read_small_folders().await;
        file
    }

    async fn link(&self, paths: &[&str]) {
        let request = json!({
            "path": self.player,
            "player": {"site_profiles": paths},
            "update_mask": "siteProfiles",
        });
        self.server.call("UpdatePlayer", request).await;
        if !paths.is_empty() {
            self.wait_read().await;
        }
    }

    async fn wait_read(&self) {
        let state = async || {
            let player = json!({"path": ANN});
            self.server.call("GetSiteProfile", player).await["state"].clone()
        };
        self.server.until(async || state().await == "ACTIVE").await;
    }

    async fn refresh(&self) {
        let player = json!({"path": ANN});
        self.server.call("RefreshSiteProfile", player).await;
        self.wait_read().await;
    }

    async fn plays(&self) -> Vec<Json> {
        let request = json!({"parent": self.player});
        self.server.list("ListPlays", request).await
    }

    /// Waits for this many plays. The worker makes them after the reading.
    async fn until(&self, count: usize) -> Vec<Json> {
        self.server
            .until(async || self.plays().await.len() == count)
            .await;
        self.plays().await
    }

    /// Waits until the worker has nothing more to do.
    async fn settled(&self) {
        let left = async || {
            let count = |conn: &rusqlite::Connection| {
                let sql = "SELECT count(*) FROM changed_chart";
                Ok(conn.query_row(sql, [], |row| row.get::<_, i64>(0))?)
            };
            self.server.running.app.db.read(count).await.unwrap()
        };
        self.server.until(async || left().await == 0).await;
    }

    async fn delete(&self, play: &Json) {
        let request = json!({"path": play["path"]});
        self.server.call("DeletePlay", request).await;
    }
}

/// If the game has a file of the play.
fn is_from_game(play: &Json) -> bool {
    play["games"] == json!([support::game()])
}

#[tokio::test]
async fn players_ac16_ac17_the_file_first_and_then_the_site() {
    let setup = Setup::new(vec![CloudPlay::new(1, HASH, DAY_MS + 5 * SECOND)]).await;
    setup.write(&score(DAY_MS)).await;
    let before = setup.plays().await;
    assert!(is_from_game(&before[0]));
    assert!(before[0].get("receiveTime").is_none());
    setup.link(&[ANN]).await;
    setup.settled().await;
    let after = setup.plays().await;
    assert_eq!(after.len(), 1);
    assert_eq!(after[0]["path"], before[0]["path"]);
    assert_eq!(after[0]["sites"], json!([SITE]));
    assert_eq!(after[0]["playTime"], "2026-12-30T00:00:00Z");
    assert_eq!(after[0]["receiveTime"], "2026-12-30T00:00:05Z");
    assert_eq!(
        after[0]["judgments"]["hitHandCount"], 5,
        "the values of the file"
    );
}

#[tokio::test]
async fn existing_library_ac14_a_play_in_two_games_and_on_a_site() {
    // That of the chart of `TestSong`.
    let hash = "995f5aeb1187a4a4";
    let setup = Setup::new(vec![CloudPlay::new(1, hash, DAY_MS + 5 * SECOND)]).await;
    let server = &setup.server;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    deadsync_judge::write_score(&setup.folder, hash, &score(DAY_MS)).unwrap();

    // The same one in another game, which has only the sum of the holds and rolls.
    let data = server.folder().join("others/itgmania");
    let same = itgmania::Score {
        holds: [9, 3],
        rolls: 1,
        ..itgmania::Score::default()
    };
    itgmania::write_profile(&data, "0123456789abcdef", &[same], &[]);
    let game = json!({"type": "ITGMANIA", "directory": data, "time_zone": "Europe/Stockholm"});
    let game = server.admin().call("CreateGame", json!({"game": game}));
    let game = game.await.unwrap();
    let profiles = json!({"parent": game["path"]});
    let profile = &server.list("ListGameProfiles", profiles).await[0];
    let joined = json!({"path": profile["path"], "game_profile": {"player": setup.player}, "update_mask": "player"});
    let joined = server.editor().call("UpdateGameProfile", joined).await;
    joined.unwrap();
    setup.link(&[ANN]).await;
    setup.settled().await;

    let plays = setup.plays().await;
    assert_eq!(plays.len(), 1, "{plays:?}");
    assert_eq!(plays[0]["games"], json!([support::game(), game["path"]]));
    assert_eq!(plays[0]["sites"], json!([SITE]));
}

#[tokio::test]
async fn players_ac17_ac22_the_site_first_and_then_the_file() {
    let setup = Setup::new(vec![CloudPlay::new(1, HASH, DAY_MS + 5 * SECOND)]).await;
    setup.link(&[ANN]).await;
    let before = setup.until(1).await;
    assert!(!is_from_game(&before[0]));
    assert!(before[0].get("playTime").is_none());
    // The library does not have this song, so the title is that of the site.
    assert_eq!(before[0]["displayName"], "Song");
    let request = json!({"parent": setup.player, "filter": r#"display_name == "Song""#});
    assert_eq!(setup.server.list("ListPlays", request).await.len(), 1);
    assert_eq!(before[0]["receiveTime"], "2026-12-30T00:00:05Z");
    assert_eq!(before[0]["unresolvedChart"], HASH);
    assert_eq!(before[0]["judgments"]["missCount"], 3);
    let stats = json!({"path": format!("{}/stats", setup.player)});
    let stats = setup.server.call("GetPlayerStats", stats).await;
    assert_eq!(stats["lastPlayTime"], "2026-12-30T00:00:05Z");

    setup.write(&score(DAY_MS)).await;
    let after = setup.plays().await;
    assert_eq!(after.len(), 1, "there is never a second play");
    assert!(is_from_game(&after[0]));
    assert_ne!(
        after[0]["path"], before[0]["path"],
        "it has the ID of the file"
    );
}

#[tokio::test]
async fn players_ac17_two_equal_plays_in_a_row_stay_two() {
    let second = DAY_MS + 3 * MINUTE;
    let setup = Setup::new(vec![
        CloudPlay::new(1, HASH, DAY_MS + 5 * SECOND),
        CloudPlay::new(2, HASH, second + 5 * SECOND),
        CloudPlay {
            score: "95.51",
            judgments: Some([101, 19, 5, 2, 1, 3]),
            ..CloudPlay::new(3, HASH, second + 6 * SECOND)
        },
        CloudPlay {
            judgments: None,
            ..CloudPlay::new(4, HASH, second + 7 * SECOND)
        },
    ])
    .await;
    setup.write(&score(DAY_MS)).await;
    setup.write(&score(second)).await;
    setup.link(&[ANN]).await;
    setup.settled().await;
    let plays = setup.plays().await;
    let games = plays.iter().map(|play| &play["games"]);
    assert_eq!(
        games.collect::<Vec<_>>(),
        [
            &json!(null),
            &json!([support::game()]),
            &json!([support::game()])
        ],
        "the last first"
    );
    let times = plays.iter().map(|play| play["receiveTime"].as_str());
    let times = times.collect::<Vec<_>>();
    assert_eq!(times[1], Some("2026-12-30T00:03:05Z"));
    assert_eq!(times[2], Some("2026-12-30T00:00:05Z"));
    let of_site = json!({"parent": setup.player, "filter": "games.size() == 0"});
    assert_eq!(
        setup.server.list("ListPlays", of_site).await,
        [plays[0].clone()]
    );
    let on = json!({"parent": setup.player, "filter": format!("\"{SITE}\" in sites")});
    assert_eq!(setup.server.list("ListPlays", on).await.len(), 3);
}

/// How long after each dance the site got it, and if that is one play.
#[tokio::test]
async fn players_ac16_a_play_that_was_sent_late() {
    let cases = [
        ("the clock of the site is behind", -MINUTE, true),
        ("at once", SECOND, true),
        ("the game tried again for a minute", 65 * SECOND, true),
        ("sent by hand", 9 * MINUTE, true),
        ("too late to be sure", 11 * MINUTE, false),
    ];
    let danced = |case: usize| DAY_MS + i64::try_from(case).unwrap() * 60 * MINUTE;
    let received = cases.iter().enumerate().map(|(case, (_, late, _))| {
        CloudPlay::new(u64::try_from(case).unwrap(), HASH, danced(case) + late)
    });
    let setup = Setup::new(received.collect()).await;
    for case in 0..cases.len() {
        setup.write(&score(danced(case))).await;
    }
    setup.link(&[ANN]).await;
    setup.settled().await;
    let plays = setup.plays().await;
    for (case, (name, _, one)) in cases.iter().enumerate() {
        let time = jiff::Timestamp::from_millisecond(danced(case)).unwrap();
        let of_file = |play: &&Json| play["playTime"] == time.to_string();
        let play = plays.iter().find(of_file).unwrap();
        assert_eq!(play.get("receiveTime").is_some(), *one, "{name}");
    }
    // The one that was too late shows twice, and a user can delete the copy.
    assert_eq!(plays.len(), cases.len() + 1);
    let copy = plays.iter().find(|play| !is_from_game(play));
    setup.delete(copy.unwrap()).await;
    setup.refresh().await;
    setup.settled().await;
    let left = setup.plays().await;
    assert_eq!(left.len(), cases.len());
    assert!(left.iter().all(is_from_game));
}

#[tokio::test]
async fn players_ac16_ac17_a_play_that_was_never_sent() {
    // The first of two equal plays was lost, and the site has a failed play without a result.
    let (second, failed) = (DAY_MS + 3 * MINUTE, DAY_MS + 6 * MINUTE);
    let setup = Setup::new(vec![
        CloudPlay::new(1, HASH, second + SECOND),
        CloudPlay {
            judgments: None,
            ..CloudPlay::new(2, HASH, failed + SECOND)
        },
    ])
    .await;
    setup.write(&score(DAY_MS)).await;
    setup.write(&score(second)).await;
    let fail = ScoreFile {
        grade: "Failed",
        fail_seconds: Some(30.0),
        ..score(failed)
    };
    setup.write(&fail).await;
    setup.link(&[ANN]).await;
    setup.settled().await;
    let plays = setup.plays().await;
    let times = plays.iter().map(|play| play["receiveTime"].as_str());
    assert_eq!(
        times.collect::<Vec<_>>(),
        [None, Some("2026-12-30T00:03:01Z"), None],
        "the last first"
    );
    assert!(plays.iter().all(is_from_game));
}

#[tokio::test]
async fn players_ac18_a_deleted_play_stays_away() {
    let setup = Setup::new(vec![
        CloudPlay::new(1, HASH, DAY_MS + 5 * SECOND),
        CloudPlay::new(2, HASH, DAY_MS + 30 * MINUTE),
    ])
    .await;
    let file = setup.write(&score(DAY_MS)).await;
    setup.link(&[ANN]).await;
    let plays = setup.until(2).await;
    setup.delete(&plays[1]).await;
    assert!(!file.exists());
    assert_eq!(setup.plays().await, [plays[0].clone()]);
    setup.delete(&plays[0]).await;
    setup.refresh().await;
    setup.link(&[]).await;
    setup.link(&[ANN]).await;
    setup.settled().await;
    assert_eq!(setup.plays().await, Vec::<Json>::new());

    // Another dance with the same judgments is not the one that was deleted.
    let time = DAY_MS + 60 * MINUTE;
    setup.cloud.add("a44", CloudPlay::new(3, HASH, time));
    setup.refresh().await;
    setup.until(1).await;
}

#[tokio::test]
async fn players_ac18_deleted_before_the_site_has_it() {
    let setup = Setup::new(Vec::new()).await;
    setup.write(&score(DAY_MS)).await;
    let plays = setup.plays().await;
    setup.delete(&plays[0]).await;
    setup.link(&[ANN]).await;
    let late = CloudPlay::new(1, HASH, DAY_MS + 9 * MINUTE);
    setup.cloud.add("a44", late);
    setup.refresh().await;
    setup.settled().await;
    assert_eq!(setup.plays().await, Vec::<Json>::new());
}

#[tokio::test]
async fn players_ac19_without_the_link_only_the_files_are_left() {
    let setup = Setup::new(vec![
        CloudPlay::new(1, HASH, DAY_MS + 5 * SECOND),
        CloudPlay::new(2, HASH, DAY_MS + 30 * MINUTE),
    ])
    .await;
    setup.write(&score(DAY_MS)).await;
    let before = setup.plays().await;
    setup.link(&[ANN]).await;
    setup.until(2).await;
    setup.link(&[]).await;
    setup.until(1).await;
    setup.settled().await;
    assert_eq!(setup.plays().await, before);
}

#[tokio::test]
async fn plays_of_sites_come_back_with_a_new_index() {
    let setup = Setup::new(vec![CloudPlay::new(1, HASH, DAY_MS)]).await;
    setup.link(&[ANN]).await;
    let before = setup.until(1).await;
    let player = setup.player.clone();
    let config_dir = setup.server.folder().join("config");
    let new_index = move || {
        let database = std::fs::read_dir(config_dir).unwrap();
        let mut database = database.map(|file| file.unwrap().path());
        let database = database.find(|file| file.extension().is_some_and(|end| end == "db"));
        let conn = rusqlite::Connection::open(database.unwrap()).unwrap();
        conn.execute("UPDATE index_version SET version = 'old'", [])
            .unwrap();
    };
    let server = setup.server.started_again_after(new_index).await;
    let plays = async || server.list("ListPlays", json!({"parent": player})).await;
    server.until(async || plays().await == before).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(plays().await, before);
}
