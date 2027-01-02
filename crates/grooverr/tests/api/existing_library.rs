//! A person who has songs already.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use deadsync_judge::ScoreFile;
use grooverr::server::start::start;
use serde_json::json;

use crate::support::{Client, PASSWORD, TestServer, config, files::tree, hash_of, songs::TestSong};

/// A part of AC-5: correct and restore all, and the packs are as before.
#[tokio::test]
async fn existing_library_ac5_correct_and_restore_all() {
    let server = TestServer::start().await;
    let first = server.packs().join("Pack");
    TestSong::new("One").write(&first);
    fs::write(
        first.join("Pack.ini"),
        "[Group]\nVersion=1\nSyncOffset=ITG\n",
    )
    .unwrap();
    TestSong::new("Two").write(&server.packs().join("Other"));
    server.refresh().await;
    let before = tree(&server.packs());
    let packs = server.list("ListPacks", json!({})).await;
    for pack in &packs {
        let path = pack["path"].as_str().unwrap();
        server
            .editor()
            .call(
                "UpdatePack",
                json!({
                    "path": path,
                    "pack": {"display_name": "Changed", "series_display_name": "Series", "year": 2001},
                }),
            )
            .await
            .unwrap();
        server.fix_pack(path).await.unwrap();
        server
            .editor()
            .call("RestorePack", json!({"path": path}))
            .await
            .unwrap();
    }
    assert_eq!(tree(&server.packs()), before);
}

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
    // What was found is confirmed as it is.
    let found = ann.call("DetectSongFolders", json!({})).await.unwrap();
    assert_eq!(found["songFolders"].as_array().unwrap().len(), 1);
    let new = json!({"song_folder": found["songFolders"][0]});
    ann.call("CreateSongFolder", new).await.unwrap();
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
    let profile = folder.path().join("save/profiles/Ann");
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
    let of_the_user = [&packs, &folder.path().join("save/profiles"), &playlists].map(Clone::clone);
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
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let entries = json!([{"entries": [{"song": songs[1]["path"]}, {"song": songs[0]["path"]}]}]);
    let list = json!({"playlist": {"display_name": "Party", "sections": entries}});
    server.call("CreatePlaylist", list).await;
    let charts = json!({"filter": "display_name == \"Two\""});
    let charts = server.list("ListCharts", charts).await;
    let heart = json!({"parent": "players/me", "favorite": {"chart": charts[0]["path"]}});
    server.call("CreateFavorite", heart).await;

    let folder = server.stop().await;
    fs::remove_dir_all(folder.path().join("config")).unwrap();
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
    let mut folders = vec![folder.join("save/profiles"), folder.join("playlists")];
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

/// A song that cannot be read stays in the library.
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
async fn a_pack_that_cannot_be_read_is_a_problem_of_its_song_folder() {
    let server = TestServer::start().await;
    for pack in ["Pack", "Other"] {
        TestSong::new("Song").write(&server.packs().join(pack));
    }
    let pack = server.packs().join("Pack");
    fs::set_permissions(&pack, fs::Permissions::from_mode(0o000)).unwrap();
    server.refresh().await;
    // Before the right is back, because then the watcher reads it again.
    let song_folder = server.song_folder().await;
    fs::set_permissions(&pack, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(song_folder["state"], "ACTIVE");
    assert_eq!(song_folder["problems"][0]["directory"], json!(pack));
}

#[tokio::test]
async fn existing_library_ac8_an_empty_folder_removes_nothing() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    fs::create_dir_all(server.folder().join("playlists")).unwrap();
    let list = server.folder().join("playlists/All.txt");
    fs::write(&list, "Pack/Song\n").unwrap();
    fs::remove_dir_all(server.packs().join("Pack")).unwrap();
    server.refresh().await;
    server.read_small_folders().await;
    assert_eq!(server.song_folder().await["state"], "FAILED");
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);
    assert_eq!(fs::read_to_string(list).unwrap(), "Pack/Song\n");
}

/// For each folder of the user: whatever is left in it, a disk that is not there looks the same.
#[tokio::test]
async fn existing_library_ac11_nothing_left_is_a_problem_and_not_a_change() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    server.player("Ann", "users/member").await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let course = json!({"display_name": "Friday", "entries": [{"song": songs[0]["path"], "difficulty": "HARD"}]});
    let course = json!({ "course": course });
    let course = server.admin().call("CreateCourse", course).await.unwrap();
    let playlist = json!({"playlist": {"display_name": "Mine"}});
    let playlist = server.call("CreatePlaylist", playlist).await;
    let all = async || {
        server.read_small_folders().await;
        let mut all = Vec::new();
        for list in ["ListPlayers", "ListCourses", "ListPlaylists"] {
            all.push(server.list(list, json!({})).await);
        }
        (all, server.list("ListHealthIssues", json!({})).await)
    };
    let (before, issues) = all().await;
    assert!(before.iter().all(|list| list.len() == 1), "{before:?}");
    assert_eq!(issues.len(), 0, "{issues:?}");

    let names = ["save/profiles", "courses", "playlists"];
    let folders = names.map(|name| server.folder().join(name));
    let away = names.map(|name| server.folder().join(format!("{name}-away")));
    let gone = || {
        for (folder, away) in folders.iter().zip(&away) {
            fs::rename(folder, away).unwrap();
        }
    };
    let empty = || folders.iter().for_each(|dir| fs::create_dir(dir).unwrap());
    let leftover = || {
        for folder in &folders {
            fs::create_dir(folder.join(".sync")).unwrap();
            fs::write(folder.join(".ignore"), "stats.bin").unwrap();
        }
    };
    for (what, change) in [
        ("gone", &gone as &dyn Fn()),
        ("empty", &empty),
        ("leftover", &leftover),
    ] {
        server.locked(change).await;
        let (now, issues) = all().await;
        assert_eq!(now, before, "{what}");
        let blamed = issues.iter().map(|issue| &issue["problem"]["directory"]);
        let blamed = blamed.map(|folder| PathBuf::from(folder.as_str().unwrap()));
        let blamed = blamed.collect::<BTreeSet<_>>();
        assert_eq!(blamed, BTreeSet::from(folders.clone()), "{what}");
    }

    // A person who did delete them says so in Grooverr.
    for (method, path) in [
        ("DeleteCourse", &course["path"]),
        ("DeletePlaylist", &playlist["path"]),
    ] {
        let path = json!({ "path": path });
        server.admin().call(method, path).await.unwrap();
    }
    let (now, issues) = all().await;
    assert_eq!((now[1].len(), now[2].len()), (0, 0));
    assert_eq!(issues.len(), 1, "{issues:?}");

    // With the disk, all of it is there again.
    let back = || {
        for (folder, away) in folders.iter().zip(&away) {
            fs::remove_dir_all(folder).unwrap();
            fs::rename(away, folder).unwrap();
        }
    };
    server.locked(back).await;
    let (now, issues) = all().await;
    assert!(now.iter().all(|list| list.len() == 1), "{now:?}");
    assert_eq!(issues.len(), 0, "{issues:?}");
}

/// The other side of AC-11: while others are left, one that is deleted is gone.
#[tokio::test]
async fn existing_library_ac11_one_of_several_can_go() {
    let server = TestServer::start().await;
    server.player("Ann", "users/member").await;
    let (_, bob) = server.player("Bob", "users/editor").await;
    for name in ["One", "Two"] {
        let playlist = json!({"playlist": {"display_name": name}});
        server.call("CreatePlaylist", playlist).await;
    }
    let two = server.folder().join("playlists/Two.txt");
    let delete = || {
        fs::remove_dir_all(bob).unwrap();
        fs::remove_file(two).unwrap();
    };
    server.locked(delete).await;
    server.read_small_folders().await;
    for (list, left) in [("ListPlayers", "Ann"), ("ListPlaylists", "One")] {
        let found = server.list(list, json!({})).await;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["displayName"], left);
    }
}
