//! Corrections and deletes of packs and songs.

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use grooverr_core::id;
use serde_json::{Value as Json, json};

use crate::{
    projections::songs_in,
    support::{TestServer, songs::TestSong},
};

#[tokio::test]
async fn catalog_update_song_sync_choice_and_clear() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    server.refresh().await;
    server
        .project(json!({"filter": "true", "sync": "NULL_SYNC"}))
        .await;
    let path = song_path("Pack", "Song");
    let before = server
        .member()
        .call("GetSong", json!({"path": path}))
        .await
        .unwrap();
    let file = pack.join("Song/song.sm");
    let bytes = fs::read(&file).unwrap();

    let set = server
        .editor()
        .call(
            "UpdateSong",
            json!({"path": path, "song": {"sync_choice": "ITG_SYNC"}}),
        )
        .await
        .unwrap();
    assert_eq!(set["syncChoice"], "ITG_SYNC");
    assert_eq!(set["sync"], "ITG_SYNC");
    assert_eq!(set["syncReason"], "USER");
    assert_eq!(fs::read(&file).unwrap(), bytes);
    wait_offset(&server, "Pack/Song", 0.0).await;

    let clear = server
        .editor()
        .call(
            "UpdateSong",
            json!({"path": path, "song": {}, "update_mask": "sync_choice"}),
        )
        .await
        .unwrap();
    assert!(clear.get("syncChoice").is_none());
    assert_eq!(clear["sync"], "SYNC_UNKNOWN");
    assert_eq!(clear["syncReason"], "SYNC_REASON_UNKNOWN");
    assert_eq!(clear["updateTime"], before["updateTime"]);
    assert_eq!(fs::read(&file).unwrap(), bytes);
    wait_offset(&server, "Pack/Song", 0.009).await;
}

#[tokio::test]
async fn catalog_update_pack_correction_and_clear() {
    let server = TestServer::start().await;
    let folder = server.packs().join("Pack");
    TestSong::new("Song").write(&folder);
    server.refresh().await;
    server
        .project(json!({"filter": "true", "sync": "NULL_SYNC"}))
        .await;
    let pack = format!("packs/{}", id::from_name("Pack"));
    let before = server
        .member()
        .call("GetPack", json!({"path": pack}))
        .await
        .unwrap();
    let file = folder.join("Song/song.sm");
    let bytes = fs::read(&file).unwrap();

    let changed = server
        .editor()
        .call(
            "UpdatePack",
            json!({
                "path": pack,
                "pack": {
                    "display_name": "Renamed",
                    "series_display_name": "Series",
                    "year": 2004,
                    "sync_choice": "ITG_SYNC",
                },
            }),
        )
        .await
        .unwrap();
    assert_eq!(changed["displayName"], "Renamed");
    assert_eq!(changed["seriesDisplayName"], "Series");
    assert!(changed["series"].as_str().unwrap().starts_with("series/"));
    assert_eq!(changed["year"], 2004);
    assert_eq!(changed["syncChoice"], "ITG_SYNC");
    let song = server.list("ListSongs", json!({"parent": pack})).await;
    assert_eq!(song[0]["sync"], "ITG_SYNC");
    assert_eq!(song[0]["syncReason"], "USER");
    assert_eq!(fs::read(&file).unwrap(), bytes);
    wait_offset(&server, "Pack/Song", 0.0).await;
    let ini = fs::read_to_string(server.arcade().join("Pack/Pack.ini")).unwrap();
    assert!(ini.contains("DisplayTitle=Renamed"), "{ini}");

    let clear = server
        .editor()
        .call(
            "UpdatePack",
            json!({
                "path": pack,
                "pack": {},
                "update_mask": "display_name,series_display_name,year,sync_choice",
            }),
        )
        .await
        .unwrap();
    assert_eq!(clear["displayName"], "Pack");
    assert!(clear.get("series").is_none());
    assert!(clear.get("year").is_none());
    assert!(clear.get("syncChoice").is_none());
    assert_eq!(clear["updateTime"], before["updateTime"]);
    let song = server.list("ListSongs", json!({"parent": pack})).await;
    assert_eq!(song[0]["sync"], "SYNC_UNKNOWN");
    assert_eq!(fs::read(&file).unwrap(), bytes);
    wait_offset(&server, "Pack/Song", 0.009).await;
}

#[tokio::test]
async fn catalog_delete_song_removes_original_and_projection() {
    let server = TestServer::start().await;
    for pack in ["Pack", "Other"] {
        TestSong::new("Same").write(&server.packs().join(pack));
    }
    server.refresh().await;
    server.project(json!({"filter": "true"})).await;
    assert_eq!(songs_in(&server.arcade()), ["Other/Same", "Pack/Same"]);

    let path = song_path("Pack", "Same");
    server
        .admin()
        .call("DeleteSong", json!({"path": path}))
        .await
        .unwrap();

    assert!(!server.packs().join("Pack/Same").exists());
    assert!(server.packs().join("Other/Same").exists());
    assert!(!server.arcade().join("Pack/Same").exists());
    assert!(server.arcade().join("Other/Same").exists());
    let songs = server
        .list(
            "ListSongs",
            json!({"parent": "packs/-", "include_copies": true}),
        )
        .await;
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0]["path"], song_path("Other", "Same"));
    let charts = server.list("ListCharts", json!({})).await;
    assert_eq!(charts.len(), 1);
    assert_eq!(charts[0]["steps"][0]["song"], songs[0]["path"]);

    // The last song of the library is gone before the refresh looks, so it is not `FAILED`.
    server
        .admin()
        .call("DeleteSong", json!({"path": song_path("Other", "Same")}))
        .await
        .unwrap();
    assert!(!server.arcade().join("Other/Same").exists());
    let libraries = server.libraries().await;
    assert_eq!(libraries[0]["state"], "ACTIVE");
    assert_eq!(libraries[0]["songCount"], 0);
}

#[tokio::test]
async fn catalog_delete_pack_needs_force_and_deletes_children() {
    let server = TestServer::start().await;
    let pack = format!("packs/{}", id::from_name("Pack"));
    for song in ["A", "B"] {
        TestSong::new(song).write(&server.packs().join("Pack"));
    }
    server.refresh().await;
    server.project(json!({"filter": "true"})).await;
    assert_eq!(songs_in(&server.arcade()), ["Pack/A", "Pack/B"]);
    let unknown = server.arcade().join("Pack/Unknown.sm");
    fs::write(&unknown, "#TITLE:Unknown;").unwrap();

    let failure = server
        .admin()
        .call("DeletePack", json!({"path": pack}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "HAS_CHILDREN");
    assert!(server.packs().join("Pack/A").exists());
    assert!(server.arcade().join("Pack/A").exists());
    assert!(unknown.exists());

    server
        .admin()
        .call("DeletePack", json!({"path": pack, "force": true}))
        .await
        .unwrap();
    assert!(!server.packs().join("Pack").exists());
    assert!(!server.arcade().join("Pack/A").exists());
    assert!(!server.arcade().join("Pack/B").exists());
    assert!(unknown.exists());
    server
        .until(async || server.settled().await["state"] == "FAILED")
        .await;
    assert!(unknown.exists());
    assert_eq!(
        server.list("ListPacks", json!({})).await,
        Vec::<Json>::new()
    );
    assert_eq!(
        server.list("ListSongs", json!({"parent": "packs/-"})).await,
        Vec::<Json>::new()
    );
    assert_eq!(
        server.list("ListCharts", json!({})).await,
        Vec::<Json>::new()
    );
}

#[tokio::test]
async fn catalog_delete_pack_leaves_a_song_of_another_pack() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Anubis"));
    let second = server.folder().join("second");
    TestSong::new("Anubis").write(&second.join("In The Groove"));
    let library = json!({"library": {"folder": second}});
    server.admin().call("CreateLibrary", library).await.unwrap();
    server.refresh().await;
    let path = format!("packs/{}", id::from_name("Anubis"));
    server
        .admin()
        .call("DeletePack", json!({"path": path, "force": true}))
        .await
        .unwrap();
    assert!(!server.packs().join("Anubis").exists());
    assert!(second.join("In The Groove/Anubis/song.sm").exists());
    let songs = server
        .list(
            "ListSongs",
            json!({"parent": "packs/-", "include_copies": true}),
        )
        .await;
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0]["packDisplayName"], "In The Groove");
}

#[tokio::test]
async fn catalog_delete_refused_readonly_library() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    let folders = [pack.join("Song"), pack.clone(), server.packs()];
    set_mode(&folders, 0o555);
    server.refresh().await;
    let path = song_path("Pack", "Song");
    let failure = server
        .admin()
        .call("DeleteSong", json!({"path": path}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM");
    assert!(
        failure.json["details"]
            .as_array()
            .unwrap()
            .iter()
            .any(|detail| detail["debug"]["reason"] == "STORAGE_FAILED"),
        "{failure}"
    );
    assert!(pack.join("Song/song.sm").exists());
    assert_eq!(
        server
            .list("ListSongs", json!({"parent": "packs/-"}))
            .await
            .len(),
        1
    );
    set_mode(&folders, 0o755);
}

fn song_path(pack: &str, song: &str) -> String {
    format!(
        "packs/{}/songs/{}",
        id::from_name(pack),
        id::from_name(song)
    )
}

fn offset(song: &Path) -> Option<f32> {
    let text = fs::read_to_string(song.join("song.sm")).ok()?;
    text.split("#OFFSET:")
        .nth(1)?
        .split(';')
        .next()?
        .parse()
        .ok()
}

async fn wait_offset(server: &TestServer, song: &str, expected: f32) {
    let folder = server.arcade().join(song);
    server
        .until(async || offset(&folder).is_some_and(|value| (value - expected).abs() < 0.0001))
        .await;
}

fn set_mode(folders: &[std::path::PathBuf], mode: u32) {
    for folder in folders {
        fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
    }
}
