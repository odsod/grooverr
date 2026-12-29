//! What a player dances and likes, in numbers.

use std::path::{Path, PathBuf};

use deadsync_judge::ScoreFile;
use serde_json::json;

use crate::support::{TestServer, hash_of, songs::TestSong};

async fn with_charts() -> (TestServer, PathBuf, String, String, String) {
    let server = TestServer::start().await;
    let (_, folder) = server.player("Ann", "users/member").await;
    let charts = vec![
        ("dance-single", "Hard", 7, "1000\n0100\n0010\n0001"),
        ("dance-single", "Easy", 3, "1001\n0000\n0000\n0000"),
    ];
    TestSong::new("Song")
        .with_charts(charts)
        .write(&server.packs().join("Pack"));
    let charts = vec![("dance-single", "Hard", 8, "0100\n0010\n0001\n1000")];
    TestSong::new("Other")
        .with_artist("Alpha")
        .with_charts(charts)
        .write(&server.packs().join("Pack"));
    server.refresh().await;
    let all = server.list("ListCharts", json!({})).await;
    let hash = |level: i32| {
        let chart = all
            .iter()
            .find(|c| c["steps"][0]["level"] == json!(level))
            .unwrap();
        hash_of(chart).to_owned()
    };
    (server, folder, hash(3), hash(7), hash(8))
}

fn write_history(folder: &Path, easy: &str, hard: &str, other: &str) {
    let start = 1_767_225_600_000_i64;
    let mut score = ScoreFile::default();
    let write =
        |hash: &str, score: &ScoreFile| deadsync_judge::write_score(folder, hash, score).unwrap();
    for (place, percent) in [70.0, 90.0, 80.0, 100.0].into_iter().enumerate() {
        score.played_at_ms = start + i64::try_from(place).unwrap() * 1000;
        score.score_percent = percent;
        write(hard, &score);
    }
    score.played_at_ms = start + 4000;
    score.score_percent = 50.0;
    score.grade = "Failed";
    score.fail_seconds = Some(5.0);
    write(hard, &score);
    score.fail_seconds = None;
    score.grade = "Tier01";
    for (at, percent, hash) in [
        (5000, 60.0, easy),
        (6000, 75.0, other),
        (7000, 80.0, "course-0123456789abcdef"),
    ] {
        score.played_at_ms = start + at;
        score.score_percent = percent;
        write(hash, &score);
    }
}

async fn with_history() -> TestServer {
    let (server, folder, easy, hard, other) = with_charts().await;
    write_history(&folder, &easy, &hard, &other);
    server.read_small_folders().await;
    let requests = [easy, hard, other]
        .map(|h| json!({"parent": "players/me", "favorite": {"chart": format!("charts/{h}")}}));
    server
        .call(
            "BatchCreateFavorites",
            json!({"parent": "players/me", "requests": requests}),
        )
        .await;
    server
}

#[tokio::test]
async fn player_stats_show_levels_and_tastes() {
    let server = with_history().await;
    let stats = server
        .call("GetPlayerStats", json!({"path": "players/me/stats"}))
        .await;
    let levels = stats["levels"].as_array().unwrap();
    assert_eq!(levels.len(), 3);
    for (place, level, plays, passes, median) in
        [(0, 3, 1, 1, 60.0), (1, 7, 5, 4, 85.0), (2, 8, 1, 1, 75.0)]
    {
        let got = &levels[place];
        assert_eq!(
            (&got["stepsType"], &got["level"], &got["playCount"]),
            (&json!("DANCE_SINGLE"), &json!(level), &json!(plays))
        );
        assert_eq!(
            (&got["passCount"], &got["medianScorePercent"]),
            (&json!(passes), &json!(median))
        );
    }
    let scores = server
        .list("ListScores", json!({"parent": "players/me"}))
        .await;
    let failed = scores
        .iter()
        .find(|s| s["scorePercent"] == json!(50.0))
        .unwrap();
    assert_eq!(levels[1]["lastPlayTime"], failed["playTime"]);
    let course = scores
        .iter()
        .find(|s| s["type"] == json!("COURSE"))
        .unwrap();
    assert_eq!(stats["lastPlayTime"], course["playTime"]);
    assert_eq!(stats["favoriteSongCount"], 2);
    assert_eq!(stats["topArtists"], json!(["Tester", "Alpha"]));
}

#[tokio::test]
async fn player_stats_of_an_empty_player() {
    let server = TestServer::start().await;
    let (player, _) = server.player("Ann", "users/member").await;
    let stats = server
        .call("GetPlayerStats", json!({"path": "players/me/stats"}))
        .await;
    assert_eq!(stats["path"], json!(format!("{player}/stats")));
    assert_eq!(stats["favoriteSongCount"], 0);
    for field in ["levels", "topArtists", "lastPlayTime"] {
        assert!(stats.get(field).is_none(), "{field}: {stats}");
    }
    let failure = server
        .call_err("GetPlayerStats", json!({"path": "players/gone/stats"}))
        .await;
    assert_eq!(failure.reason, "NOT_FOUND");
}
