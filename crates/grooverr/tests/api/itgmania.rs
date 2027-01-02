//! The players of `ITGmania`, `StepMania` and Project `OutFox`, which Grooverr only reads (ADR-0055).

use std::{
    fs,
    path::{Path, PathBuf},
};

use deadsync_judge::ScoreFile;
use rustix::fs::{CWD, FileType, Mode, mknodat};
use serde_json::{Value as Json, json};

use crate::support::{
    self, TestServer,
    files::{Tree, tree},
    hash_of,
    itgmania::{Score, stats, write_profile, write_upload},
    songs::TestSong,
};

const GUID: &str = "0123456789abcdef";
const OUTFOX_STEPS: &str =
    "ChartType='dance_single' Difficulty='Hard' MD5Hash='00' StepsType='StepsType_Dance_Single'";

/// The data folder of one more game.
fn data(server: &TestServer, name: &str) -> PathBuf {
    let data = server.folder().join("others").join(name);
    fs::create_dir_all(data.join("Save/LocalProfiles")).unwrap();
    data
}

async fn add(server: &TestServer, kind: &str, data: &PathBuf) -> Json {
    let game = json!({"type": kind, "directory": data, "time_zone": "Europe/Stockholm"});
    let game = server.admin().call("CreateGame", json!({"game": game}));
    game.await.unwrap()
}

async fn profiles(server: &TestServer, game: &Json) -> Vec<Json> {
    let game = json!({"parent": game["path"]});
    server.list("ListGameProfiles", game).await
}

async fn plays(server: &TestServer) -> Vec<Json> {
    let plays = json!({"parent": "players/-", "order_by": "play_time"});
    server.list("ListPlays", plays).await
}

async fn hearts(server: &TestServer) -> Vec<Json> {
    let all = json!({"parent": "players/-"});
    server.list("ListFavorites", all).await
}

/// A song with two charts, and one with two edits that only differ in their names.
fn write_songs(server: &TestServer) {
    let pack = server.packs().join("Pack");
    let steps = "1000\n0100\n0010\n0001";
    TestSong::new("Song")
        .with_charts(vec![
            ("dance-single", "Easy", 3, "1000\n0000\n0000\n0001"),
            ("dance-single", "Hard", 7, steps),
        ])
        .write(&pack);
    TestSong::new("Edits")
        .with_charts(vec![
            ("dance-single", "Edit", 5, "1000\n0000\n1000\n0000"),
            ("dance-single", "Edit", 6, "0001\n0000\n0001\n0000"),
        ])
        .write(&pack);
    let edits = pack.join("Edits/song.sm");
    let text = fs::read_to_string(&edits).unwrap();
    let text = text.replacen("tester:", "First:", 1);
    fs::write(edits, text.replacen("tester:", "Second:", 1)).unwrap();
}

/// Plays on two charts, an edit, a song that is not there and a course.
fn write_plays(data: &Path, is_outfox: bool, hearts: &[&str]) -> PathBuf {
    let steps = if is_outfox {
        OUTFOX_STEPS
    } else {
        Score::default().steps
    };
    let best = Score {
        steps,
        holds: [8, 2],
        modifiers: "m700, Overhead, 0.75xMusic",
        ..Score::default()
    };
    let fail = Score {
        steps,
        grade: "Failed",
        time: "2026-12-30 02:00:00",
        holds: [9, 3],
        rolls: 1,
        ..Score::default()
    };
    let edit = Score {
        entry: "Dir='Songs/Pack/Edits/'",
        steps: "Description='Second' Difficulty='Edit' Hash='0' StepsType='dance-single'",
        time: "2026-12-30 03:00:00",
        ..Score::default()
    };
    let gone = Score {
        entry: "Dir='Songs/Gone/Lost/'",
        time: "2026-12-30 04:00:00",
        ..Score::default()
    };
    let course = Score {
        entry: "Path='Courses/Mine/Weekend.crs'",
        steps: "CourseDifficulty='Medium' StepsType='dance-single'",
        time: "2026-12-30 05:00:00",
        ..Score::default()
    };
    // The game dropped the fail from the best scores. The file of the best play is there too, and is no second play.
    let folder = write_profile(
        data,
        GUID,
        &[best.clone(), edit, gone.clone(), course],
        hearts,
    );
    write_upload(data, 0, GUID, &fail);
    write_upload(data, 1, GUID, &best);
    write_upload(data, 2, "ffffffffffffffff", &gone);
    // It is the machine and no person.
    fs::create_dir_all(data.join("Save/MachineProfile")).unwrap();
    fs::write(
        data.join("Save/MachineProfile/Stats.xml"),
        stats("00000000000000ff", &[gone], &[]),
    )
    .unwrap();
    folder
}

/// A data folder with all that Grooverr reads, and what is in it.
fn write_game(server: &TestServer, name: &str, is_outfox: bool) -> (PathBuf, Tree) {
    let data = data(server, name);
    let in_stats = if is_outfox {
        vec!["/Songs/Pack/Song/", "/Songs/Gone/Lost/"]
    } else {
        vec![]
    };
    let folder = write_plays(&data, is_outfox, &in_stats);
    if !is_outfox {
        let hearts = "---Ann's Favorites\n\nPack/Song\nGone/Lost\n";
        fs::write(folder.join("favorites.txt"), hearts).unwrap();
    }
    fs::create_dir(folder.join("Playlists")).unwrap();
    let list = "---Warm up\nPack\\Song\nPack/Edits\n";
    fs::write(folder.join("Playlists/Evening.txt"), list).unwrap();
    fs::create_dir_all(data.join("Courses/Mine")).unwrap();
    let text = "#COURSE:Weekend;\n#SONG:Pack/Song:HARD;\n";
    fs::write(data.join("Courses/Mine/Weekend.crs"), text).unwrap();
    // Who opens one of these waits for ever.
    fs::create_dir_all(data.join("Save/OnlineProfiles/1")).unwrap();
    for keys in [
        folder.join("GrooveStats.ini"),
        folder.join("ArrowCloud.ini"),
        data.join("Save/OnlineProfiles/1/GrooveStats.ini"),
    ] {
        mknodat(CWD, keys, FileType::Fifo, Mode::RWXU, 0).unwrap();
    }
    let files = tree(&data);
    (data, files)
}

#[tokio::test]
async fn existing_library_ac22_the_players_of_other_games() {
    for (kind, name) in [
        ("ITGMANIA", "itgmania"),
        ("STEPMANIA", "stepmania-5.1"),
        ("PROJECT_OUTFOX", "project-outfox"),
    ] {
        let server = TestServer::start().await;
        write_songs(&server);
        server.refresh().await;
        let (data, before) = write_game(&server, name, kind == "PROJECT_OUTFOX");
        let game = add(&server, kind, &data).await;
        assert!(game.get("problems").is_none(), "{game}");
        assert!(game.get("writable").is_none_or(|is| is == false));
        let profile = &profiles(&server, &game).await[0];
        assert_eq!(profile["displayName"], "Ann");
        assert_eq!(profile["initials"], "ANN");
        assert_eq!(profile["playCount"], 5);
        assert!(profile.get("problems").is_none(), "{profile}");

        let plays = plays(&server).await;
        let what = plays.iter().map(|play| {
            let time = play["playTime"].as_str().unwrap();
            let charts = ["course", "unresolvedChart", "displayName"];
            let what = charts.iter().find_map(|field| play[field].as_str());
            (time, what.unwrap())
        });
        let weekend = server.list("ListCourses", json!({})).await;
        assert_eq!(
            what.collect::<Vec<_>>(),
            [
                ("2026-12-30T00:00:00Z", "Song"),
                ("2026-12-30T01:00:00Z", "Song"),
                ("2026-12-30T02:00:00Z", "Edits"),
                ("2026-12-30T03:00:00Z", "Songs/Gone/Lost/ dance-single Hard"),
                ("2026-12-30T04:00:00Z", weekend[0]["path"].as_str().unwrap()),
            ]
        );
        let level = |play: &Json| play["level"].as_i64();
        assert_eq!(
            plays.iter().filter_map(level).collect::<Vec<_>>(),
            [7, 7, 6]
        );
        let [best, fail] = [&plays[0], &plays[1]];
        assert_eq!(best["scorePercent"], 95.5);
        assert_eq!(best["grade"], "TIER05");
        assert_eq!(best["passed"], true);
        assert_eq!(best["musicRate"], 0.75);
        assert!(best.get("exScorePercent").is_none(), "nobody knows it");
        assert_eq!(
            best["judgments"],
            json!({
                "fantasticCount": 100, "excellentCount": 20, "greatCount": 5, "decentCount": 2, "wayOffCount": 1, "missCount": 3,
                "heldHoldCount": 8, "holdCount": 10, "avoidedMineCount": 3, "mineCount": 4,
            })
        );
        assert_eq!(fail["grade"], "FAILED");
        assert_eq!(fail["failOffsetSeconds"], 90.5);
        assert!(
            fail["judgments"].get("holdCount").is_none(),
            "holds and rolls are one number"
        );

        let hearts = hearts(&server).await;
        let on = hearts.iter().map(|heart| {
            let name = heart["displayName"].as_str();
            name.or(heart["unresolvedChart"].as_str()).unwrap()
        });
        let mut on = on.collect::<Vec<_>>();
        on.sort_unstable();
        assert_eq!(on, ["Gone/Lost", "Song", "Song"], "on each chart");

        let lists = server.list("ListPlaylists", json!({})).await;
        assert_eq!(lists[0]["displayName"], "Evening");
        assert_eq!(lists[0]["songCount"], 2, "{lists:?}");

        // All that would change a file fails.
        for (method, request) in [
            ("DeletePlay", json!({"path": best["path"]})),
            ("DeleteFavorite", json!({"path": hearts[0]["path"]})),
            (
                "UpdatePlayer",
                json!({"path": profile["player"], "player": {"display_name": "Bob"}, "update_mask": "displayName"}),
            ),
        ] {
            let failure = server.admin().call(method, request).await;
            assert_eq!(failure.unwrap_err().reason, "READ_ONLY", "{method}");
        }
        server.read_small_folders().await;
        assert_eq!(tree(&data), before);
    }
}

#[tokio::test]
async fn existing_library_ac23_a_profile_and_its_import_are_one() {
    let server = TestServer::start().await;
    write_songs(&server);
    server.refresh().await;
    let data = data(&server, "itgmania");
    let later = Score {
        time: "2026-12-30 01:10:00",
        ..Score::default()
    };
    write_profile(&data, GUID, &[Score::default(), later], &[]);
    let game = add(&server, "ITGMANIA", &data).await;
    let old = profiles(&server, &game).await[0].clone();
    let guid = old["path"].as_str().unwrap().rsplit('/').next().unwrap();
    let guid = guid.to_owned();

    // What the import of DeadSync writes: all holds and rolls are holds, and there is no EX score.
    let imported = support::write_profile(&server.profiles(), "Ann", &guid);
    let hard = json!({"path": plays(&server).await[0]["chart"]});
    let score = ScoreFile {
        // 2026-12-30.
        played_at_ms: 1_798_588_800_000,
        score_percent: 95.5,
        grade: "Tier05",
        judgments: [100, 20, 5, 2, 1, 3],
        holds: [8, 10],
        mines: [3, 4],
        ..ScoreFile::default()
    };
    deadsync_judge::write_score(&imported, hash_of(&hard), &score).unwrap();
    server.read_small_folders().await;

    let players = server.list("ListPlayers", json!({})).await;
    assert_eq!(players.len(), 1, "{players:?}");
    let plays = plays(&server).await;
    assert_eq!(plays.len(), 2, "{plays:?}");
    let mut games = plays[0]["games"].as_array().unwrap().clone();
    games.sort_by_key(Json::to_string);
    let mut both = vec![json!(support::game()), game["path"].clone()];
    both.sort_by_key(Json::to_string);
    assert_eq!(games, both);
    assert_eq!(plays[1]["games"], json!([game["path"]]));
}

#[tokio::test]
async fn a_play_and_a_heart_get_their_chart_when_the_song_comes() {
    let server = TestServer::start().await;
    let data = data(&server, "itgmania");
    let folder = write_profile(&data, GUID, &[Score::default()], &[]);
    fs::write(folder.join("favorites.txt"), "Pack/Song\n").unwrap();
    add(&server, "ITGMANIA", &data).await;
    let text = "Songs/Pack/Song/ dance-single Hard";
    assert_eq!(plays(&server).await[0]["unresolvedChart"], text);
    let before = hearts(&server).await;
    assert_eq!(before[0]["unresolvedChart"], "Pack/Song");
    let heart = json!({"path": before[0]["path"]});
    assert_eq!(server.call("GetFavorite", heart).await, before[0]);

    write_songs(&server);
    server.refresh().await;
    server.read_small_folders().await;
    let plays = plays(&server).await;
    assert_eq!(plays.len(), 1);
    assert_eq!(plays[0]["displayName"], "Song");
    assert!(plays[0].get("unresolvedChart").is_none());
    let hearts = hearts(&server).await;
    assert_eq!(hearts.len(), 2);
    assert!(hearts.iter().all(|heart| heart["displayName"] == "Song"));
}

#[tokio::test]
async fn what_does_not_fit_is_a_problem() {
    let server = TestServer::start().await;
    let data = data(&server, "outfox");
    let odd = Score {
        grade: "Splendid",
        time: "2026-12-30 02:00:00",
        ..Score::default()
    };
    let folder = write_profile(&data, GUID, &[Score::default(), odd], &[]);
    let game = add(&server, "PROJECT_OUTFOX", &data).await;
    let profile = &profiles(&server, &game).await[0];
    assert_eq!(profile["playCount"], 1);
    let problem = &profile["problems"][0];
    assert_eq!(problem["reason"], "INVALID_FILE");
    let message = problem["message"].as_str().unwrap();
    assert!(message.contains("the grade `Splendid`"), "{message}");

    // A file that ends too early has the same plays as before.
    let text = stats(GUID, &[Score::default()], &[]);
    let half = &text[..text.find("<ScreenshotData>").unwrap()];
    fs::write(folder.join("Stats.xml"), half).unwrap();
    server.read_small_folders().await;
    let profile = &profiles(&server, &game).await[0];
    assert_eq!(profile["problems"][0]["reason"], "INVALID_FILE");
    assert_eq!(profile["playCount"], 1);
    assert_eq!(plays(&server).await.len(), 1);
}
