//! Several directories with packs (ADR-0056).

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde_json::{Value as Json, json};

use crate::support::{
    self, TestServer,
    files::{create_link, tree, upload_good, wait_state},
    site::serve,
    songs::{TestSong, song_zip},
};

/// Adds the directory `name`, beside the one that the server has.
async fn add(server: &TestServer, name: &str) -> Json {
    let new = json!({"display_name": name, "directory": server.folder().join(name)});
    let new = json!({ "song_folder": new });
    server
        .admin()
        .call("CreateSongFolder", new)
        .await
        .expect("it is added")
}

/// Why a directory is refused.
async fn refused(server: &TestServer, directory: &Path) -> support::Failure {
    let new = json!({"song_folder": {"directory": directory}});
    let answer = server.admin().call("CreateSongFolder", new).await;
    answer.expect_err("it is refused")
}

async fn update(server: &TestServer, path: &Json, change: Json) -> Json {
    let change = json!({"path": path, "song_folder": change});
    let answer = server.admin().call("UpdateSongFolder", change).await;
    answer.expect("it is changed")
}

async fn all_songs(server: &TestServer) -> Vec<Json> {
    let all = json!({"parent": "packs/-", "include_copies": true});
    server.list("ListSongs", all).await
}

/// When each file and folder was changed.
fn times(folder: &Path) -> BTreeMap<PathBuf, SystemTime> {
    let times = tree(folder).into_keys().map(|path| {
        let changed = fs::metadata(folder.join(&path)).unwrap().modified();
        (path, changed.unwrap())
    });
    times.collect()
}

#[tokio::test]
async fn one_pack_in_two_song_folders_is_two_packs_and_a_list_has_its_song_once() {
    let server = TestServer::start().await;
    let other = add(&server, "other").await;
    for folder in [server.packs(), server.folder().join("other")] {
        TestSong::new("Song").write(&folder.join("Both"));
    }
    server.refresh().await;
    let packs = server.list("ListPacks", json!({})).await;
    assert_eq!(packs.len(), 2);
    assert_ne!(packs[0]["path"], packs[1]["path"]);
    let filter = format!("song_folder == {}", other["path"]);
    let second = server.list("ListPacks", json!({ "filter": filter })).await;
    assert_eq!(second.len(), 1);
    assert_eq!(second[0]["songFolder"], other["path"]);
    // A copy is not in the list of songs, as in one song folder.
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);

    let playlists = server.folder().join("playlists");
    fs::create_dir_all(&playlists).unwrap();
    fs::write(playlists.join("Mine.txt"), "Both/Song\n").unwrap();
    server.read_small_folders().await;
    let songs_of_list = async || {
        let list = json!({"view": "FULL"});
        let lists = server.list("ListPlaylists", list).await;
        let entries = lists[0]["sections"][0]["entries"].as_array().unwrap();
        let songs = entries.iter().map(|entry| entry["song"].clone());
        songs.collect::<Vec<_>>()
    };
    let pack_of = |songs: &[Json]| {
        assert_eq!(songs.len(), 1, "{songs:?}");
        let path = songs[0].as_str().unwrap();
        path.split("/songs/").next().unwrap().to_owned()
    };
    // The first song folder wins, also after another one is the first.
    assert_eq!(pack_of(&songs_of_list().await), support::pack_path("Both"));
    update(&server, &other["path"], json!({"position": 1})).await;
    assert_eq!(json!(pack_of(&songs_of_list().await)), second[0]["path"]);

    // To delete one leaves the other.
    let delete = json!({"path": second[0]["path"], "force": true});
    server.admin().call("DeletePack", delete).await.unwrap();
    assert!(server.packs().join("Both/Song/song.sm").exists());
    assert!(!server.folder().join("other/Both").exists());
    assert_eq!(pack_of(&songs_of_list().await), support::pack_path("Both"));
}

#[tokio::test]
async fn existing_library_ac12_to_add_and_take_away_a_song_folder_changes_no_file() {
    let server = TestServer::start().await;
    let directory = server.folder().join("other");
    TestSong::new("Song").write(&directory.join("Pack"));
    let before = (tree(&directory), times(&directory));
    let other = add(&server, "other").await;
    server.refresh().await;
    assert_eq!(all_songs(&server).await.len(), 1);
    let delete = json!({"path": other["path"]});
    server
        .admin()
        .call("DeleteSongFolder", delete)
        .await
        .unwrap();
    assert_eq!(all_songs(&server).await.len(), 0);
    let songs = json!({"filter": "display_name == \"Song\""});
    assert_eq!(server.list("ListCharts", songs).await.len(), 0);
    assert_eq!((tree(&directory), times(&directory)), before);
    // And back again, with the same paths.
    let again = add(&server, "other").await;
    assert_eq!(again["path"], other["path"]);
    server.refresh().await;
    assert_eq!(all_songs(&server).await.len(), 1);
}

#[tokio::test]
async fn a_song_folder_that_moves_keeps_the_paths_of_its_packs() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    let before = all_songs(&server).await;
    let moved = server.folder().join("new disk");
    fs::rename(server.packs(), &moved).unwrap();
    let path = json!(support::song_folder());
    let updated = update(&server, &path, json!({"directory": moved})).await;
    assert_eq!(updated["directory"], json!(moved));
    assert_eq!(updated["state"], "INITIALIZING");
    server.refresh().await;
    let after = all_songs(&server).await;
    assert_eq!(after.len(), 1);
    assert_eq!(after[0]["path"], before[0]["path"]);
}

#[tokio::test]
async fn a_directory_that_does_not_fit_is_refused() {
    let server = TestServer::start().await;
    let outside = tempfile::tempdir().unwrap();
    let away = refused(&server, outside.path()).await;
    assert_eq!(away.reason, "INVALID_FIELD", "{away}");
    let inside = refused(&server, &server.packs().join("Pack")).await;
    assert_eq!(inside.reason, "INVALID_FIELD", "{inside}");
    assert!(
        inside.to_string().contains(&support::song_folder()),
        "{inside}"
    );
    let around = refused(&server, server.folder()).await;
    assert_eq!(around.reason, "INVALID_FIELD", "{around}");
    let same = refused(&server, &server.packs()).await;
    assert_eq!(same.reason, "ALREADY_EXISTS", "{same}");
    // A link that leads out of the data directory is no way around it.
    let link = server.folder().join("link");
    std::os::unix::fs::symlink(outside.path(), &link).unwrap();
    let linked = refused(&server, &link).await;
    assert_eq!(linked.reason, "INVALID_FIELD", "{linked}");
    assert_eq!(server.list("ListSongFolders", json!({})).await.len(), 1);
}

#[tokio::test]
async fn a_song_folder_without_a_directory_gets_one_from_grooverr() {
    let server = TestServer::start().await;
    let new = json!({"song_folder": {}});
    let new = server.admin().call("CreateSongFolder", new).await.unwrap();
    assert_eq!(new["directory"], json!(server.folder().join("songs")));
    assert_eq!(new["position"], 2);
    assert!(server.folder().join("songs").is_dir());
}

#[tokio::test]
async fn a_new_position_moves_the_others() {
    let server = TestServer::start().await;
    for name in ["B", "C"] {
        add(&server, name).await;
    }
    let names = async || {
        let all = server.list("ListSongFolders", json!({})).await;
        let positions = all.iter().map(|folder| folder["position"].as_i64());
        assert!(positions.eq((1..=3).map(Some)), "{all:?}");
        let names = all.iter().map(|folder| folder["displayName"].as_str());
        names.map(Option::unwrap).collect::<String>()
    };
    assert_eq!(names().await, "PacksBC");
    let first = json!(support::song_folder());
    update(&server, &first, json!({"position": 9})).await;
    assert_eq!(names().await, "BCPacks");
    update(&server, &first, json!({"position": 2})).await;
    assert_eq!(names().await, "BPacksC");
}

#[tokio::test]
async fn a_download_goes_to_the_first_song_folder_or_to_the_chosen_one() {
    let server = TestServer::start().await;
    let other = add(&server, "other").await;
    let first = upload_good(&server, "First.zip", song_zip("First", &["One"])).await;
    assert_eq!(first["songFolder"], support::song_folder());
    assert!(server.packs().join("First/One/song.sm").exists());

    let url = serve(song_zip("Second", &["Two"])).await;
    let second = json!({"download": {"url": url, "song_folder": other["path"]}});
    let second = server.editor().call("CreateDownload", second).await;
    let second = second.unwrap()["path"].as_str().unwrap().to_owned();
    let second = wait_state(&server, &second, "SUCCEEDED").await;
    assert_eq!(second["songFolder"], other["path"]);
    assert!(server.folder().join("other/Second/Two/song.sm").exists());
    let packs = server.list("ListPacks", json!({})).await;
    let second_pack = packs.iter().find(|pack| pack["folderName"] == "Second");
    assert_eq!(second["packs"], json!([second_pack.unwrap()["path"]]));

    let nowhere = json!({"download": {"url": url, "song_folder": "song-folders/nope"}});
    let nowhere = server.editor().call("CreateDownload", nowhere).await;
    assert_eq!(nowhere.unwrap_err().reason, "NOT_FOUND");
}

#[tokio::test]
async fn without_a_song_folder_a_download_says_what_to_do() {
    let server = TestServer::start().await;
    let delete = json!({"path": support::song_folder()});
    server
        .admin()
        .call("DeleteSongFolder", delete)
        .await
        .unwrap();
    let download = json!({"download": {"url": "https://example.com/pack.zip"}});
    let refused = server.editor().call("CreateDownload", download).await;
    let refused = refused.unwrap_err();
    assert!(
        refused.to_string().contains("CreateSongFolder"),
        "{refused}"
    );
}

#[tokio::test]
async fn another_try_goes_to_a_song_folder_that_is_there() {
    let server = TestServer::start().await;
    // Nobody listens there any more.
    let gone = std::net::TcpListener::bind("127.0.0.1:0").map(|all| all.local_addr());
    let gone = gone.unwrap().unwrap();
    let made = create_link(&server, &format!("http://{gone}/pack.zip")).await;
    let path = made["path"].as_str().unwrap();
    wait_state(&server, path, "FAILED").await;
    let delete = json!({"path": support::song_folder()});
    let deleted = server.admin().call("DeleteSongFolder", delete).await;
    deleted.unwrap();

    let retry = json!({ "path": path });
    let refused = server.editor().call("RetryDownload", retry.clone()).await;
    let refused = refused.unwrap_err();
    assert!(
        refused.to_string().contains("CreateSongFolder"),
        "{refused}"
    );
    let other = add(&server, "other").await;
    let again = server.editor().call("RetryDownload", retry).await;
    assert_eq!(again.unwrap()["songFolder"], other["path"]);
}

#[tokio::test]
async fn a_directory_does_not_change_while_a_download_writes_in_it() {
    let server = TestServer::start().await;
    // A site that never answers.
    let slow = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/slow.zip", slow.local_addr().unwrap());
    let made = create_link(&server, &url).await;
    let path = support::song_folder();
    let new = json!({"path": path, "song_folder": {"directory": server.folder().join("new")}});
    for (method, request) in [
        ("UpdateSongFolder", new),
        ("DeleteSongFolder", json!({ "path": path })),
    ] {
        let answer = server.admin().call(method, request.clone()).await;
        assert_eq!(answer.unwrap_err().reason, "BUSY", "{method}");
    }
    // The name can change, because nothing moves.
    update(&server, &json!(path), json!({"display_name": "New"})).await;
    let delete = json!({"path": made["path"]});
    server
        .editor()
        .call("DeleteDownload", delete)
        .await
        .unwrap();
    let delete = json!({ "path": path });
    server
        .admin()
        .call("DeleteSongFolder", delete)
        .await
        .unwrap();
}

#[tokio::test]
async fn detect_finds_directories_with_packs_and_adds_none() {
    let server = TestServer::start().await;
    TestSong::new("One").write(&server.folder().join("deadsync/songs/Pack"));
    for pack in ["A", "B"] {
        TestSong::new("Two").write(&server.folder().join("disk").join(pack));
    }
    fs::create_dir_all(server.folder().join("photos/2020")).unwrap();
    let found = server.admin().call("DetectSongFolders", json!({})).await;
    let found = found.unwrap();
    let folders = found["songFolders"].as_array().unwrap();
    let folders = folders.iter().map(|folder| {
        assert_eq!(folder["writable"], true);
        assert!(folder.get("path").is_none());
        (folder["directory"].clone(), folder["packCount"].clone())
    });
    let expected = [("disk", 2), ("deadsync/songs", 1)]
        .map(|(place, packs)| (json!(server.folder().join(place)), json!(packs)));
    assert_eq!(folders.collect::<Vec<_>>(), expected);
    let others = found["otherDirectories"].as_array().unwrap();
    assert!(others.contains(&json!(server.folder().join("photos"))));
    assert_eq!(server.list("ListSongFolders", json!({})).await.len(), 1);

    // What it found can be given to CreateSongFolder as it is.
    let new = json!({"song_folder": found["songFolders"][1]});
    let new = server.admin().call("CreateSongFolder", new).await.unwrap();
    assert_eq!(new["state"], "INITIALIZING");
    let refused = server.editor().call("DetectSongFolders", json!({})).await;
    assert_eq!(refused.unwrap_err().reason, "ROLE_TOO_LOW");
}
