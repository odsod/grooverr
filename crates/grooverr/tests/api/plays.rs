//! Plays, the files that the game writes, and what a player did.

use std::{
    fs,
    path::{Path, PathBuf},
};

use deadsync_judge::ScoreFile;
use grooverr::{
    library::refresh,
    server::{config::Config, start::start, work::Progress},
};
use serde_json::{Value as Json, json};

use crate::support::{Client, PASSWORD, TestServer, config, hash_of, songs::TestSong};

/// A server with a player, a song and its chart.
struct SongSetup {
    server: TestServer,
    player: String,
    folder: PathBuf,
    song: String,
    chart: String,
}

/// Starts a server with the player Ann and a song with one chart.
async fn with_song() -> SongSetup {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    let (song, chart) = server.song().await;
    SongSetup {
        server,
        player,
        folder,
        song,
        chart,
    }
}

/// Writes three score files and one that cannot be read, and gives the path of the bad one.
fn write_fixture(folder: &Path, hash: &str, start: i64) -> PathBuf {
    let mut score = ScoreFile {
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
    };
    let write = |hash: &str, score: &ScoreFile| {
        deadsync_judge::write_score(folder, hash, score).unwrap();
    };
    write(hash, &score);
    score = ScoreFile::default();
    score.played_at_ms = start + 1000;
    score.score_percent = 45.0;
    score.grade = "Failed";
    score.fail_seconds = Some(12.5);
    write(hash, &score);
    score.played_at_ms = start + 2000;
    score.score_percent = 80.0;
    score.grade = "Tier01";
    score.fail_seconds = None;
    write("course-0123456789abcdef", &score);
    let bad_folder = folder.join("scores/local/ab");
    fs::create_dir_all(&bad_folder).unwrap();
    let bad = bad_folder.join("abcdef0123456789-1767225600000.bin");
    fs::write(&bad, b"not a score").unwrap();
    bad
}

#[tokio::test]
async fn players_ac4_score_files_unchanged() {
    let setup = with_song().await;
    let server = &setup.server;
    let score = ScoreFile::default();
    let hash = hash_of(&json!({"path": setup.chart})).to_owned();
    let file = deadsync_judge::write_score(&setup.folder, &hash, &score).unwrap();
    let before = fs::read(&file).unwrap();
    let time = fs::metadata(&file).unwrap().modified().unwrap();
    server.read_small_folders().await;
    let plays = server
        .list("ListPlays", json!({"parent": "players/me"}))
        .await;
    assert_eq!(plays.len(), 1);
    server
        .call("GetPlay", json!({"path": plays[0]["path"]}))
        .await;
    server
        .call("GetPlayerStats", json!({"path": "players/me/stats"}))
        .await;
    assert_eq!(fs::read(&file).unwrap(), before);
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), time);
}

#[tokio::test]
async fn players_ac13_a_deleted_play_is_gone_in_the_game() {
    let setup = with_song().await;
    let server = &setup.server;
    let hash = hash_of(&json!({"path": setup.chart})).to_owned();
    let mut files = Vec::new();
    for (played_at_ms, score_percent) in [(1_767_225_600_000, 95.0), (1_767_225_700_000, 80.0)] {
        let score = ScoreFile {
            played_at_ms,
            score_percent,
            ..ScoreFile::default()
        };
        files.push(deadsync_judge::write_score(&setup.folder, &hash, &score).unwrap());
    }
    let best = || {
        deadsync_judge::best_score(&setup.folder, &hash)
            .unwrap()
            .round()
    };
    assert_eq!(best(), 95.0);
    server.read_small_folders().await;
    let list = async || {
        let mine = json!({"parent": setup.player, "order_by": "-score_percent"});
        server.list("ListPlays", mine).await
    };
    let wrong = list().await.remove(0);
    let delete = json!({"path": wrong["path"]});
    server
        .member()
        .call("DeletePlay", delete.clone())
        .await
        .unwrap();
    assert_eq!((files[0].exists(), files[1].exists()), (false, true));
    assert_eq!(best(), 80.0);
    server.read_small_folders().await;
    let left = list().await;
    assert_eq!(left.len(), 1);
    assert_ne!(left[0]["path"], wrong["path"]);
    let again = server.member().call("DeletePlay", delete).await;
    assert_eq!(again.unwrap_err().status, 404);
}

#[tokio::test]
async fn only_an_editor_deletes_a_play_of_somebody_else() {
    let server = TestServer::start().await;
    let (bob, folder) = server.player("Bob", "users/editor").await;
    server.player("Ann", "users/member").await;
    let file = deadsync_judge::write_score(&folder, "0123456789abcdef", &ScoreFile::default());
    let file = file.unwrap();
    server.read_small_folders().await;
    let play = server.list("ListPlays", json!({"parent": bob})).await;
    let delete = json!({"path": play[0]["path"]});
    let refused = server.member().call("DeletePlay", delete.clone()).await;
    assert_eq!(refused.unwrap_err().reason, "ROLE_TOO_LOW");
    assert!(file.exists());
    server.editor().call("DeletePlay", delete).await.unwrap();
    assert!(!file.exists());
}

#[tokio::test]
async fn players_ac5_favorites_scores_rebuilt() {
    let setup = with_song().await;
    let server = &setup.server;
    let score = ScoreFile::default();
    let hash = hash_of(&json!({"path": setup.chart})).to_owned();
    deadsync_judge::write_score(&setup.folder, &hash, &score).unwrap();
    server.read_small_folders().await;
    let favorite = json!({"parent": "players/me", "favorite": {"chart": setup.chart}});
    server.call("CreateFavorite", favorite).await;
    let list = json!({"playlist": {"display_name": "Mine", "player": "players/me"}});
    let playlist = server.call("CreatePlaylist", list).await["path"].clone();
    let favorite = server
        .list("ListFavorites", json!({"parent": "players/me"}))
        .await[0]["path"]
        .clone();
    let play = server
        .list("ListPlays", json!({"parent": "players/me"}))
        .await[0]["path"]
        .clone();

    let folder = setup.server.stop().await;
    fs::remove_dir_all(folder.path().join("config")).unwrap();
    let running = start(config(folder.path())).await.unwrap();
    let nobody = Client::new(&running);
    let user = json!({"id": "admin", "user": {"password": PASSWORD}});
    nobody.call("CreateUser", user).await.unwrap();
    let admin = nobody.log_in("users/admin", PASSWORD).await.at(&running);
    refresh::run(&running.app, &Progress::default())
        .await
        .unwrap();
    running.app.read_small_folders().await.unwrap();
    for (method, expected) in [("ListFavorites", &favorite), ("ListPlays", &play)] {
        let answer = admin
            .call(method, json!({"parent": setup.player}))
            .await
            .unwrap();
        assert_eq!(answer["results"][0]["path"], *expected);
    }
    let playlists = admin.call("ListPlaylists", json!({})).await.unwrap();
    assert_eq!(playlists["results"][0]["path"], playlist);
    running.stop().await.unwrap();
}

#[tokio::test]
async fn plays_show_what_the_file_says() {
    let setup = with_song().await;
    let server = &setup.server;
    let course = "course-0123456789abcdef";
    let hash = hash_of(&json!({"path": setup.chart})).to_owned();
    let bad = write_fixture(&setup.folder, &hash, 1_767_225_600_000);
    server.read_small_folders().await;
    let plays = server
        .list("ListPlays", json!({"parent": "players/me"}))
        .await;
    assert_eq!(plays.len(), 3);
    let find = |key: &str, value: Json| plays.iter().find(|play| play[key] == value).unwrap();
    let passing = find("scorePercent", json!(95.5));
    let judgments = json!({
        "fantasticCount": 100,
        "excellentCount": 20,
        "greatCount": 5,
        "decentCount": 2,
        "wayOffCount": 1,
        "missCount": 3,
        "heldHoldCount": 8,
        "holdCount": 10,
        "heldRollCount": 1,
        "rollCount": 2,
        "avoidedMineCount": 3,
        "mineCount": 4,
        "hitHandCount": 5
    });
    assert_eq!(passing["chart"], json!(setup.chart));
    assert_eq!(passing["song"], json!(setup.song));
    assert_eq!(passing["stepsType"], json!("DANCE_SINGLE"));
    assert_eq!(passing["level"], 7);
    assert_eq!(passing["grade"], "TIER05");
    assert_eq!(passing["passed"], true);
    assert_eq!(passing["judgments"], judgments);
    let failed = find("scorePercent", json!(45.0));
    assert_eq!(failed["passed"], false);
    assert_eq!(failed["grade"], "FAILED");
    assert_eq!(failed["failOffsetSeconds"], 12.5);
    let course_play = find("type", json!("COURSE"));
    assert_eq!(course_play["unresolvedCourse"], course);
    assert!(course_play.get("displayName").is_none() && course_play.get("song").is_none());
    assert!(course_play.get("level").is_none());
    let list = |filter: &str| {
        server.list(
            "ListPlays",
            json!({"parent": "players/me", "filter": filter}),
        )
    };
    assert_eq!(
        list("unresolved_course != null").await.first(),
        Some(course_play)
    );
    let filter = "judgments.miss_count == 3 && music_rate >= 1.5";
    assert_eq!(list(filter).await.first(), Some(passing));
    let player = server
        .call("GetPlayer", json!({"path": "players/me"}))
        .await;
    let problem = &player["problems"][0];
    assert_eq!(
        (&problem["reason"], &problem["file"]),
        (&json!("INVALID_FILE"), &json!(bad.display().to_string()))
    );
    assert_eq!(player["problems"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn players_ac23_a_play_of_a_course_shows_which_one() {
    let folder = tempfile::tempdir().unwrap();
    let courses = folder.path().join("courses");
    fs::create_dir_all(courses.join("Ours")).unwrap();
    for (file, name) in [
        ("Weekend.crs", "Weekend"),
        ("Ours/Long.crs", "The Long One"),
    ] {
        let text = format!("#COURSE:{name};\n#SONG:Pack/Song:Hard:;\n");
        fs::write(courses.join(file), text).unwrap();
    }
    let linux = "/home/ann/.local/share/deadsync/courses";
    let windows = r"C:\Games\DeadSync\courses";
    let settings = Config {
        game_courses_dirs: vec![linux.to_owned(), windows.to_owned()],
        ..config(folder.path())
    };
    let server = TestServer::with(start(settings).await.unwrap(), folder).await;
    let (_, profile) = server.player("Ann", "users/member").await;
    // The hash of the whole path of the file, as each game sees it.
    let here = courses.join("Weekend.crs");
    let files = [
        (format!("{linux}/Weekend.crs"), "Weekend"),
        (format!(r"{windows}\Ours\Long.crs"), "The Long One"),
        (here.to_str().unwrap().to_owned(), "Weekend"),
        (format!("{linux}/Gone.crs"), ""),
    ];
    for (time, (file, _)) in (0_i64..).zip(&files) {
        let score = ScoreFile {
            played_at_ms: 1_767_225_600_000 + time * 1000,
            ..ScoreFile::default()
        };
        let hash = deadsync_judge::course_hash(file);
        deadsync_judge::write_score(&profile, &hash, &score).unwrap();
    }
    server.read_small_folders().await;
    let list = async |filter: &str| {
        let plays = json!({"parent": "players/me", "filter": filter, "order_by": "play_time"});
        server.list("ListPlays", plays).await
    };

    let plays = list("").await;
    let names = plays.iter().map(|play| play["displayName"].as_str());
    let names = names.map(Option::unwrap_or_default).collect::<Vec<_>>();
    assert_eq!(names, files.each_ref().map(|(_, name)| *name));
    let known = server.list("ListCourses", json!({})).await;
    let weekend = known
        .iter()
        .find(|course| course["displayName"] == "Weekend");
    let weekend = &weekend.unwrap()["path"];
    assert_eq!(plays[0]["course"], *weekend);
    assert!(plays[0].get("unresolvedCourse").is_none());
    assert!(plays[3].get("course").is_none());
    assert!(plays[3].get("unresolvedCourse").is_some());

    assert_eq!(list(&format!("course == {weekend}")).await.len(), 2);
    assert_eq!(list("display_name == \"The Long One\"").await, plays[1..2]);
    assert_eq!(list("unresolved_course != null").await, plays[3..]);

    // A course that is gone keeps its plays.
    fs::remove_file(here).unwrap();
    server.read_small_folders().await;
    assert_eq!(list("unresolved_course != null").await.len(), 3);
    assert_eq!(list("").await.len(), 4);
}

#[tokio::test]
async fn library_ac10_played_by_other_charts() {
    let server = TestServer::start().await;
    let (_, folder) = server.player("Ann", "users/member").await;
    let charts = vec![
        ("dance-single", "Hard", 7, "1000\n0100\n0010\n0001"),
        ("dance-single", "Easy", 3, "1001\n0000\n0000\n0000"),
    ];
    TestSong::new("Song")
        .with_charts(charts)
        .write(&server.packs().join("Pack"));
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let song_path = songs[0]["path"].as_str().unwrap();
    let list = |suffix: &str| {
        let filter = format!("in_song(\"{song_path}\"){suffix}");
        server.list("ListCharts", json!({"filter": filter}))
    };
    let charts = list("").await;
    let easy = charts
        .iter()
        .find(|chart| chart["steps"][0]["level"] == 3)
        .unwrap();
    let hard = charts
        .iter()
        .find(|chart| chart["steps"][0]["level"] == 7)
        .unwrap();
    let hash = hash_of(easy).to_owned();
    deadsync_judge::write_score(&folder, &hash, &ScoreFile::default()).unwrap();
    server.read_small_folders().await;
    assert_eq!(
        list(" && !played_by(\"players/me\")").await[0]["path"],
        hard["path"]
    );
    assert_eq!(
        list(" && played_by(\"players/me\")").await[0]["path"],
        easy["path"]
    );
}

#[tokio::test]
async fn library_ac38_plays_of_all_players_count_for_each_chart() {
    let server = TestServer::start().await;
    let (_, ann) = server.player("Ann", "users/member").await;
    let (_, bo) = server.player("Bo", "users/editor").await;
    let other = TestSong::new("Other").with_charts(vec![("dance-single", "Easy", 3, "1000")]);
    // The same steps two times in one pack count once.
    for (pack, folder) in [("One", "Same"), ("One", "Same again"), ("Two", "Same")] {
        TestSong::new("Same").write_in(&server.packs().join(pack), folder);
    }
    other.write(&server.packs().join("One"));
    TestSong::new("Never")
        .with_charts(vec![("dance-single", "Easy", 2, "0001")])
        .write(&server.packs().join("Three"));
    server.refresh().await;

    let hash = async |title: &str| {
        let filter = json!({"filter": format!("display_name == \"{title}\"")});
        hash_of(&server.list("ListCharts", filter).await[0]).to_owned()
    };
    let (same, other) = (hash("Same").await, hash("Other").await);
    let passed = ScoreFile::default();
    let failed = ScoreFile {
        grade: "Failed",
        fail_seconds: Some(12.5),
        ..ScoreFile::default()
    };
    deadsync_judge::write_score(&ann, &same, &passed).unwrap();
    deadsync_judge::write_score(&bo, &same, &failed).unwrap();
    deadsync_judge::write_score(&ann, &other, &passed).unwrap();
    deadsync_judge::write_score(&ann, "course-0123456789abcdef", &passed).unwrap();
    server.read_small_folders().await;

    let counts = async |method: &str, mut request: Json| {
        request["order_by"] = json!("-play_count,display_name");
        let results = server.list(method, request).await;
        let count = |item: &Json| {
            let name = item["displayName"].as_str().unwrap().to_owned();
            (name, item["playCount"].as_i64().unwrap_or_default())
        };
        results.iter().map(count).collect::<Vec<_>>()
    };
    let named = |expected: &[(&str, i64)]| -> Vec<(String, i64)> {
        let owned = |&(name, count): &(&str, i64)| (name.to_owned(), count);
        expected.iter().map(owned).collect()
    };
    assert_eq!(
        counts("ListCharts", json!({})).await,
        named(&[("Same", 2), ("Other", 1), ("Never", 0)])
    );
    let songs = json!({"parent": "packs/-", "include_copies": true});
    assert_eq!(
        counts("ListSongs", songs).await,
        named(&[
            ("Same", 2),
            ("Same", 2),
            ("Same", 2),
            ("Other", 1),
            ("Never", 0)
        ])
    );
    assert_eq!(
        counts("ListPacks", json!({})).await,
        named(&[("One", 3), ("Two", 2), ("Three", 0)])
    );
    // A number that is 0 is found too.
    assert_eq!(
        counts("ListCharts", json!({"filter": "play_count == 0"})).await,
        named(&[("Never", 0)])
    );
    assert_eq!(
        counts(
            "ListSongs",
            json!({"parent": "packs/-", "filter": "play_count == 1"})
        )
        .await,
        named(&[("Other", 1)])
    );
    assert_eq!(
        counts("ListPacks", json!({"filter": "play_count > 2"})).await,
        named(&[("One", 3)])
    );
    let pack = server
        .list("ListPacks", json!({"order_by": "-play_count"}))
        .await;
    let pack = json!({"path": pack[0]["path"]});
    assert_eq!(server.call("GetPack", pack).await["playCount"], 3);
}
