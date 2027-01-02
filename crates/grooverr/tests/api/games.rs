//! The games that people play here (ADR-0057).

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use deadsync_judge::ScoreFile;
use serde_json::{Value as Json, json};

use crate::support::{self, Failure, TestServer, files::tree, hash_of, songs::TestSong};

async fn create(server: &TestServer, game: Json) -> Result<Json, Failure> {
    let game = json!({ "game": game });
    server.admin().call("CreateGame", game).await
}

async fn update(server: &TestServer, path: &str, change: Json) -> Result<Json, Failure> {
    let change = json!({"path": path, "game": change});
    server.admin().call("UpdateGame", change).await
}

/// When each file and folder was changed.
fn times(folder: &Path) -> BTreeMap<PathBuf, SystemTime> {
    let times = tree(folder).into_keys().map(|path| {
        let changed = fs::metadata(folder.join(&path)).unwrap().modified();
        (path, changed.unwrap())
    });
    times.collect()
}

/// What a person sees of the games.
async fn shown(server: &TestServer) -> Vec<Vec<Json>> {
    let mut shown = Vec::new();
    for (method, request) in [
        ("ListPlayers", json!({})),
        ("ListGameProfiles", json!({"parent": "games/-"})),
        ("ListCourses", json!({})),
        ("ListPlaylists", json!({"view": "FULL"})),
        ("ListFavorites", json!({"parent": "players/-"})),
        ("ListPlays", json!({"parent": "players/-"})),
    ] {
        shown.push(server.list(method, request).await);
    }
    shown
}

#[tokio::test]
async fn existing_library_ac12_to_add_and_take_away_a_game_changes_no_file() {
    let server = TestServer::start().await;
    let (_, chart) = server.song().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    let hash = hash_of(&json!({"path": chart})).to_owned();
    fs::write(folder.join("favorites.txt"), &hash).unwrap();
    deadsync_judge::write_score(&folder, &hash, &ScoreFile::default()).unwrap();
    for folder in [
        folder.join("playlists"),
        server.folder().join("playlists"),
        server.folder().join("courses"),
    ] {
        fs::create_dir_all(&folder).unwrap();
    }
    fs::write(folder.join("playlists/Mine.txt"), "Pack/Song\n").unwrap();
    fs::write(server.folder().join("playlists/All.txt"), "Pack/Song\n").unwrap();
    let course = "#COURSE:Weekend;\n#SONG:Pack/Song:Hard:;\n";
    fs::write(server.folder().join("courses/Weekend.crs"), course).unwrap();
    server.read_small_folders().await;
    let before = shown(&server).await;
    let counts = before.iter().map(Vec::len).collect::<Vec<_>>();
    assert_eq!(counts, [1, 1, 1, 2, 1, 1]);
    let folders = ["save", "playlists", "courses"].map(|name| server.folder().join(name));
    let on_disk = || {
        folders
            .each_ref()
            .map(|folder| (tree(folder), times(folder)))
    };
    let files = on_disk();

    let delete = json!({"path": support::game()});
    let refused = server.admin().call("DeleteGame", delete).await.unwrap_err();
    assert_eq!(refused.reason, "HAS_CHILDREN");
    let delete = json!({"path": support::game(), "force": true});
    server.admin().call("DeleteGame", delete).await.unwrap();
    server
        .until(async || shown(&server).await.iter().all(Vec::is_empty))
        .await;
    support::add_game(server.admin(), server.folder()).await;
    server.until(async || shown(&server).await == before).await;
    let me = server
        .call("GetPlayer", json!({"path": "players/me"}))
        .await;
    assert_eq!(me["path"], json!(player), "the user stays who they are");
    assert!(on_disk() == files, "a file has changed");
}

#[tokio::test]
async fn an_empty_folder_gets_the_folders_of_deadsync() {
    let server = TestServer::start().await;
    let directory = server.folder().join("new");
    let game = json!({"type": "DEADSYNC", "directory": directory});
    let game = create(&server, game).await.unwrap();
    assert_eq!(game["displayName"], "DeadSync new");
    assert_eq!(game["writable"], true);
    assert_eq!(game["playsEnabled"], true);
    assert_eq!(game["position"], 2);
    assert!(game.get("problems").is_none(), "{game}");
    for name in ["save/profiles", "courses", "playlists"] {
        assert!(directory.join(name).is_dir(), "{name}");
    }
}

#[tokio::test]
async fn a_directory_that_is_no_game_is_refused() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    let outside = tempfile::tempdir().unwrap();
    for (directory, what) in [
        (server.packs(), "not the data folder of DeadSync"),
        (
            outside.path().to_owned(),
            "outside of what Grooverr can use",
        ),
    ] {
        let game = json!({"type": "DEADSYNC", "directory": directory});
        let refused = create(&server, game).await.unwrap_err();
        assert_eq!(refused.reason, "INVALID_FIELD", "{refused:?}");
        assert!(refused.json.to_string().contains(what), "{refused:?}");
    }
    let same = json!({"type": "DEADSYNC", "directory": server.folder()});
    let refused = create(&server, same).await.unwrap_err();
    assert_eq!(refused.reason, "ALREADY_EXISTS");
    assert!(!server.packs().join("save").exists());
}

#[tokio::test]
async fn new_files_go_to_the_first_game_or_to_the_chosen_one() {
    let server = TestServer::start().await;
    let (second, profiles) = server.add_game("second").await;
    let playlist = async |name: &str, game: Option<&str>| {
        let playlist = json!({"display_name": name, "game": game});
        let playlist = json!({ "playlist": playlist });
        server.call("CreatePlaylist", playlist).await
    };
    let mine = playlist("Mine", None).await;
    assert_eq!(mine["game"], json!(support::game()));
    // Each game can have one with this name.
    let other = playlist("Mine", Some(&second)).await;
    assert_eq!(other["game"], json!(second));
    assert_ne!(mine["path"], other["path"]);
    assert!(server.folder().join("playlists/Mine.txt").is_file());
    assert!(server.folder().join("second/playlists/Mine.txt").is_file());
    let of_second = json!({"filter": format!("game == \"{second}\"")});
    assert_eq!(server.list("ListPlaylists", of_second).await.len(), 1);

    update(&server, &second, json!({"position": 1}))
        .await
        .unwrap();
    let (_, _) = server.player("Ann", "users/member").await;
    assert!(profiles.join("Ann/profile.ini").is_file());
    let refused =
        json!({"playlist": {"display_name": "A", "player": "players/me", "game": support::game()}});
    let refused = server.call_err("CreatePlaylist", refused).await;
    assert_eq!(refused.reason, "INVALID_FIELD", "no profile there");
}

#[tokio::test]
async fn a_game_that_moves_keeps_its_players() {
    let server = TestServer::start().await;
    let (game, profiles) = server.add_game("second").await;
    support::write_profile(&profiles, "Bob", "0a0a0a0a-0000-4000-8000-000000000001");
    server.read_small_folders().await;
    let before = server
        .list("ListGameProfiles", json!({"parent": game}))
        .await;
    assert_eq!(before.len(), 1);
    let moved = server.folder().join("moved");
    fs::rename(server.folder().join("second"), &moved).unwrap();
    let game = update(&server, &game, json!({"directory": moved})).await;
    let game = json!({"parent": game.unwrap()["path"]});
    assert_eq!(server.list("ListGameProfiles", game).await, before);
}

#[tokio::test]
async fn detect_finds_the_games_that_are_not_added() {
    let server = TestServer::start().await;
    let delete = json!({"path": support::game()});
    server.admin().call("DeleteGame", delete).await.unwrap();
    // The game itself is now found first, and nothing below it.
    let detect = async || server.admin().call("DetectGames", json!({})).await.unwrap();
    let found = detect().await;
    let games = found["games"].as_array().unwrap();
    assert_eq!(games.len(), 1, "{found}");
    assert_eq!(games[0]["directory"], json!(server.folder()));

    fs::remove_dir_all(server.folder().join("save")).unwrap();
    for name in ["deadsync", "disk/deadsync-dev"] {
        let profiles = server.folder().join(name).join("Save/Profiles");
        fs::create_dir_all(&profiles).unwrap();
        support::write_profile(&profiles, "Bob", "0a0a0a0a-0000-4000-8000-000000000001");
    }
    let found = detect().await;
    let games = found["games"].as_array().unwrap();
    let names = games
        .iter()
        .map(|game| game["displayName"].as_str().unwrap());
    assert_eq!(names.collect::<Vec<_>>(), ["DeadSync", "DeadSync dev"]);
    assert_eq!(games[0]["profileCount"], 1);
    assert_eq!(server.list("ListGames", json!({})).await.len(), 0);
    // What it says goes into Create as it is.
    for game in games {
        create(&server, game.clone()).await.unwrap();
    }
    assert!(detect().await.get("games").is_none());
}
