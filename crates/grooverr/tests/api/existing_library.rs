//! A person who has songs already.

use std::{collections::BTreeMap, fs, os::unix::fs::PermissionsExt, path::Path};

use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::{
    projections::{songs_in, tree},
    support::{Client, PASSWORD, TestServer, config, songs::TestSong},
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
        // Not as grooverr writes it: line ends of Windows, an empty line, and another folder name.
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
