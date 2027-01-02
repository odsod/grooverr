//! Playlists, and their files.

use std::{fs, os::unix::fs::PermissionsExt};

use grooverr::{game, player, playlist};
use serde_json::{Value as Json, json};

use crate::{
    players::write_later,
    support::{self, TestServer, songs::TestSong},
};

/// A server with the songs `First`, `Second` and `Third` in the pack `Pack`, and their paths.
async fn with_songs() -> (TestServer, Vec<String>) {
    let server = TestServer::start().await;
    for title in ["First", "Second", "Third"] {
        TestSong::new(title).write(&server.packs().join("Pack"));
    }
    server.refresh().await;
    let all = json!({"parent": "packs/-", "include_copies": true});
    let songs = server.list("ListSongs", all).await;
    let paths = songs
        .iter()
        .map(|song| song["path"].as_str().unwrap().to_owned());
    let paths = paths.collect();
    (server, paths)
}

#[tokio::test]
async fn players_ac1_deadsync_reads_playlists() {
    let (server, songs) = with_songs().await;
    let sections = json!([
        {"entries": [{"song": songs[2]}]},
        {"displayName": "Warm up", "entries": [{"song": songs[0]}, {"unresolvedSong": "Gone/Song"}]},
        {"displayName": "Last", "entries": [{"song": songs[1]}, {"song": songs[0]}]},
    ]);
    let playlist = json!({"playlist": {"display_name": "Party", "sections": sections}});
    let made = server
        .member()
        .call("CreatePlaylist", playlist)
        .await
        .unwrap();
    assert_eq!(made["songCount"], 5);
    assert_eq!(
        made["sections"][1]["entries"][1],
        json!({"unresolvedSong": "Gone/Song"})
    );
    assert_eq!(made["sections"][0]["entries"][0]["displayName"], "Third");

    let cache = tempfile::tempdir().unwrap();
    deadsync_judge::load(&server.packs(), cache.path()).unwrap();
    let text = fs::read_to_string(server.folder().join("playlists/Party.txt")).unwrap();
    let simfile = |title: &str| server.packs().join("Pack").join(title).join("song.sm");
    let judged = deadsync_judge::playlist(&text, "Party");
    let judged = judged
        .into_iter()
        .map(|section| (section.name, section.songs));
    assert_eq!(
        judged.collect::<Vec<_>>(),
        [
            ("Party".to_owned(), vec![simfile("Third")]),
            ("Warm up".to_owned(), vec![simfile("First")]),
            ("Last".to_owned(), vec![simfile("Second"), simfile("First")]),
        ]
    );
}

#[tokio::test]
async fn songs_come_and_go_all_or_none() {
    let (server, songs) = with_songs().await;
    let member = server.member();
    let playlist = json!({"playlist": {"display_name": "Party"}});
    let made = member.call("CreatePlaylist", playlist).await.unwrap();
    let path = &made["path"];
    let titles = |playlist: &Json| {
        let sections = playlist["sections"].as_array().cloned().unwrap_or_default();
        let sections = sections.into_iter().map(|section| {
            let entries = section["entries"].as_array().cloned().unwrap_or_default();
            let titles = entries.iter().map(|entry| entry["displayName"].clone());
            json!([section["displayName"], titles.collect::<Vec<_>>()])
        });
        json!(sections.collect::<Vec<_>>())
    };
    let add = |song: &str, section: &str| json!({"path": path, "song": song, "section": section});

    member
        .call("AddPlaylistSong", add(&songs[0], ""))
        .await
        .unwrap();
    let all = json!({"path": path, "requests": [add(&songs[1], "New"), add(&songs[0], "New"), add(&songs[2], "")]});
    let added = member.call("BatchAddPlaylistSongs", all).await.unwrap();
    assert_eq!(
        titles(&added),
        json!([[null, ["First"]], ["New", ["Second", "Third"]]])
    );
    // One that is not there stops all of them.
    let gone = songs[0].replace("first", "gone");
    let remove = |song: &str| json!({"path": path, "song": song});
    let some = json!({"path": path, "requests": [remove(&songs[0]), remove(&gone)]});
    let failure = member.call("BatchRemovePlaylistSongs", some).await;
    assert_eq!(failure.unwrap_err().reason, "NOT_FOUND");
    let removed = member.call("RemovePlaylistSong", remove(&songs[1])).await;
    let removed = removed.unwrap();
    assert_eq!(
        titles(&removed),
        json!([[null, ["First"]], ["New", ["Third"]]])
    );
    // Again is no change, and no edit.
    let again = member.call("RemovePlaylistSong", remove(&songs[1])).await;
    assert_eq!(again.unwrap(), removed);

    let has = json!({"filter": format!("has_song(\"{}\")", songs[2])});
    assert_eq!(server.list("ListPlaylists", has).await.len(), 1);
    let on = json!({"parent": "packs/-", "include_copies": true, "filter": format!("in_playlist({path})")});
    assert_eq!(
        server.list("ListSongs", on).await.len(),
        3,
        "they are copies"
    );
}

#[tokio::test]
async fn an_edit_of_another_is_not_lost() {
    let (server, songs) = with_songs().await;
    let member = server.member();
    let playlist = json!({"playlist": {"display_name": "Party"}});
    let made = member.call("CreatePlaylist", playlist).await.unwrap();
    // A person edits the file, and Grooverr has not seen it yet.
    let file = server.folder().join("playlists/Party.txt");
    write_later(&file, "Pack/Second\n");
    let update = |etag: &Json| {
        let sections = json!([{"entries": [{"song": songs[0]}]}]);
        json!({"path": made["path"], "playlist": {"etag": etag, "sections": sections}})
    };
    let failure = member.call("UpdatePlaylist", update(&made["etag"])).await;
    assert_eq!(failure.unwrap_err().reason, "ETAG_MISMATCH");
    let path = json!({"path": made["path"]});
    let now = member.call("GetPlaylist", path.clone()).await.unwrap();
    assert_eq!(now["sections"][0]["entries"][0]["song"], json!(songs[1]));
    let updated = member.call("UpdatePlaylist", update(&now["etag"])).await;
    assert_eq!(updated.unwrap()["songCount"], 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), "Pack/First\n");

    // Another one is left. Without any, it is a problem and not a change.
    fs::rename(&file, file.with_file_name("Other.txt")).unwrap();
    server.read_small_folders().await;
    let failure = member.call("GetPlaylist", path).await.unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");
}

#[tokio::test]
async fn a_new_name_moves_the_file() {
    let server = TestServer::start().await;
    let (_, player) = server.player("Ann", "users/member").await;
    let member = server.member();
    let create = |name| json!({"playlist": {"display_name": name, "player": "players/me"}});
    let made = member.call("CreatePlaylist", create("One")).await.unwrap();
    member.call("CreatePlaylist", create("Two")).await.unwrap();
    let rename = |path: &Json, name| json!({"path": path, "display_name": name});
    let taken = member.call("RenamePlaylist", rename(&made["path"], "Two"));
    assert_eq!(taken.await.unwrap_err().reason, "ALREADY_EXISTS");
    let renamed = member.call("RenamePlaylist", rename(&made["path"], "Three"));
    let renamed = renamed.await.unwrap();
    assert_eq!(renamed["createTime"], made["createTime"]);
    assert_ne!(renamed["path"], made["path"]);
    let files = fs::read_dir(player.join("playlists")).unwrap();
    let files = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    let mut files = files.collect::<Vec<_>>();
    files.sort();
    assert_eq!(files, ["Three.txt", "Two.txt"]);
}

#[tokio::test]
async fn a_playlist_that_cannot_be_read_is_not_gone() {
    let server = TestServer::start().await;
    server.player("Ann", "users/member").await;
    let playlist = json!({"playlist": {"display_name": "Mine", "player": "players/me"}});
    let member = server.member();
    member.call("CreatePlaylist", playlist).await.unwrap();
    let paths = async || {
        let playlists = server.list("ListPlaylists", json!({})).await;
        let paths = playlists.iter().map(|playlist| playlist["path"].clone());
        paths.collect::<Vec<_>>()
    };
    let before = paths().await;
    assert_eq!(before.len(), 1);

    let profiles = server.folder().join("save/profiles");
    let away = server.folder().join("away");
    let app = &server.running.app;
    let own = app.db.read(player::profiles).await.unwrap();
    let game = app.db.read(|conn| game::get(conn, &support::game()));
    let folders = game::folders_of(&game.await.unwrap()).unwrap();
    fs::rename(&profiles, &away).unwrap();
    // The disk goes away after the profiles were read, and before their playlists.
    let files = app.files.lock().await;
    let read = playlist::read_files(app, &files, &support::game(), &folders, Some(&own)).await;
    read.unwrap();
    drop(files);
    assert_eq!(paths().await, before);
    fs::rename(&away, &profiles).unwrap();

    let file = profiles.join("Ann/playlists/Mine.txt");
    fs::write(&file, "Pack/Song").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    server.read_small_folders().await;
    assert_eq!(paths().await, before);
}
