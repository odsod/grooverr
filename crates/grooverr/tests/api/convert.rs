//! Old songs that become playable: an `.sm` of a `.dwi` (ADR-0044).

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use deadsync_judge::NoteType;
use grooverr_core::id;
use grooverr_proto::v1::Song;
use serde_json::{Value as Json, json};

use crate::support::{
    TestServer, assert_fits_rules,
    files::{Tree, files_under, get_download, stopped_link, tree, upload_good, wait_state},
    songs::{TestSong, zip_with},
};

/// A jump, a hold up to a stop, and a faster part.
const DWI: &str = "#TITLE:Old Song;\n#ARTIST:Tester;\n#GAP:500;\n#BPM:120;\n#FREEZE:16=500;\n#CHANGEBPM:32=240;\n\
    #SINGLE:BASIC:3:\n<46>000 8!8000 8 0000000 4 6;\n#SOLO:MANIAC:7:C0D0;\n";
/// Its hold has no end.
const BROKEN: &str = "#TITLE:Broken;\n#BPM:120;\n#SINGLE:BASIC:3:8!8000;\n";

fn write_old(pack: &Path, song: &str, dwi: &str) {
    let folder = pack.join(song);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("Old.dwi"), dwi).unwrap();
    fs::write(folder.join("music.wav"), b"").unwrap();
}

async fn old_pack() -> TestServer {
    let server = TestServer::start().await;
    write_old(&server.packs().join("Pack"), "Song", DWI);
    server.refresh().await;
    server
}

fn pack_path() -> String {
    format!("packs/{}", id::from_name("Pack"))
}

fn song_path(song: &str) -> String {
    format!("{}/songs/{}", pack_path(), id::from_name(song))
}

async fn call(server: &TestServer, method: &str, path: &str) -> Json {
    let answer = server.editor().call(method, json!({"path": path})).await;
    answer.unwrap_or_else(|failure| panic!("{method}: {failure}"))
}

async fn song(server: &TestServer, name: &str) -> Json {
    call(server, "GetSong", &song_path(name)).await
}

fn message(song: &Json) -> &str {
    song["problems"][0]["message"].as_str().unwrap_or_default()
}

/// Empty, because Grooverr made the file.
fn original_of(pack: &Path, song: &str) -> Vec<u8> {
    fs::read(pack.join("._grooverr").join(song).join("Old.sm")).unwrap()
}

fn has_half_file(tree: &Tree) -> bool {
    let mut paths = tree.keys();
    paths.any(|path| path.to_string_lossy().ends_with(".grooverr-part"))
}

#[tokio::test]
async fn library_ac27_a_converted_song_is_played_as_it_was_made() {
    let server = old_pack().await;
    let before = song(&server, "Song").await;
    assert!(message(&before).contains("ConvertSong"), "{before}");

    let after = call(&server, "ConvertSong", &song_path("Song")).await;
    assert_eq!(after.get("problems"), None, "{after}");
    assert_eq!(after["displayName"], "Old Song");
    assert_eq!(after["corrected"], true);
    let activities = server.list("ListActivities", json!({})).await;
    assert_eq!(activities[0]["method"], "ConvertSong", "{}", activities[0]);
    // Grooverr knows the solo chart, and the game leaves it out.
    let charts = server.list("ListCharts", json!({})).await;
    assert_eq!(charts.len(), 2);

    let cache = tempfile::tempdir().unwrap();
    let packs = deadsync_judge::load(&server.packs(), cache.path()).unwrap();
    assert!(packs[0].songs[0].simfile.ends_with("Pack/Song/Old.sm"));
    let charts = deadsync_judge::notes(0, 0).unwrap();
    let [(chart, notes)] = charts.as_slice() else {
        panic!("{charts:?}");
    };
    assert_eq!(
        (
            chart.steps_type.as_str(),
            chart.difficulty.as_str(),
            chart.level
        ),
        ("dance-single", "Easy", 3)
    );
    let milliseconds = |seconds: f64| (seconds * 1000.0).round();
    let notes = notes.iter().map(|note| {
        let end = note.end_seconds.map(milliseconds);
        (
            note.kind,
            note.column,
            milliseconds(note.start_seconds),
            end,
        )
    });
    assert_eq!(
        notes.collect::<Vec<_>>(),
        [
            (NoteType::Tap, 0, 500.0, None),
            (NoteType::Tap, 3, 500.0, None),
            (NoteType::Hold, 2, 1500.0, Some(2500.0)),
            (NoteType::Tap, 0, 5000.0, None),
            (NoteType::Tap, 3, 5125.0, None),
        ]
    );
}

#[tokio::test]
async fn library_ac28_a_restore_leaves_only_what_was_there() {
    let server = old_pack().await;
    let before = tree(&server.packs());
    call(&server, "ConvertPack", &pack_path()).await;
    let converted = tree(&server.packs());
    assert_ne!(converted, before);
    for (method, path) in [
        ("ConvertPack", pack_path()),
        ("ConvertSong", song_path("Song")),
    ] {
        call(&server, method, &path).await;
        assert_eq!(tree(&server.packs()), converted, "{method}");
    }
    for (method, path) in [
        ("RestorePack", pack_path()),
        ("RestoreSong", song_path("Song")),
    ] {
        let restored = call(&server, method, &path).await;
        assert_eq!(restored["corrected"], false, "{method}");
        assert_eq!(tree(&server.packs()), before, "{method}");
        assert!(message(&song(&server, "Song").await).contains("ConvertSong"));
        call(&server, "ConvertPack", &pack_path()).await;
    }

    // Also without the database.
    let folder = server.stop().await;
    fs::remove_dir_all(folder.path().join("config")).unwrap();
    let server = TestServer::start_in(folder).await;
    server.refresh().await;
    let song = song(&server, "Song").await;
    assert_eq!(
        (&song["corrected"], &song["offsetSeconds"]),
        (&json!(true), &json!(-0.5))
    );
    call(&server, "RestorePack", &pack_path()).await;
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn the_sync_of_a_converted_song_can_be_corrected() {
    let server = old_pack().await;
    let before = tree(&server.packs());
    call(&server, "ConvertSong", &song_path("Song")).await;
    let file = server.packs().join("Pack/Song/Old.sm");
    for _ in 0..2 {
        let new = json!({"path": song_path("Song"), "song": {"offset_seconds": -0.509}});
        let song = server.editor().call("UpdateSong", new).await.unwrap();
        assert_eq!(song["offsetSeconds"], -0.509);
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("#OFFSET:-0.509;"), "{text}");
    }
    // It is converted, so nothing takes the correction back.
    let song = call(&server, "ConvertSong", &song_path("Song")).await;
    assert_eq!(song["offsetSeconds"], -0.509);
    call(&server, "RestoreSong", &song_path("Song")).await;
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn a_converted_file_that_a_person_changed_waits_for_force() {
    let server = old_pack().await;
    let before = tree(&server.packs());
    call(&server, "ConvertSong", &song_path("Song")).await;
    let file = server.packs().join("Pack/Song/Old.sm");
    let text = fs::read_to_string(&file).unwrap();
    let changed = text.replace("#OFFSET:-0.500000;", "#OFFSET:-0.450;");
    assert_ne!(changed, text);
    fs::write(&file, &changed).unwrap();
    server.refresh().await;
    assert_eq!(song(&server, "Song").await["offsetSeconds"], -0.45);

    let request = json!({"path": song_path("Song")});
    let failure = server.editor().call("RestoreSong", request).await;
    assert_eq!(failure.unwrap_err().reason, "FILE_CHANGED");
    assert_eq!(fs::read_to_string(&file).unwrap(), changed);
    let request = json!({"path": song_path("Song"), "force": true});
    server.editor().call("RestoreSong", request).await.unwrap();
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn library_ac29_what_cannot_be_converted_says_why() {
    let server = old_pack().await;
    let pack = server.packs().join("Pack");
    write_old(&pack, "Broken", BROKEN);
    TestSong::new("New").write(&pack);
    server.refresh().await;
    let before = files_under(&pack);

    let request = json!({"path": song_path("Broken")});
    let failure = server.editor().call("ConvertSong", request).await;
    let failure = failure.unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM", "{failure}");
    let problem = failure.json["details"][1]["debug"]["message"]
        .as_str()
        .unwrap();
    assert!(problem.contains("a hold without an end"), "{problem}");
    assert_eq!(files_under(&pack), before);

    call(&server, "ConvertPack", &pack_path()).await;
    let after = files_under(&pack);
    let new = after.keys().filter(|file| !before.contains_key(*file));
    assert_eq!(new.collect::<Vec<_>>(), ["Song/Old.sm"]);
    assert_eq!(original_of(&pack, "Song"), b"");
    let broken = song(&server, "Broken").await;
    assert!(
        message(&broken).contains("a hold without an end"),
        "{broken}"
    );
    assert_eq!(song(&server, "New").await["corrected"], false);
}

#[tokio::test]
async fn a_conversion_that_is_stopped_goes_on() {
    for action in ["ConvertPack", "RestorePack"] {
        let prepared = async || {
            let server = old_pack().await;
            if action == "RestorePack" {
                call(&server, "ConvertPack", &pack_path()).await;
            }
            server
        };
        let reference = prepared().await;
        call(&reference, action, &pack_path()).await;
        let expected = tree(&reference.packs());
        for changes in 0.. {
            let server = prepared().await;
            server.running.app.files.stop_after(changes);
            let request = json!({"path": pack_path()});
            if server.editor().call(action, request).await.is_ok() {
                assert_eq!(tree(&server.packs()), expected, "{action} {changes}");
                assert!(changes > 0, "{action} did not stop anywhere");
                break;
            }
            assert!(!has_half_file(&tree(&server.packs())), "{action} {changes}");
            let server = server.started_again().await;
            server.refresh().await;
            call(&server, action, &pack_path()).await;
            assert_eq!(tree(&server.packs()), expected, "{action} {changes}");
        }
    }
}

fn old_archive(songs: &[(&str, &str)]) -> Vec<u8> {
    let files = songs.iter().map(|(file, text)| {
        let name = format!("Pack/{file}");
        (name, text.as_bytes().to_vec())
    });
    zip_with(&files.collect::<Vec<_>>())
}

#[tokio::test]
async fn discovery_ac28_a_download_of_old_songs_can_be_played() {
    let server = TestServer::start().await;
    server.refresh().await;
    let archive = old_archive(&[("Song/Old.dwi", DWI), ("Broken/Old.dwi", BROKEN)]);
    upload_good(&server, "old.zip", archive).await;
    let files = files_under(&server.packs());
    assert_eq!(
        files.keys().collect::<Vec<_>>(),
        [
            "Pack/Broken/Old.dwi",
            "Pack/Song/Old.dwi",
            "Pack/Song/Old.sm"
        ]
    );
    assert_eq!(song(&server, "Song").await.get("problems"), None);

    // More songs of it come later, each with its original.
    let archive = old_archive(&[("Song/Old.dwi", "not used"), ("Second/Old.dwi", DWI)]);
    upload_good(&server, "more.zip", archive).await;
    let mut files = files;
    let more = files_under(&server.packs());
    files.insert("Pack/Second/Old.dwi".to_owned(), DWI.into());
    let same = files["Pack/Song/Old.sm"].clone();
    files.insert("Pack/Second/Old.sm".to_owned(), same);
    assert_eq!(more, files);
    let pack = server.packs().join("Pack");
    for song in ["Song", "Second"] {
        assert_eq!(original_of(&pack, song), b"", "{song}");
    }
    call(&server, "RestorePack", &pack_path()).await;
    let left = files_under(&server.packs());
    assert!(
        left.keys().all(|file| !file.ends_with("Old.sm")),
        "{:?}",
        left.keys()
    );
}

#[tokio::test]
async fn a_download_that_cannot_be_converted_fails_and_leaves_nothing() {
    let server = TestServer::start().await;
    server.refresh().await;
    let archive = old_archive(&[("Broken/Old.dwi", BROKEN)]);
    let made = server
        .editor()
        .upload("old.zip", archive, None)
        .await
        .unwrap();
    let failed = wait_state(&server, made["path"].as_str().unwrap(), "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "ARCHIVE_REFUSED",
        "{failed}"
    );
    assert!(
        message(&failed).contains("a hold without an end"),
        "{failed}"
    );
    assert!(!server.packs().join("Pack").exists());
}

#[tokio::test]
async fn a_folder_that_cannot_be_written_stays_as_it_is() {
    let server = old_pack().await;
    let before = tree(&server.packs());
    let folders = [
        server.packs().join("Pack/Song"),
        server.packs().join("Pack"),
        server.packs(),
    ];
    let set_mode = |mode| {
        for folder in &folders {
            fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    set_mode(0o555);
    let request = json!({"path": pack_path()});
    let failure = server.editor().call("ConvertPack", request).await;
    set_mode(0o755);
    let failure = failure.unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM", "{failure}");
    let problem = &failure.json["details"][1]["debug"];
    assert_eq!(problem["reason"], "STORAGE_FAILED", "{failure}");
    assert_eq!(tree(&server.packs()), before);
}

/// `ITGmania` plays it. For DeadSync, it is like any other `.sm` with only solo.
#[tokio::test]
async fn a_song_with_only_solo_is_converted_and_says_that_deadsync_has_no_steps() {
    let server = TestServer::start().await;
    let solo = "#TITLE:Solo;#BPM:120;#SOLO:BASIC:3:C0D0;";
    write_old(&server.packs().join("Pack"), "Song", solo);
    server.refresh().await;
    let song = call(&server, "ConvertSong", &song_path("Song")).await;
    assert_eq!(song["corrected"], true);
    assert!(message(&song).contains("No matching steps"), "{song}");
    let text = fs::read_to_string(server.packs().join("Pack/Song/Old.sm")).unwrap();
    assert!(text.contains("dance-solo:"), "{text}");
}

/// Each song that came in has its original, also if the server stopped between the two.
#[tokio::test]
async fn a_download_into_a_pack_that_is_stopped_goes_on() {
    let second = || old_archive(&[("Second/Old.dwi", DWI), ("Third/Old.dwi", DWI)]);
    for changes in 0.. {
        let server = old_pack().await;
        let path = stopped_link(&server, second(), changes).await;
        let ended = async || {
            let download = get_download(&server, &path).await;
            ["SUCCEEDED", "FAILED"].contains(&download["state"].as_str().unwrap())
        };
        server.until(ended).await;
        let is_complete = get_download(&server, &path).await["state"] == "SUCCEEDED";
        let server = if is_complete {
            server
        } else {
            let server = server.started_again().await;
            let request = json!({"path": path});
            server
                .editor()
                .call("RetryDownload", request)
                .await
                .unwrap();
            wait_state(&server, &path, "SUCCEEDED").await;
            server
        };
        let pack = server.packs().join("Pack");
        for song in ["Second", "Third"] {
            assert!(pack.join(song).join("Old.sm").is_file(), "{song} {changes}");
            assert_eq!(original_of(&pack, song), b"", "{song} {changes}");
        }
        if is_complete {
            assert!(changes > 0, "it did not stop anywhere");
            break;
        }
    }
}

#[tokio::test]
async fn library_ac61_a_song_says_the_format_of_its_simfile() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    for (song, files) in [
        ("Both", &["song.sm", "Song.SSC"][..]),
        ("Broken", &["song.sm"]),
        ("Sma", &["song.sma"]),
    ] {
        fs::create_dir_all(pack.join(song)).unwrap();
        for file in files {
            fs::write(pack.join(song).join(file), "not a simfile").unwrap();
        }
    }
    write_old(&pack, "Old", DWI);
    server.refresh().await;
    let list = async |filter: &str| {
        let request = json!({"parent": "packs/-", "filter": filter});
        let songs = server.list("ListSongs", request).await;
        let songs = songs.iter().inspect(|song| assert_fits_rules::<Song>(song));
        let songs = songs.map(|song| json!([song["folderName"], song["simfileFormat"]]));
        let mut songs = songs.collect::<Vec<_>>();
        songs.sort_by_key(ToString::to_string);
        songs
    };
    let all = [
        json!(["Both", "SSC"]),
        json!(["Broken", "SM"]),
        json!(["Old", "DWI"]),
        json!(["Sma", "SMA"]),
    ];
    assert_eq!(list("").await, all);
    assert_eq!(list(r#"simfile_format == "DWI""#).await, all[2..3]);

    call(&server, "ConvertSong", &song_path("Old")).await;
    assert_eq!(
        list(r#"simfile_format == "SM""#).await,
        [json!(["Broken", "SM"]), json!(["Old", "SM"])]
    );
}
