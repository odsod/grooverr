//! A person who has songs already.

use std::{collections::BTreeMap, fs, path::Path};

use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::support::{Client, PASSWORD, TestServer, config, songs::TestSong};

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
    assert_eq!(songs().await, before);
    let states = server.libraries().await;
    let states = states.iter().map(|library: &Json| library["state"].clone());
    assert_eq!(states.collect::<Vec<_>>(), ["FAILED", "ACTIVE"]);
}
