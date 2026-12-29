//! What a player dances and likes, in numbers.

use std::{path::Path, path::PathBuf};

use deadsync_judge::ScoreFile;
use serde_json::{Value as Json, json};

use crate::support::{TestServer, songs::TestSong};

/// The server, the profile folder, and the hashes of the easy, hard and other charts.
async fn with_charts() -> (TestServer, PathBuf, String, String, String) {
    let server = TestServer::start().await;
    let (_, folder) = server.player("Ann", "users/member").await;
    TestSong {
        title: "Song",
        artist: "Tester",
        charts: vec![
            ("dance-single", "Hard", 7, "1000\n0100\n0010\n0001"),
            ("dance-single", "Easy", 3, "1001\n0000\n0000\n0000"),
        ],
    }
    .write(&server.packs().join("Pack"));
    TestSong {
        title: "Other",
        artist: "Alpha",
        charts: vec![("dance-single", "Hard", 8, "0100\n0010\n0001\n1000")],
    }
    .write(&server.packs().join("Pack"));
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let charts = |title: &str| {
        let song = songs
            .iter()
            .find(|song| song["displayName"] == json!(title))
            .unwrap();
        server.list(
            "ListCharts",
            json!({"filter": format!("in_song(\"{}\")", song["path"].as_str().unwrap())}),
        )
    };
    let hash = |charts: &[Json], level: i32| {
        let chart = charts
            .iter()
            .find(|chart| chart["steps"][0]["level"] == json!(level))
            .unwrap();
        chart["path"]
            .as_str()
            .unwrap()
            .strip_prefix("charts/")
            .unwrap()
            .to_owned()
    };
    let song = charts("Song").await;
    let easy = hash(&song, 3);
    let hard = hash(&song, 7);
    let other = hash(&charts("Other").await, 8);
    (server, folder, easy, hard, other)
}

/// Five plays at hard, one at easy, one at other and one course, all at different times.
fn write_history(folder: &Path, easy: &str, hard: &str, other: &str) {
    let start = 1_767_225_600_000_i64;
    let pass = |played_at_ms: i64, score_percent: f64| ScoreFile {
        played_at_ms,
        score_percent,
        ..ScoreFile::default()
    };
    for (place, score_percent) in [70.0, 90.0, 80.0, 100.0].into_iter().enumerate() {
        let played_at_ms = start + i64::try_from(place).unwrap() * 1000;
        deadsync_judge::write_score(folder, hard, &pass(played_at_ms, score_percent)).unwrap();
    }
    deadsync_judge::write_score(
        folder,
        hard,
        &ScoreFile {
            played_at_ms: start + 4000,
            score_percent: 50.0,
            grade: "Failed",
            fail_seconds: Some(5.0),
            ..ScoreFile::default()
        },
    )
    .unwrap();
    deadsync_judge::write_score(folder, easy, &pass(start + 5000, 60.0)).unwrap();
    deadsync_judge::write_score(folder, other, &pass(start + 6000, 75.0)).unwrap();
    deadsync_judge::write_score(folder, "course-0123456789abcdef", &pass(start + 7000, 80.0))
        .unwrap();
}

/// The server with scores and hearts for the three charts.
async fn with_history() -> TestServer {
    let (server, folder, easy, hard, other) = with_charts().await;
    write_history(&folder, &easy, &hard, &other);
    server.read_small_folders().await;
    let requests = [&easy, &hard, &other]
        .into_iter()
        .map(|hash| {
            json!({
                "parent": "players/me",
                "favorite": {"chart": format!("charts/{hash}")},
            })
        })
        .collect::<Vec<_>>();
    server
        .member()
        .call(
            "BatchCreateFavorites",
            json!({"parent": "players/me", "requests": requests}),
        )
        .await
        .unwrap();
    server
}

#[tokio::test]
async fn player_stats_show_levels_and_tastes() {
    let server = with_history().await;
    let stats = server
        .member()
        .call("GetPlayerStats", json!({"path": "players/me/stats"}))
        .await
        .unwrap();
    let levels = stats["levels"].as_array().unwrap();
    assert_eq!(levels.len(), 3);
    let level = |place: usize, number: i32, plays: i32, passes: i32, median: f64| {
        assert_eq!(levels[place]["stepsType"], json!("DANCE_SINGLE"));
        assert_eq!(levels[place]["level"], json!(number));
        assert_eq!(levels[place]["playCount"], json!(plays));
        assert_eq!(levels[place]["passCount"], json!(passes));
        assert_eq!(levels[place]["medianScorePercent"], json!(median));
    };
    level(0, 3, 1, 1, 60.0);
    level(1, 7, 5, 4, 85.0);
    level(2, 8, 1, 1, 75.0);

    let scores = server
        .list("ListScores", json!({"parent": "players/me"}))
        .await;
    let failed = scores
        .iter()
        .find(|score| score["scorePercent"] == json!(50.0))
        .unwrap();
    assert_eq!(levels[1]["lastPlayTime"], failed["playTime"]);
    let course = scores
        .iter()
        .find(|score| score["type"] == json!("COURSE"))
        .unwrap();
    assert_eq!(stats["lastPlayTime"], course["playTime"]);
    assert_eq!(stats["favoriteSongCount"], json!(2));
    assert_eq!(stats["topArtists"], json!(["Tester", "Alpha"]));
}

#[tokio::test]
async fn player_stats_of_an_empty_player() {
    let server = TestServer::start().await;
    let (player, _) = server.player("Ann", "users/member").await;
    let stats = server
        .member()
        .call("GetPlayerStats", json!({"path": "players/me/stats"}))
        .await
        .unwrap();
    assert_eq!(stats["path"], json!(format!("{player}/stats")));
    assert_eq!(stats["favoriteSongCount"], json!(0));
    assert!(stats.get("levels").is_none(), "{stats}");
    assert!(stats.get("topArtists").is_none(), "{stats}");
    assert!(stats.get("lastPlayTime").is_none(), "{stats}");
    let failure = server
        .member()
        .call("GetPlayerStats", json!({"path": "players/gone/stats"}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");
}
