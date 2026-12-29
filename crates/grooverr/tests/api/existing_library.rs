//! A person who has songs already.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use deadsync_judge::ScoreFile;
use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::{
    projections::{songs_in, tree},
    support::{Client, PASSWORD, TestServer, config, hash_of, songs::TestSong},
};

#[tokio::test]
async fn existing_library_ac3_one_form() {
    let folder = tempfile::tempdir().unwrap();
    TestSong::new("Song").write(&folder.path().join("packs/Pack"));
    let running = start(config(folder.path())).await.unwrap();
    // The form: a name and a password.
    let nobody = Client::new(&running);
    let user = json!({"id": "ann", "user": {"password": PASSWORD}});
    nobody.call("CreateUser", user).await.unwrap();
    let ann = nobody.log_in("users/ann", PASSWORD).await;
    let songs = async || {
        let all = json!({"parent": "packs/-"});
        ann.call("ListSongs", all).await.unwrap()["totalSize"].clone()
    };
    for _ in 0..500 {
        if songs().await == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(songs().await, 1);
    running.stop().await.unwrap();
}

#[tokio::test]
async fn existing_library_ac1_previews_change_no_file() {
    let server = TestServer::start().await;
    for title in ["One", "Two"] {
        TestSong::new(title).write(&server.packs().join("Pack"));
    }
    server.refresh().await;
    let before = tree(&server.packs());
    let request = json!({"parent": "packs/-", "include_copies": true});
    let songs = server.list("ListSongs", request).await;
    assert_eq!(songs.len(), 2);
    for song in &songs {
        let path = format!("{}/preview", song["path"].as_str().unwrap());
        server
            .member()
            .call("GetSongPreview", json!({"path": path}))
            .await
            .unwrap();
    }
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn existing_library_ac9_lists_unchanged() {
    let server = TestServer::start().await;
    let (_, player) = server.player("Ann", "users/member").await;
    for (folder, file, text) in [
        // Not as Grooverr writes it: line ends of Windows, an empty line, and another folder name.
        (
            player.join("Playlists"),
            "Mine.TXT",
            "---  Warm up \r\n\r\nPack/Song\r\nPack/*",
        ),
        (player.clone(), "favorites.txt", "4084bc61acb512d3\n"),
        (
            server.folder().join("playlists"),
            "All.txt",
            "\u{feff}Pack\\Song",
        ),
    ] {
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(file), text).unwrap();
    }
    let before = files_in(server.folder());
    server.refresh().await;
    server.read_small_folders().await;
    let lists = server.list("ListPlaylists", json!({"view": "FULL"})).await;
    assert_eq!(lists.len(), 2);
    assert_eq!(lists[1]["sections"][0]["displayName"], "Warm up");
    assert_eq!(files_in(server.folder()), before);
}

#[tokio::test]
async fn existing_library_ac2_all_folders_can_be_read_only() {
    let folder = tempfile::tempdir().unwrap();
    let packs = folder.path().join("packs");
    TestSong::new("Song").write(&packs.join("Pack"));
    TestSong::new("Song").write(&packs.join("Other"));
    let new = vec![("dance-single", "Hard", 7, "0001\n0010\n0100\n1000")];
    TestSong::new("New")
        .with_charts(new)
        .write(&packs.join("Pack"));
    let ini = "[Group]\nVersion=1\nSyncOffset=ITG\n";
    let profile = folder.path().join("profiles/Ann");
    let playlists = folder.path().join("playlists");
    for (folder, file, text) in [
        (packs.join("Pack"), "Pack.ini", ini),
        (packs.join("Pack/Broken"), "song.sm", "no simfile"),
        (
            profile.clone(),
            "profile.ini",
            "[userprofile]\nDisplayName = Ann\nGuid = 11111111-1111-4111-8111-111111111111\n",
        ),
        (profile.clone(), "favorites.txt", HASH),
        (playlists.clone(), "All.txt", "Pack/Song\n"),
    ] {
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(file), text).unwrap();
    }
    deadsync_judge::write_score(&profile, HASH, &ScoreFile::default()).unwrap();
    let of_the_user = [&packs, &folder.path().join("profiles"), &playlists].map(Clone::clone);
    let before = of_the_user.each_ref().map(|folder| tree(folder));
    set_writable(&of_the_user, false);
    assert!(fs::write(packs.join("x"), "").is_err());

    let server = TestServer::start_in(folder).await;
    server.refresh().await;
    server.read_small_folders().await;
    let players = server.list("ListPlayers", json!({})).await;
    let ann = json!({"path": "users/member/access", "user_access": {"player": players[0]["path"]}});
    server.admin().call("UpdateUserAccess", ann).await.unwrap();
    let found = async |filter: &str| {
        let request = json!({"parent": "packs/-", "include_copies": true, "filter": filter});
        let songs = server.list("ListSongs", request).await;
        let folders = songs.iter().map(|song| {
            let pack = song["packDisplayName"].as_str().unwrap();
            format!("{pack}/{}", song["folderName"].as_str().unwrap())
        });
        folders.collect::<BTreeSet<_>>()
    };
    for (what, filter, songs) in [
        ("a search", "search(\"new\")", vec!["Pack/New"]),
        (
            "never played",
            "!played_by(\"players/me\") && steps.exists(s, s.level == 7)",
            vec!["Pack/New"],
        ),
        (
            "a heart",
            "favorited_by(\"players/me\")",
            vec!["Other/Song", "Pack/Song"],
        ),
        ("not read", "problems.size() > 0", vec!["Pack/Broken"]),
        (
            "ITG sync",
            "sync == \"ITG_SYNC\"",
            vec!["Pack/Broken", "Pack/New", "Pack/Song"],
        ),
    ] {
        let songs = songs.into_iter().map(ToOwned::to_owned).collect();
        assert_eq!(found(filter).await, songs, "{what}");
    }
    let copies = json!({"parent": "packs/-", "filter": "search(\"song\")"});
    let copies = server.list("ListSongs", copies).await;
    assert_eq!(copies[0]["copySongs"].as_array().unwrap().len(), 1);
    let new = json!({"parent": "packs/-", "filter": "search(\"new\")"});
    let new = server.list("ListSongs", new).await;
    let path = format!("{}/preview", new[0]["path"].as_str().unwrap());
    let preview = server.call("GetSongPreview", json!({"path": path})).await;
    assert_eq!(preview["steps"][0]["notes"].as_array().unwrap().len(), 4);
    let music = server.member().get(preview["audioUrl"].as_str().unwrap());
    assert_eq!(music.await.status(), 200);
    assert_eq!(server.list("ListPlaylists", json!({})).await.len(), 1);

    // Without a projection there is no folder for them, and Grooverr knows if it can link.
    assert!(!server.folder().join("projections").exists());
    assert_eq!(server.libraries().await[0]["supportsHardlinks"], true);

    set_writable(&of_the_user, true);
    assert_eq!(of_the_user.each_ref().map(|folder| tree(folder)), before);
}

/// The hash of the chart of a `TestSong`.
const HASH: &str = "995f5aeb1187a4a4";

fn set_writable(folders: &[PathBuf], writable: bool) {
    let (folder_mode, file_mode) = if writable {
        (0o755, 0o644)
    } else {
        (0o555, 0o444)
    };
    let set = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode));
    for folder in folders {
        set(folder, folder_mode).unwrap();
        for path in tree(folder).into_keys().map(|path| folder.join(path)) {
            let mode = if path.is_dir() {
                folder_mode
            } else {
                file_mode
            };
            set(&path, mode).unwrap();
        }
    }
}

/// Without Grooverr, the player has all that they had, and what they changed with it.
#[tokio::test]
async fn existing_library_ac7_the_game_needs_no_grooverr() {
    let server = TestServer::start().await;
    let (_, profile) = server.player("Ann", "users/member").await;
    let pack = server.packs().join("Pack");
    TestSong::new("One").write(&pack);
    let two = vec![("dance-single", "Hard", 7, "0001\n0010\n0100\n1000")];
    TestSong::new("Two").with_charts(two).write(&pack);
    fs::write(profile.join("favorites.txt"), format!("{HASH}\n")).unwrap();
    server.refresh().await;
    server.read_small_folders().await;
    server
        .project(json!({"filter": "true", "sync": "ITG_SYNC"}))
        .await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let entries = json!([{"entries": [{"song": songs[1]["path"]}, {"song": songs[0]["path"]}]}]);
    let list = json!({"playlist": {"display_name": "Party", "sections": entries}});
    server.call("CreatePlaylist", list).await;
    let charts = json!({"filter": "display_name == \"Two\""});
    let charts = server.list("ListCharts", charts).await;
    let heart = json!({"parent": "players/me", "favorite": {"chart": charts[0]["path"]}});
    server.call("CreateFavorite", heart).await;

    let folder = server.stop().await;
    for own in ["config", "projections"] {
        fs::remove_dir_all(folder.path().join(own)).unwrap();
    }
    let cache = tempfile::tempdir().unwrap();
    let judged = deadsync_judge::load(&folder.path().join("packs"), cache.path()).unwrap();
    let [one, two] = ["One", "Two"].map(|song| pack.join(song).join("song.sm"));
    let found = judged.iter().flat_map(|pack| &pack.songs);
    let found = found.map(|song| song.simfile.clone()).collect::<Vec<_>>();
    assert_eq!(found, [one.clone(), two.clone()]);
    let list = fs::read_to_string(folder.path().join("playlists/Party.txt")).unwrap();
    let list = deadsync_judge::playlist(&list, "Party");
    assert_eq!(list[0].songs, [two, one]);
    let hearts = [HASH, hash_of(&charts[0])].map(ToOwned::to_owned);
    assert_eq!(deadsync_judge::favorites(&profile).charts, hearts.into());
}

/// The files of the players and the playlists.
fn files_in(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![folder.join("profiles"), folder.join("playlists")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.insert(path.display().to_string(), fs::read(path).unwrap());
            }
        }
    }
    found
}

/// A part of AC-8. The folder of the game comes with projections.
#[tokio::test]
async fn a_song_that_cannot_be_read_stays() {
    let server = TestServer::start().await;
    for song in ["Song", "Other"] {
        TestSong::new(song).write(&server.packs().join("Pack"));
    }
    server.refresh().await;
    // As on a disk that fails: first one song, then its pack.
    for folder in ["Pack/Song", "Pack"] {
        let folder = server.packs().join(folder);
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o000)).unwrap();
        server.refresh().await;
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        let all = json!({"parent": "packs/-", "include_copies": true});
        assert_eq!(server.list("ListSongs", all).await.len(), 2, "{folder:?}");
    }
}

#[tokio::test]
async fn an_empty_library_removes_no_song() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    let second = server.folder().join("second");
    TestSong::new("Other").write(&second.join("Second Pack"));
    let library = json!({"library": {"folder": second}});
    server.admin().call("CreateLibrary", library).await.unwrap();
    server.refresh().await;
    let songs = async || {
        let all = json!({"parent": "packs/-", "include_copies": true});
        server.list("ListSongs", all).await
    };
    let before = songs().await;
    assert_eq!(before.len(), 2);

    fs::remove_dir_all(server.packs().join("Pack")).unwrap();
    server.refresh().await;
    // The watcher starts one more refresh after the removal.
    tokio::time::sleep(server.running.app.config.quiet_time * 2).await;
    server.refresh().await;
    assert_eq!(songs().await, before);
    let states = server.libraries().await;
    let states = states.iter().map(|library: &Json| library["state"].clone());
    assert_eq!(states.collect::<Vec<_>>(), ["FAILED", "ACTIVE"]);
}

/// The folder of the game is a projection with all songs.
#[tokio::test]
async fn existing_library_ac5_the_game_finds_the_same_in_the_second_folder() {
    let server = TestServer::start().await;
    TestSong::new("One").write(&server.packs().join("Pack"));
    TestSong::new("Two").write(&server.packs().join("Other"));
    server.refresh().await;
    server.project(json!({"filter": "true"})).await;
    let cache = tempfile::tempdir().unwrap();
    let judged = deadsync_judge::load(&server.arcade(), cache.path()).unwrap();
    let judged = judged.iter().flat_map(|pack| {
        let charts = pack.songs.iter().flat_map(|song| &song.charts);
        charts.map(|chart| (pack.folder_name.clone(), format!("charts/{}", chart.hash)))
    });
    let charts = server.list("ListCharts", json!({})).await;
    let hash = charts[0]["path"].as_str().unwrap();
    let expected = ["Other", "Pack"].map(|pack| (pack.to_owned(), hash.to_owned()));
    assert_eq!(judged.collect::<Vec<_>>(), expected);
}

#[tokio::test]
async fn existing_library_ac6_the_folder_that_was_there_stays_as_it_was() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    for song in ["One", "Two"] {
        TestSong::new(song).write(&pack);
    }
    fs::write(
        pack.join("Pack.ini"),
        "[Group]\nVersion=1\nSyncOffset=ITG\n",
    )
    .unwrap();
    server.refresh().await;
    let before = tree(&server.packs());
    // Hidden and corrected.
    let hide = json!({"filter": "display_name != \"Two\"", "sync": "NULL_SYNC"});
    server.project(hide).await;
    assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);
    let path = json!({"path": "projections/arcade"});
    server.admin().call("DeleteProjection", path).await.unwrap();
    server.until(async || !server.arcade().exists()).await;
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn existing_library_ac8_an_empty_folder_removes_nothing() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    fs::create_dir_all(server.folder().join("playlists")).unwrap();
    let list = server.folder().join("playlists/All.txt");
    fs::write(&list, "Pack/Song\n").unwrap();
    server.project(json!({"filter": "true"})).await;
    let before = tree(&server.arcade());
    fs::remove_dir_all(server.packs().join("Pack")).unwrap();
    server.refresh().await;
    server.read_small_folders().await;
    let path = json!({"path": "projections/arcade"});
    server
        .member()
        .call("RefreshProjection", path)
        .await
        .unwrap();
    server.settled().await;
    assert_eq!(tree(&server.arcade()), before);
    assert_eq!(fs::read_to_string(list).unwrap(), "Pack/Song\n");
}
