//! Corrections and deletes of packs and songs.

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use grooverr::server::caller::Caller;
use grooverr_core::id;
use serde_json::{Value as Json, json};

use crate::support::{TestServer, files::tree, songs::TestSong};

#[tokio::test]
async fn corrections_update_pack_writes_pack_ini_and_clears() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    server.refresh().await;
    let path = pack_path("Pack");
    let before = server
        .member()
        .call("GetPack", json!({"path": path}))
        .await
        .unwrap();
    let song_file = pack.join("Song/song.sm");
    let song_bytes = fs::read(&song_file).unwrap();
    assert!(!pack.join("Pack.ini").exists());

    let changed = server
        .editor()
        .call(
            "UpdatePack",
            json!({
                "path": path,
                "pack": {
                    "display_name": "Renamed",
                    "series_display_name": "Series",
                    "year": 2004,
                },
            }),
        )
        .await
        .unwrap();
    assert_eq!(changed["displayName"], "Renamed");
    assert_eq!(changed["seriesDisplayName"], "Series");
    assert_eq!(changed["year"], 2004);
    assert_eq!(changed["sync"], "SYNC_UNKNOWN");
    assert_eq!(changed["corrected"], true);
    assert_eq!(changed["createTime"], before["createTime"]);
    let ini = fs::read_to_string(pack.join("Pack.ini")).unwrap();
    assert!(ini.contains("DisplayTitle=Renamed"), "{ini}");
    assert!(ini.contains("Series=Series"), "{ini}");
    assert!(ini.contains("Year=2004"), "{ini}");
    assert_eq!(fs::read(pack.join("._grooverr/Pack.ini")).unwrap(), b"");
    assert_eq!(fs::read(&song_file).unwrap(), song_bytes);

    let clear = server
        .editor()
        .call(
            "UpdatePack",
            json!({
                "path": path,
                "pack": {},
                "update_mask": "display_name,series_display_name,year",
            }),
        )
        .await
        .unwrap();
    assert_eq!(clear["displayName"], "Pack");
    assert!(clear.get("series").is_none());
    assert!(clear.get("year").is_none());
    let ini = fs::read_to_string(pack.join("Pack.ini")).unwrap();
    assert!(ini.contains("DisplayTitle=\n"), "{ini}");
    assert!(ini.contains("Series=\n"), "{ini}");
    assert!(ini.contains("Year=\n"), "{ini}");
    assert_eq!(fs::read(pack.join("._grooverr/Pack.ini")).unwrap(), b"");
    assert_eq!(fs::read(&song_file).unwrap(), song_bytes);
}

#[tokio::test]
async fn search_by_pack_name_follows_pack_ini() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    server.refresh().await;
    let path = pack_path("Pack");
    server
        .editor()
        .call(
            "UpdatePack",
            json!({"path": path, "pack": {"display_name": "Old Name"}}),
        )
        .await
        .unwrap();
    let old = json!({"parent": "packs/-", "filter": "search(\"old\")"});
    assert_eq!(server.list("ListSongs", old).await.len(), 1);
    server
        .editor()
        .call(
            "UpdatePack",
            json!({"path": path, "pack": {"display_name": "Renamed Pack"}}),
        )
        .await
        .unwrap();
    let renamed = json!({"parent": "packs/-", "filter": "search(\"renamed\")"});
    assert_eq!(server.list("ListSongs", renamed).await.len(), 1);
    let old = json!({"parent": "packs/-", "filter": "search(\"old\")"});
    assert_eq!(server.list("ListSongs", old).await.len(), 0);

    write_ini(&pack, "DisplayTitle=By Hand\n");
    server.refresh().await;
    let hand = json!({"parent": "packs/-", "filter": "search(\"hand\")"});
    assert_eq!(server.list("ListSongs", hand).await.len(), 1);
    let old = json!({"parent": "packs/-", "filter": "search(\"renamed\")"});
    assert_eq!(server.list("ListSongs", old).await.len(), 0);
}

#[tokio::test]
async fn library_ac1_names_series_year_sync_restore_is_identical() {
    let server = TestServer::start().await;
    let with_ini = server.packs().join("WithIni");
    TestSong::new("One").write(&with_ini);
    write_ini(
        &with_ini,
        "DisplayTitle=Old\nSeries=Old Series\nYear=1999\nSyncOffset=ITG\n",
    );
    let no_ini = server.packs().join("NoIni");
    TestSong::new("Two").write(&no_ini);
    server.refresh().await;
    let before = tree(&server.packs());
    let packs = server.list("ListPacks", json!({})).await;
    for pack in &packs {
        let path = pack["path"].as_str().unwrap();
        let changed = server
            .editor()
            .call(
                "UpdatePack",
                json!({
                    "path": path,
                    "pack": {
                        "display_name": "Changed",
                        "series_display_name": "New Series",
                        "year": 2020,
                    },
                }),
            )
            .await
            .unwrap();
        assert_eq!(changed["displayName"], "Changed");
        let corrected = server
            .editor()
            .call("CorrectPackSync", json!({"path": path}))
            .await
            .unwrap();
        assert_eq!(corrected["sync"], "NULL_SYNC");
        assert_eq!(corrected["corrected"], true);
        let restored = server
            .editor()
            .call("RestorePack", json!({"path": path}))
            .await
            .unwrap();
        assert_eq!(restored["corrected"], false);
    }
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn library_ac2_offsets_move_once_and_hashes_stay() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Sm").write(&pack);
    let ssc_dir = pack.join("Ssc");
    TestSong::new("Ssc").write(&pack);
    fs::remove_file(pack.join("Ssc/song.sm")).unwrap();
    fs::write(
        ssc_dir.join("song.ssc"),
        "#VERSION:0.83;\n#TITLE:Ssc;\n#ARTIST:Tester;\n#MUSIC:song.wav;\n#OFFSET:0.100;\n\
         #BPMS:0=120;\n#STOPS:;\n#NOTEDATA:;\n#offset:0.200;\n#STEPSTYPE:dance-single;\n\
         #DIFFICULTY:Hard;\n#METER:7;\n#NOTES:\n0100\n0010\n0001\n1000\n;\n",
    )
    .unwrap();
    server.refresh().await;
    let pack_path = pack_path("Pack");
    let charts_before = server.list("ListCharts", json!({})).await;
    let charts_before = charts_before
        .iter()
        .map(|chart| chart["path"].as_str().unwrap().to_owned())
        .collect::<std::collections::BTreeSet<_>>();

    let sm_path = song_path_in("Pack", "Sm");
    let sm = server
        .editor()
        .call("CorrectSongSync", json!({"path": sm_path}))
        .await
        .unwrap();
    assert_eq!(sm["corrected"], true);
    assert_eq!(sm["sync"], "NULL_SYNC");
    let sm_bytes = fs::read(pack.join("Sm/song.sm")).unwrap();
    assert!(String::from_utf8_lossy(&sm_bytes).contains("#OFFSET:0.000;"));
    let ssc_before = fs::read(ssc_dir.join("song.ssc")).unwrap();
    assert!(String::from_utf8_lossy(&ssc_before).contains("#OFFSET:0.100;"));

    let corrected = server
        .editor()
        .call("CorrectPackSync", json!({"path": pack_path}))
        .await
        .unwrap();
    assert_eq!(corrected["sync"], "NULL_SYNC");
    assert_eq!(fs::read(pack.join("Sm/song.sm")).unwrap(), sm_bytes);
    let ssc = fs::read_to_string(ssc_dir.join("song.ssc")).unwrap();
    assert!(ssc.contains("#OFFSET:0.091;"), "{ssc}");
    assert!(ssc.contains("#offset:0.191;"), "{ssc}");
    let ssc_bytes = ssc.into_bytes();
    assert_eq!(
        fs::read(pack.join("._grooverr/Ssc/song.ssc")).unwrap(),
        ssc_before
    );
    let again = server
        .editor()
        .call("CorrectPackSync", json!({"path": pack_path}))
        .await
        .unwrap();
    assert_eq!(again["corrected"], true);
    assert_eq!(fs::read(pack.join("Sm/song.sm")).unwrap(), sm_bytes);
    assert_eq!(fs::read(ssc_dir.join("song.ssc")).unwrap(), ssc_bytes);
    let charts_after = server.list("ListCharts", json!({})).await;
    let charts_after = charts_after
        .iter()
        .map(|chart| chart["path"].as_str().unwrap().to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(charts_after, charts_before);
}

#[tokio::test]
async fn library_ac3_stop_after_each_change() {
    for action in ["update", "correct", "restore"] {
        let reference = setup_for(action).await;
        let expected_tree = run_action(&reference, action).await;
        let expected_state = pack_state(&reference, action).await;
        for changes in 0.. {
            let server = setup_for(action).await;
            if action == "restore" {
                prepare_restore(&server).await;
            }
            server.running.app.files.stop_after(changes);
            let result = call_action(&server, action).await;
            if result.is_ok() {
                assert_eq!(tree(&server.packs()), expected_tree, "{action} {changes}");
                assert_eq!(pack_state(&server, action).await, expected_state);
                assert!(changes > 0, "{action} did not stop anywhere");
                break;
            }
            assert!(!has_half_file(&tree(&server.packs())), "{action} {changes}");
            assert_index_matches_files(&server, action).await;
            let server = server.started_again().await;
            server.refresh().await;
            run_action(&server, action).await;
            assert_eq!(tree(&server.packs()), expected_tree, "{action} {changes}");
            assert_eq!(pack_state(&server, action).await, expected_state);
        }
    }
}

#[tokio::test]
async fn library_ac4_database_deleted_keeps_and_restores() {
    let server = setup_for("correct").await;
    server
        .editor()
        .call(
            "UpdatePack",
            json!({
                "path": pack_path("Pack"),
                "pack": {"display_name": "Renamed", "series_display_name": "Series", "year": 2004},
            }),
        )
        .await
        .unwrap();
    server
        .editor()
        .call("CorrectPackSync", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    let before = pack_state(&server, "correct").await;
    let folder = server.stop().await;
    fs::remove_dir_all(folder.path().join("config")).unwrap();
    let server = TestServer::start_in(folder).await;
    server.refresh().await;
    assert_eq!(pack_state(&server, "correct").await, before);
    server
        .editor()
        .call("RestorePack", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    let pack = server
        .member()
        .call("GetPack", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    assert_eq!(pack["displayName"], "Old");
    assert_eq!(pack["corrected"], false);
    assert_eq!(pack["sync"], "SYNC_UNKNOWN");
    assert!(!server.packs().join("Pack/._grooverr").exists());
}

#[tokio::test]
async fn restore_pack_handles_originals_not_in_the_index() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    for song in ["Kept", "Unindexed", "Gone"] {
        TestSong::new(song).write(&pack);
    }
    server.refresh().await;
    let path = pack_path("Pack");
    server
        .editor()
        .call("CorrectPackSync", json!({"path": path}))
        .await
        .unwrap();
    let original = fs::read(pack.join("._grooverr/Unindexed/song.sm")).unwrap();
    fs::remove_file(pack.join("Unindexed/song.sm")).unwrap();
    fs::remove_dir_all(pack.join("Gone")).unwrap();
    server.refresh().await;
    assert_eq!(
        server
            .list("ListSongs", json!({"parent": path}))
            .await
            .len(),
        1
    );

    server
        .editor()
        .call("RestorePack", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(fs::read(pack.join("Unindexed/song.sm")).unwrap(), original);
    assert!(!pack.join("Gone/song.sm").exists());
    assert!(!pack.join("._grooverr").exists());
}

#[tokio::test]
async fn library_ac7_changed_file_waits_for_force() {
    let server = setup_for("correct").await;
    let original = fs::read(server.packs().join("Pack/Song/song.sm")).unwrap();
    server
        .editor()
        .call(
            "CorrectSongSync",
            json!({"path": song_path("Pack", "Song")}),
        )
        .await
        .unwrap();
    let corrected = fs::read(server.packs().join("Pack/Song/song.sm")).unwrap();
    let file = server.packs().join("Pack/Song/song.sm");
    let text = String::from_utf8(corrected.clone())
        .unwrap()
        .replace("#OFFSET:0.000;", "#OFFSET:0.500;");
    fs::write(&file, text.as_bytes()).unwrap();
    let changed = fs::read(&file).unwrap();

    server
        .editor()
        .call(
            "CorrectSongSync",
            json!({"path": song_path("Pack", "Song")}),
        )
        .await
        .unwrap();
    assert_eq!(fs::read(&file).unwrap(), changed);

    let failure = server
        .editor()
        .call("RestoreSong", json!({"path": song_path("Pack", "Song")}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "FILE_CHANGED", "{failure}");
    let message = failure.json["message"].as_str().unwrap();
    assert!(message.contains(&file.display().to_string()), "{message}");
    assert!(message.contains("force"), "{message}");
    assert_eq!(fs::read(&file).unwrap(), changed);

    server
        .editor()
        .call(
            "RestoreSong",
            json!({"path": song_path("Pack", "Song"), "force": true}),
        )
        .await
        .unwrap();
    assert_eq!(fs::read(&file).unwrap(), original);
}

#[tokio::test]
async fn library_ac8_readonly_folder_changes_nothing() {
    let server = setup_for("correct").await;
    let before = tree(&server.packs());
    let folders = [
        server.packs().join("Pack/Song"),
        server.packs().join("Pack"),
        server.packs(),
    ];
    set_mode(&folders, 0o555);
    server.refresh().await;
    let failure = server
        .editor()
        .call("CorrectPackSync", json!({"path": pack_path("Pack")}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM", "{failure}");
    let problem = &failure.json["details"][1]["debug"];
    assert_eq!(problem["reason"], "STORAGE_FAILED");
    assert_eq!(
        problem["directory"],
        json!(server.packs().to_str().unwrap())
    );
    assert_eq!(tree(&server.packs()), before);
    set_mode(&folders, 0o755);
}

#[tokio::test]
async fn library_ac12_renamed_pack_stays_corrected_and_restores() {
    let server = setup_for("correct").await;
    let original = fs::read(server.packs().join("Pack/Song/song.sm")).unwrap();
    server
        .editor()
        .call("CorrectPackSync", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    fs::rename(server.packs().join("Pack"), server.packs().join("Renamed")).unwrap();
    server.refresh().await;
    let pack = server
        .list("ListPacks", json!({}))
        .await
        .into_iter()
        .find(|pack| pack["folderName"] == "Renamed")
        .unwrap();
    assert_eq!(pack["corrected"], true);
    let path = pack["path"].as_str().unwrap().to_owned();
    let before = tree(&server.packs());
    server
        .editor()
        .call("CorrectPackSync", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(tree(&server.packs()), before);
    server
        .editor()
        .call("RestorePack", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(
        fs::read(server.packs().join("Renamed/Song/song.sm")).unwrap(),
        original
    );
    assert!(!server.packs().join("Renamed/._grooverr").exists());
}

#[tokio::test]
async fn hardlink_and_folder_times_are_kept() {
    let server = setup_for("correct").await;
    let pack = server.packs().join("Pack");
    let song_dir = pack.join("Song");
    let file = song_dir.join("song.sm");
    let old = fs::read(&file).unwrap();
    let link = server.folder().join("outside.sm");
    fs::hard_link(&file, &link).unwrap();
    let pack_time = fs::metadata(&pack).unwrap().modified().unwrap();
    let song_time = fs::metadata(&song_dir).unwrap().modified().unwrap();
    let pack_info = server
        .member()
        .call("GetPack", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    let song_info = server
        .member()
        .call("GetSong", json!({"path": song_path("Pack", "Song")}))
        .await
        .unwrap();

    server
        .editor()
        .call(
            "CorrectSongSync",
            json!({"path": song_path("Pack", "Song")}),
        )
        .await
        .unwrap();
    assert_eq!(fs::read(&link).unwrap(), old);
    assert_ne!(fs::read(&file).unwrap(), old);
    assert_eq!(fs::metadata(&pack).unwrap().modified().unwrap(), pack_time);
    assert_eq!(
        fs::metadata(&song_dir).unwrap().modified().unwrap(),
        song_time
    );
    let pack_after = server
        .member()
        .call("GetPack", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    let song_after = server
        .member()
        .call("GetSong", json!({"path": song_path("Pack", "Song")}))
        .await
        .unwrap();
    assert_eq!(pack_after["createTime"], pack_info["createTime"]);
    assert_eq!(song_after["createTime"], song_info["createTime"]);
}

#[tokio::test]
async fn mixed_pack_changes_only_one_song() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("One").write(&pack);
    TestSong::new("Two").write(&pack);
    server.refresh().await;
    let two_before = fs::read(pack.join("Two/song.sm")).unwrap();
    server
        .editor()
        .call("CorrectSongSync", json!({"path": song_path("Pack", "One")}))
        .await
        .unwrap();
    assert_eq!(fs::read(pack.join("Two/song.sm")).unwrap(), two_before);
    assert!(
        String::from_utf8_lossy(&fs::read(pack.join("One/song.sm")).unwrap())
            .contains("#OFFSET:0.000;")
    );
    let info = server
        .member()
        .call("GetPack", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    assert_eq!(info["corrected"], true);
}

#[tokio::test]
async fn a_pack_in_two_folders_corrects_the_files_it_uses() {
    let server = TestServer::start().await;
    let first = server.packs().join("Pack");
    TestSong::new("One").write(&first);
    write_ini(&first, "Series=First\n");
    let second = server.folder().join("second");
    let other = second.join("Pack");
    TestSong::new("Two").write(&other);
    write_ini(&other, "Series=Second\n");
    server
        .admin()
        .call("CreateFolder", json!({"folder": {"directory": second}}))
        .await
        .unwrap();
    server.refresh().await;
    let pack = pack_path("Pack");
    let first_before = fs::read(first.join("One/song.sm")).unwrap();
    let other_before = fs::read(other.join("Two/song.sm")).unwrap();
    server
        .editor()
        .call("CorrectPackSync", json!({"path": pack}))
        .await
        .unwrap();
    for file in [first.join("One/song.sm"), other.join("Two/song.sm")] {
        let text = fs::read_to_string(&file).unwrap();
        assert!(
            text.contains("#OFFSET:0.000;"),
            "{}: {text}",
            file.display()
        );
        assert!(
            file.parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("._grooverr")
                .is_dir()
        );
    }

    server
        .editor()
        .call("RestorePack", json!({"path": pack}))
        .await
        .unwrap();
    assert_eq!(fs::read(first.join("One/song.sm")).unwrap(), first_before);
    assert_eq!(fs::read(other.join("Two/song.sm")).unwrap(), other_before);
    assert!(!first.join("._grooverr").exists());
    assert!(!other.join("._grooverr").exists());
}

#[tokio::test]
async fn delete_song_removes_originals_in_every_folder() {
    let server = TestServer::start().await;
    let first = server.packs().join("Pack");
    TestSong::new("Song").write(&first);
    server.refresh().await;
    let path = song_path("Pack", "Song");
    server
        .editor()
        .call("CorrectSongSync", json!({"path": path}))
        .await
        .unwrap();
    assert!(first.join("._grooverr/Song/song.sm").is_file());

    let second = server.folder().join("second");
    let other = second.join("Pack");
    TestSong::new("Song").write(&other);
    server
        .admin()
        .call("CreateFolder", json!({"folder": {"directory": second}}))
        .await
        .unwrap();
    server.refresh().await;
    server
        .editor()
        .call("CorrectSongSync", json!({"path": path}))
        .await
        .unwrap();
    assert!(first.join("._grooverr/Song/song.sm").is_file());
    assert!(other.join("._grooverr/Song/song.sm").is_file());

    server
        .admin()
        .call("DeleteSong", json!({"path": path}))
        .await
        .unwrap();
    assert!(!first.join("Song").exists());
    assert!(!other.join("Song").exists());
    assert!(!first.join("._grooverr").exists());
    assert!(!other.join("._grooverr").exists());
}

#[tokio::test]
async fn corrections_delete_song_removes_only_one_copy() {
    let server = TestServer::start().await;
    for pack in ["Pack", "Other"] {
        TestSong::new("Same").write(&server.packs().join(pack));
    }
    server.refresh().await;

    let path = song_path("Pack", "Same");
    server
        .admin()
        .call("DeleteSong", json!({"path": path}))
        .await
        .unwrap();

    assert!(!server.packs().join("Pack/Same").exists());
    assert!(server.packs().join("Other/Same").exists());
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
    let folder = async || server.folders().await.remove(0);
    server
        .until(async || folder().await["songCount"] == 0)
        .await;
    assert_eq!(folder().await["state"], "ACTIVE");
}

#[tokio::test]
async fn corrections_delete_pack_needs_force_and_deletes_children() {
    let server = TestServer::start().await;
    let pack = format!("packs/{}", id::from_name("Pack"));
    for song in ["A", "B"] {
        TestSong::new(song).write(&server.packs().join("Pack"));
    }
    server.refresh().await;

    let failure = server
        .admin()
        .call("DeletePack", json!({"path": pack}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "HAS_CHILDREN");
    assert!(server.packs().join("Pack/A").exists());
    assert!(server.packs().join("Pack/B").exists());

    server
        .admin()
        .call("DeletePack", json!({"path": pack, "force": true}))
        .await
        .unwrap();
    assert!(!server.packs().join("Pack").exists());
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

/// A trigger stops each refresh, so a delete that needs one would fail.
#[tokio::test]
async fn a_delete_does_not_run_a_refresh() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("One"));
    TestSong::new("Song").write(&server.packs().join("Two"));
    server.refresh().await;
    let stop = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute_batch(
            "CREATE TRIGGER stop BEFORE UPDATE ON folder_state BEGIN SELECT RAISE(ABORT, 'a test'); END",
        )?;
        Ok(())
    };
    let db = &server.running.app.db;
    db.write(&Caller::server(), stop).await.unwrap();
    let song = json!({"path": song_path("One", "Song")});
    server.admin().call("DeleteSong", song).await.unwrap();
    let pack = json!({"path": format!("packs/{}", id::from_name("Two")), "force": true});
    server.admin().call("DeletePack", pack).await.unwrap();
    for method in ["ListSongs", "ListPacks", "ListCharts"] {
        let parent = if method == "ListSongs" {
            json!({"parent": "packs/-"})
        } else {
            json!({})
        };
        assert_eq!(
            server.list(method, parent).await,
            Vec::<Json>::new(),
            "{method}"
        );
    }
}

#[tokio::test]
async fn corrections_delete_pack_leaves_a_song_of_another_pack() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Anubis"));
    let second = server.folder().join("second");
    TestSong::new("Anubis").write(&second.join("In The Groove"));
    let folder = json!({"folder": {"directory": second}});
    server.admin().call("CreateFolder", folder).await.unwrap();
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
async fn corrections_delete_refused_readonly_folder() {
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

fn set_mode(folders: &[std::path::PathBuf], mode: u32) {
    for folder in folders {
        fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
    }
}

fn pack_path(name: &str) -> String {
    format!("packs/{}", id::from_name(name))
}

fn song_path_in(pack: &str, song: &str) -> String {
    song_path(pack, song)
}

fn write_ini(pack: &Path, text: &str) {
    fs::create_dir_all(pack).unwrap();
    fs::write(pack.join("Pack.ini"), format!("[Group]\nVersion=1\n{text}")).unwrap();
}

fn has_half_file(tree: &crate::support::files::Tree) -> bool {
    tree.keys()
        .any(|path| path.to_string_lossy().ends_with(".grooverr-part"))
}

async fn setup_for(action: &str) -> TestServer {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    if action == "correct" {
        write_ini(&pack, "DisplayTitle=Old\n");
    } else {
        write_ini(&pack, "DisplayTitle=Old\nSeries=Old Series\nYear=1999\n");
    }
    server.refresh().await;
    server
}

async fn prepare_restore(server: &TestServer) {
    server
        .editor()
        .call(
            "UpdatePack",
            json!({"path": pack_path("Pack"), "pack": {"display_name": "Changed"}}),
        )
        .await
        .unwrap();
    server
        .editor()
        .call("CorrectPackSync", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
}

async fn call_action(server: &TestServer, action: &str) -> Result<Json, crate::support::Failure> {
    match action {
        "update" => {
            server
                .editor()
                .call(
                    "UpdatePack",
                    json!({
                        "path": pack_path("Pack"),
                        "pack": {"display_name": "Changed", "year": 2020},
                    }),
                )
                .await
        }
        "correct" => {
            server
                .editor()
                .call("CorrectPackSync", json!({"path": pack_path("Pack")}))
                .await
        }
        "restore" => {
            server
                .editor()
                .call("RestorePack", json!({"path": pack_path("Pack")}))
                .await
        }
        _ => unreachable!(),
    }
}

async fn run_action(server: &TestServer, action: &str) -> crate::support::files::Tree {
    call_action(server, action).await.unwrap();
    tree(&server.packs())
}

async fn pack_state(server: &TestServer, action: &str) -> Json {
    let pack = server
        .member()
        .call("GetPack", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    let songs = server
        .list("ListSongs", json!({"parent": pack_path("Pack")}))
        .await;
    let song = songs
        .iter()
        .find(|song| song["folderName"] == "Song")
        .unwrap();
    let _ = action;
    json!({
        "displayName": pack["displayName"],
        "seriesDisplayName": pack["seriesDisplayName"],
        "year": pack["year"],
        "sync": pack["sync"],
        "corrected": pack["corrected"],
        "songSync": song["sync"],
        "songCorrected": song["corrected"],
    })
}

async fn assert_index_matches_files(server: &TestServer, _action: &str) {
    let pack_dir = server.packs().join("Pack");
    let pack = server
        .member()
        .call("GetPack", json!({"path": pack_path("Pack")}))
        .await
        .unwrap();
    let song = server
        .member()
        .call("GetSong", json!({"path": song_path("Pack", "Song")}))
        .await
        .unwrap();
    let present = pack_dir.join("Song/song.sm");
    let original = pack_dir.join("._grooverr/Song/song.sm");
    let song_corrected = original.is_file() && fs::read(&present).ok() != fs::read(&original).ok();
    assert_eq!(song["corrected"], song_corrected, "{song}");
    let expected_sync = if song_corrected {
        "NULL_SYNC"
    } else if pack["sync"] != "SYNC_UNKNOWN" {
        pack["sync"].as_str().unwrap()
    } else {
        "SYNC_UNKNOWN"
    };
    assert_eq!(song["sync"], expected_sync, "{song}");
    let present_ini = pack_dir.join("Pack.ini");
    let original_ini = pack_dir.join("._grooverr/Pack.ini");
    let ini_corrected = original_ini.is_file()
        && present_ini.is_file()
        && fs::read(&present_ini).ok() != fs::read(&original_ini).ok();
    assert_eq!(pack["corrected"], ini_corrected || song_corrected, "{pack}");
}
