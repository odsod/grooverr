//! Corrections and deletes of packs and songs.

use std::{fs, os::unix::fs::PermissionsExt};

use grooverr::server::caller::Caller;
use grooverr_core::id;
use serde_json::{Value as Json, json};

use crate::support::{TestServer, songs::TestSong};

#[tokio::test]
async fn catalog_update_song_sync_choice_and_clear() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    server.refresh().await;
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
}

#[tokio::test]
async fn catalog_update_pack_correction_and_clear() {
    let server = TestServer::start().await;
    let folder = server.packs().join("Pack");
    TestSong::new("Song").write(&folder);
    server.refresh().await;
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
}

#[tokio::test]
async fn catalog_delete_song_removes_original_and_projection() {
    let server = TestServer::start().await;
    for pack in ["Pack", "Other"] {
        TestSong::new("Same").write(&server.packs().join(pack));
    }
    server.refresh().await;
    add_projection(&server).await;
    for pack in ["Pack", "Other"] {
        let folder = server
            .folder()
            .join("projections/arcade")
            .join(pack)
            .join("Same");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("song.sm"), "old").unwrap();
    }
    let path = song_path("Pack", "Same");
    server
        .admin()
        .call("DeleteSong", json!({"path": path}))
        .await
        .unwrap();

    assert!(!server.packs().join("Pack/Same").exists());
    assert!(server.packs().join("Other/Same").exists());
    assert!(
        !server
            .folder()
            .join("projections/arcade/Pack/Same")
            .exists()
    );
    assert!(
        server
            .folder()
            .join("projections/arcade/Other/Same")
            .exists()
    );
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
    add_projection(&server).await;
    let shown = server.folder().join("projections/arcade/Pack/A");
    fs::create_dir_all(&shown).unwrap();
    fs::write(shown.join("song.sm"), "old").unwrap();

    let failure = server
        .admin()
        .call("DeletePack", json!({"path": pack}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "HAS_CHILDREN");
    assert!(server.packs().join("Pack/A").exists());
    assert!(shown.exists());

    server
        .admin()
        .call("DeletePack", json!({"path": pack, "force": true}))
        .await
        .unwrap();
    assert!(!server.packs().join("Pack").exists());
    assert!(!server.folder().join("projections/arcade/Pack").exists());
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

async fn add_projection(server: &TestServer) {
    let write = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute(
            "INSERT INTO projection (path, display_name, filter, state, create_time, update_time)
                VALUES ('projections/arcade', 'Arcade', 'true', 'ACTIVE', '2026-12-28T00:00:00.000Z',
                    '2026-12-28T00:00:00.000Z')",
            [],
        )?;
        Ok(())
    };
    server
        .running
        .app
        .db
        .write(&Caller::server(), write)
        .await
        .unwrap();
}

fn set_mode(folders: &[std::path::PathBuf], mode: u32) {
    for folder in folders {
        fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
    }
}
