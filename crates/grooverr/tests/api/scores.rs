//! Scores, the files that the game writes, and what a player did.

use std::{
    fs,
    path::{Path, PathBuf},
};

use deadsync_judge::ScoreFile;
use grooverr::{library::refresh, server::start::start};
use serde_json::{Value as Json, json};

use crate::support::{Client, PASSWORD, TestServer, config, songs::TestSong};

fn hash_of(chart: &Json) -> &str {
    chart["path"]
        .as_str()
        .unwrap()
        .strip_prefix("charts/")
        .unwrap()
}

async fn with_song() -> (TestServer, String, std::path::PathBuf, String, String) {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    let song = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let song_path = song[0]["path"].as_str().unwrap().to_owned();
    let chart = server.list("ListCharts", json!({})).await;
    let chart_path = chart[0]["path"].as_str().unwrap().to_owned();
    (server, player, folder, song_path, chart_path)
}

/// Three valid score files and one that is not a score, all under the profile in `folder`.
fn write_fixture(folder: &Path, hash: &str, start: i64) -> PathBuf {
    deadsync_judge::write_score(
        folder,
        hash,
        &ScoreFile {
            played_at_ms: start,
            score_percent: 95.5,
            ex_score_percent: 88.25,
            hard_ex_score_percent: 77.5,
            grade: "Tier05",
            music_rate: 1.5,
            judgments: [100, 20, 5, 2, 1, 3],
            holds: [8, 10],
            rolls: [1, 2],
            mines: [3, 4],
            hands: 5,
            ..ScoreFile::default()
        },
    )
    .unwrap();
    deadsync_judge::write_score(
        folder,
        hash,
        &ScoreFile {
            played_at_ms: start + 1000,
            score_percent: 45.0,
            grade: "Failed",
            fail_seconds: Some(12.5),
            ..ScoreFile::default()
        },
    )
    .unwrap();
    deadsync_judge::write_score(
        folder,
        "course-0123456789abcdef",
        &ScoreFile {
            played_at_ms: start + 2000,
            score_percent: 80.0,
            grade: "Tier01",
            ..ScoreFile::default()
        },
    )
    .unwrap();
    let bad_folder = folder.join("scores/local/ab");
    fs::create_dir_all(&bad_folder).unwrap();
    let bad = bad_folder.join("abcdef0123456789-1767225600000.bin");
    fs::write(&bad, b"not a score").unwrap();
    bad
}

#[tokio::test]
async fn players_ac4_score_files_unchanged() {
    let (server, _, folder, _, chart) = with_song().await;
    let file = deadsync_judge::write_score(
        &folder,
        hash_of(&json!({"path": chart})),
        &ScoreFile::default(),
    )
    .unwrap();
    let before = fs::read(&file).unwrap();
    let before_time = fs::metadata(&file).unwrap().modified().unwrap();

    server.read_small_folders().await;
    let scores = server
        .list("ListScores", json!({"parent": "players/me"}))
        .await;
    assert_eq!(scores.len(), 1);
    let path = scores[0]["path"].clone();
    server
        .member()
        .call("GetScore", json!({"path": path}))
        .await
        .unwrap();
    server
        .member()
        .call("GetPlayerStats", json!({"path": "players/me/stats"}))
        .await
        .unwrap();

    assert_eq!(fs::read(&file).unwrap(), before);
    assert_eq!(
        fs::metadata(&file).unwrap().modified().unwrap(),
        before_time
    );
}

#[tokio::test]
async fn players_ac5_favorites_scores_rebuilt() {
    let (server, player, folder, _, chart) = with_song().await;
    deadsync_judge::write_score(
        &folder,
        hash_of(&json!({"path": chart})),
        &ScoreFile::default(),
    )
    .unwrap();
    server.read_small_folders().await;
    let member = server.member();
    member
        .call(
            "CreateFavorite",
            json!({"parent": "players/me", "favorite": {"chart": chart}}),
        )
        .await
        .unwrap();
    let playlist = member
        .call(
            "CreatePlaylist",
            json!({"playlist": {"display_name": "Mine", "player": "players/me"}}),
        )
        .await
        .unwrap();
    let playlist = playlist["path"].clone();
    let favorite = server
        .list("ListFavorites", json!({"parent": "players/me"}))
        .await;
    let favorite = favorite[0]["path"].clone();
    let score = server
        .list("ListScores", json!({"parent": "players/me"}))
        .await;
    let score = score[0]["path"].clone();

    let folder = server.stop().await;
    fs::remove_dir_all(folder.path().join("config")).unwrap();
    let running = start(config(folder.path())).await.unwrap();
    let nobody = Client::new(&running);
    nobody
        .call(
            "CreateUser",
            json!({"id": "admin", "user": {"password": PASSWORD}}),
        )
        .await
        .unwrap();
    let admin = nobody.log_in("users/admin", PASSWORD).await;
    refresh::run(&running.app).await.unwrap();
    running.app.read_small_folders().await.unwrap();

    let admin = admin.at(&running);
    let favorites = admin
        .call("ListFavorites", json!({"parent": player}))
        .await
        .unwrap();
    assert_eq!(favorites["results"][0]["path"], favorite);
    let scores = admin
        .call("ListScores", json!({"parent": player}))
        .await
        .unwrap();
    assert_eq!(scores["results"][0]["path"], score);
    let playlists = admin.call("ListPlaylists", json!({})).await.unwrap();
    assert_eq!(playlists["results"][0]["path"], playlist);
    running.stop().await.unwrap();
}

#[tokio::test]
async fn scores_show_what_the_file_says() {
    let (server, _, folder, song, chart) = with_song().await;
    let hash = chart.strip_prefix("charts/").unwrap();
    let course = "course-0123456789abcdef";
    let bad = write_fixture(&folder, hash, 1_767_225_600_000);
    server.read_small_folders().await;

    let scores = server
        .list("ListScores", json!({"parent": "players/me"}))
        .await;
    assert_eq!(scores.len(), 3);
    let passing = scores
        .iter()
        .find(|score| score["scorePercent"] == json!(95.5))
        .unwrap();
    assert_eq!(passing["chart"], json!(chart));
    assert_eq!(passing["song"], json!(song));
    assert_eq!(passing["stepsType"], json!("DANCE_SINGLE"));
    assert_eq!(passing["level"], json!(7));
    assert_eq!(passing["grade"], json!("TIER05"));
    assert_eq!(passing["passed"], json!(true));
    assert_eq!(passing["exScorePercent"], json!(88.25));
    assert_eq!(passing["hardExScorePercent"], json!(77.5));
    assert_eq!(passing["musicRate"], json!(1.5));
    assert_eq!(
        passing["judgments"],
        json!({
            "fantasticCount": 100, "excellentCount": 20, "greatCount": 5, "decentCount": 2,
            "wayOffCount": 1, "missCount": 3, "heldHoldCount": 8, "holdCount": 10,
            "heldRollCount": 1, "rollCount": 2, "avoidedMineCount": 3, "mineCount": 4,
            "hitHandCount": 5
        })
    );
    let failed = scores
        .iter()
        .find(|score| score["scorePercent"] == json!(45.0))
        .unwrap();
    assert_eq!(failed["passed"], json!(false));
    assert_eq!(failed["grade"], json!("FAILED"));
    assert_eq!(failed["failOffsetSeconds"], json!(12.5));
    let course_score = scores
        .iter()
        .find(|score| score["type"] == json!("COURSE"))
        .unwrap();
    assert_eq!(course_score["unresolvedCourse"], json!(course));
    assert_eq!(course_score.get("displayName"), None);
    assert_eq!(course_score.get("song"), None);
    assert_eq!(course_score.get("level"), None);

    let found = server
        .list(
            "ListScores",
            json!({"parent": "players/me", "filter": "unresolved_course != null"}),
        )
        .await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["path"], course_score["path"]);
    let found = server
        .list(
            "ListScores",
            json!({"parent": "players/me", "filter": "judgments.miss_count == 3 && music_rate >= 1.5"}),
        )
        .await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["path"], passing["path"]);

    let player = server
        .member()
        .call("GetPlayer", json!({"path": "players/me"}))
        .await
        .unwrap();
    let problems = player["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0]["reason"], json!("INVALID_FILE"));
    assert_eq!(problems[0]["file"], json!(bad.display().to_string()));
}

#[tokio::test]
async fn a_folder_of_players_that_is_gone_keeps_hearts_and_scores() {
    let (server, _, folder, _, chart) = with_song().await;
    deadsync_judge::write_score(
        &folder,
        hash_of(&json!({"path": chart})),
        &ScoreFile::default(),
    )
    .unwrap();
    server
        .member()
        .call(
            "CreateFavorite",
            json!({"parent": "players/me", "favorite": {"chart": chart}}),
        )
        .await
        .unwrap();
    server.read_small_folders().await;
    let all = async || {
        (
            server
                .list("ListFavorites", json!({"parent": "players/me"}))
                .await,
            server
                .list("ListScores", json!({"parent": "players/me"}))
                .await,
        )
    };
    let before = all().await;
    assert_eq!((before.0.len(), before.1.len()), (1, 1));
    let profiles = server.folder().join("profiles");
    let away = server.folder().join("away");
    fs::rename(&profiles, &away).unwrap();
    server.read_small_folders().await;
    assert_eq!(all().await, before);
    fs::rename(&away, &profiles).unwrap();
    server.read_small_folders().await;
    assert_eq!(all().await, before);
}

#[tokio::test]
async fn catalog_ac11_played_by_other_charts() {
    let server = TestServer::start().await;
    let (_, folder) = server.player("Ann", "users/member").await;
    let song = TestSong {
        title: "Song",
        artist: "Tester",
        charts: vec![
            ("dance-single", "Hard", 7, "1000\n0100\n0010\n0001"),
            ("dance-single", "Easy", 3, "1001\n0000\n0000\n0000"),
        ],
    };
    song.write(&server.packs().join("Pack"));
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let song_path = songs[0]["path"].as_str().unwrap().to_owned();
    let charts = server
        .list(
            "ListCharts",
            json!({"filter": format!("in_song(\"{song_path}\")")}),
        )
        .await;
    let easy = charts
        .iter()
        .find(|chart| chart["steps"][0]["level"] == json!(3))
        .unwrap();
    let hard = charts
        .iter()
        .find(|chart| chart["steps"][0]["level"] == json!(7))
        .unwrap();
    deadsync_judge::write_score(&folder, hash_of(easy), &ScoreFile::default()).unwrap();
    server.read_small_folders().await;

    let not_played = json!({
        "filter": format!("in_song(\"{song_path}\") && !played_by(\"players/me\")")
    });
    let found = server.list("ListCharts", not_played).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["path"], hard["path"]);
    let played = json!({
        "filter": format!("in_song(\"{song_path}\") && played_by(\"players/me\")")
    });
    let found = server.list("ListCharts", played).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["path"], easy["path"]);
}
