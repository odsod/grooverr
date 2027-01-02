//! The first start: what is there, and what is in the way (ADR-0055).

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use grooverr::server::{config::Config, mounts::Mounts, start::start};
use serde_json::{Value as Json, json};
use tempfile::TempDir;

use crate::support::{Client, PASSWORD, config, itgmania, songs::TestSong, write_profile};

/// A server at its first start, with only an Admin.
struct First {
    _running: grooverr::server::start::Running,
    folder: TempDir,
    admin: Client,
}

impl First {
    async fn new(change: impl FnOnce(&mut Config)) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        fs::create_dir(&data).unwrap();
        let mut config = Config {
            own_dir: data.clone(),
            data_dirs: vec![data],
            ..config(folder.path())
        };
        change(&mut config);
        let running = start(config).await.unwrap();
        let nobody = Client::new(&running);
        let user = json!({"id": "admin", "user": {"password": PASSWORD}});
        nobody.call("CreateUser", user).await.unwrap();
        let admin = nobody.log_in("users/admin", PASSWORD).await;
        Self {
            _running: running,
            folder,
            admin,
        }
    }

    fn data(&self) -> std::path::PathBuf {
        self.folder.path().join("data")
    }

    async fn call(&self, method: &str, request: Json) -> Json {
        self.admin.call(method, request).await.unwrap()
    }

    /// The reasons of the problems of both Detect methods, which must be the same.
    async fn problems(&self) -> Vec<String> {
        let games = self.call("DetectGames", json!({})).await;
        let songs = self.call("DetectSongFolders", json!({})).await;
        assert_eq!(games["problems"], songs["problems"]);
        reasons(games["problems"].as_array())
    }

    async fn issues(&self) -> Vec<Json> {
        let issues = self.call("ListHealthIssues", json!({})).await;
        issues["results"].as_array().cloned().unwrap_or_default()
    }
}

fn reasons(problems: Option<&Vec<Json>>) -> Vec<String> {
    let reasons = problems.into_iter().flatten();
    let reasons = reasons.map(|problem| problem["reason"].as_str().unwrap().to_owned());
    reasons.collect()
}

/// What a container has where only these folders are connected.
fn container(connected: &[&Path]) -> Mounts {
    let places = connected.iter().zip(2..);
    let lines = places.map(|(place, id)| {
        let place = place.display();
        format!("{id} 1 8:1 / {place} rw - ext4 /dev/sda1 rw\n")
    });
    let root = "1 0 0:1 / / rw - overlay overlay rw\n".to_owned();
    Mounts::parse(&lines.fold(root, |table, line| table + &line), false)
}

#[tokio::test]
async fn existing_library_ac15_a_folder_that_is_lost_with_the_container_is_named() {
    let first = First::new(|config| config.mounts = container(&[])).await;
    let issues = first.issues().await;
    let named = issues.iter().map(|issue| {
        assert_eq!(issue["problem"]["reason"], "STORAGE_NOT_KEPT");
        issue["problem"]["directory"].clone()
    });
    let mut named = named.collect::<Vec<_>>();
    named.sort_by_key(Json::to_string);
    let config = first.folder.path().join("config");
    assert_eq!(named, [json!(config), json!(first.data())]);
    assert_eq!(first.problems().await, ["STORAGE_NOT_KEPT"]);

    // A game that is connected is kept, and the folder that Grooverr makes beside it is not.
    let first = First::new(|config| {
        let game = config.own_dir.join("deadsync");
        config.mounts = container(&[&config.config_dir, &game]);
        fs::create_dir(game).unwrap();
    });
    let first = first.await;
    assert_eq!(first.issues().await, Vec::<Json>::new());
    let game = json!({"type": "DEADSYNC", "directory": first.data().join("deadsync")});
    let game = first.call("CreateGame", json!({"game": game})).await;
    assert!(game.get("problems").is_none(), "{game}");
    let made = first
        .call("CreateSongFolder", json!({"song_folder": {}}))
        .await;
    let made = json!({"path": made["path"]});
    let problems = async || {
        let folder = first.call("GetSongFolder", made.clone()).await;
        reasons(folder["problems"].as_array())
    };
    let wait = async {
        while problems().await != ["STORAGE_NOT_KEPT"] {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    let waited = tokio::time::timeout(std::time::Duration::from_secs(20), wait).await;
    waited.expect("the song folder says it after its first look");
}

#[tokio::test]
async fn existing_library_ac17_each_first_start_has_its_own_hint() {
    // Nothing is connected: see AC-15.
    let first = First::new(|_| ()).await;
    let found = async || {
        let games = first.call("DetectGames", json!({})).await;
        let songs = first.call("DetectSongFolders", json!({})).await;
        assert_eq!(games["otherDirectories"], songs["otherDirectories"]);
        (games, songs)
    };
    // An empty folder.
    let (games, songs) = found().await;
    for empty in [
        &games["games"],
        &games["problems"],
        &games["otherDirectories"],
        &songs["songFolders"],
    ] {
        assert!(empty.is_null(), "{empty}");
    }
    // One with something else.
    let photos = first.data().join("photos");
    fs::create_dir(&photos).unwrap();
    fs::write(photos.join("cat.jpg"), "").unwrap();
    let (games, _) = found().await;
    assert!(games["games"].is_null());
    assert_eq!(games["otherDirectories"], json!([photos]));
    // One with a game and its songs.
    let game = first.data().join("deadsync");
    write_profile(
        &game.join("save/profiles"),
        "Ann",
        "0a0a0a0a-0000-4000-8000-000000000001",
    );
    TestSong::new("Song").write(&game.join("songs/Pack"));
    let (games, songs) = found().await;
    assert_eq!(games["games"][0]["profileCount"], 1);
    assert_eq!(
        songs["songFolders"][0]["directory"],
        json!(game.join("songs"))
    );
}

#[tokio::test]
async fn existing_library_ac17_ac20_a_folder_of_another_user_names_both_users() {
    let first = First::new(|_| ()).await;
    let game = first.data().join("deadsync");
    let profile = write_profile(
        &game.join("save/profiles"),
        "Ann",
        "0a0a0a0a-0000-4000-8000-000000000001",
    );
    let all = [
        profile,
        game.join("save/profiles"),
        game.join("save"),
        game.clone(),
        first.data(),
    ];
    let closed = |yes: bool| {
        for folder in &all {
            let mode = if yes { 0o555 } else { 0o755 };
            fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    closed(true);
    assert_eq!(first.problems().await, ["NOT_WRITABLE"]);
    let found = first.call("DetectGames", json!({})).await;
    let game = &found["games"][0];
    assert_eq!(game["writable"], false);
    assert_eq!(reasons(game["problems"].as_array()), ["NOT_WRITABLE"]);
    let game = first.call("CreateGame", json!({ "game": game })).await;
    assert_eq!(game["writable"], false);
    assert_eq!(game["profileCount"], 1, "all that only reads works");
    let issues = first.issues().await;
    closed(false);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0]["resource"], game["path"]);
    let message = issues[0]["problem"]["message"].as_str().unwrap();
    let own = rustix::process::getuid().as_raw();
    // The user is the right one here, so another one would not help.
    let right = format!("user {own} has no right to write there");
    assert!(message.contains(&right), "{message}");
}

#[tokio::test]
async fn the_folder_of_a_game_says_which_one_it_is() {
    let first = First::new(|_| ()).await;
    for (kind, name) in [
        ("ITGMANIA", ".itgmania"),
        ("STEPMANIA", "StepMania 5.1"),
        ("PROJECT_OUTFOX", "project-outfox"),
    ] {
        let data = first.data().join(name);
        itgmania::write_profile(&data, "0123456789abcdef", &[], &[]);
        // Without a play, a player is not there yet.
        let new = data.join("Save/LocalProfiles/00000001");
        fs::create_dir(&new).unwrap();
        fs::write(new.join("Editable.ini"), "[Editable]\nDisplayName=Bob\n").unwrap();
        let found = first.call("DetectGames", json!({})).await;
        let games = found["games"].as_array().unwrap();
        let game = games.iter().find(|game| game["directory"] == json!(data));
        assert_eq!(game.unwrap()["type"], kind);
        assert_eq!(game.unwrap()["profileCount"], 1);
        first
            .call("CreateGame", json!({"game": game.unwrap()}))
            .await;
    }
}
