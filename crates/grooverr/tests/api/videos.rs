//! Videos behind songs: downloads without them, and deleting those that are there (ADR-0056).

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use grooverr::server::files::mount_read_only;
use grooverr_proto::v1::Library;
use serde_json::{Value as Json, json};

use crate::support::{
    Failure, TestServer, assert_fits_rules,
    files::{files_under, upload_good},
    songs::{TestSong, zip_tree},
};

/// Writes a song whose simfile starts with these tags, and its other files. Each has as many bytes as its place in the list, from 1.
fn write(pack: &Path, title: &'static str, tags: &str, files: &[&str]) {
    TestSong::new(title).write(pack);
    let folder = pack.join(title);
    let simfile = folder.join("song.sm");
    let steps = fs::read_to_string(&simfile).unwrap();
    fs::write(simfile, format!("{tags}\n{steps}")).unwrap();
    for (place, file) in files.iter().enumerate() {
        let file = folder.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, vec![b'.'; place + 1]).unwrap();
    }
}

/// A pack with each kind of video. Only `plain.avi`, `unnamed.MP4` and `second.mpg` can go, of 2, 2 and 3 bytes.
fn write_pack(pack: &Path) {
    const PICTURE: &str = "#BACKGROUND:back.png;";
    let named = format!("{PICTURE}\n#BGCHANGES:0.000=plain.avi=1.000=0=0=1;");
    write(pack, "Named", &named, &["back.png", "plain.avi"]);
    let files = ["back.png", "unnamed.MP4", "second.mpg"];
    write(pack, "Unnamed", PICTURE, &files);
    let banner = format!("{PICTURE}\n#BANNER:banner.mp4;");
    write(pack, "Banner", &banner, &["back.png", "banner.mp4"]);
    write(pack, "Only", "#BACKGROUND:only.mp4;", &["only.mp4"]);
    let none = "#BGCHANGES:0.000=alone.avi=1.000=0=0=1;";
    write(pack, "No picture", none, &["alone.avi"]);
    let script = format!("{PICTURE}\n#FGCHANGES:0.000=script=1.000=0=0=1;");
    let files = ["back.png", "needed.mp4", "script/default.lua"];
    write(pack, "Script", &script, &files);
}

const CAN_GO: [&str; 3] = [
    "Named/plain.avi",
    "Unnamed/second.mpg",
    "Unnamed/unnamed.MP4",
];

async fn keep(server: &TestServer, kept: bool) -> Json {
    let new = json!({"path": "library", "library": {"videos_kept": kept}});
    server.admin().call("UpdateLibrary", new).await.unwrap()
}

async fn purge(server: &TestServer) -> Result<Json, Failure> {
    let library = json!({"path": "library"});
    server.admin().call("PurgeLibraryVideos", library).await
}

fn deletable(library: &Json) -> (i64, i64) {
    assert_fits_rules::<Library>(library);
    let bytes = library["deletableVideoBytes"].as_str().unwrap();
    let count = library["deletableVideoCount"].as_i64().unwrap();
    (count, bytes.parse().unwrap())
}

#[tokio::test]
async fn library_ac75_a_download_comes_without_videos_and_changes_no_other_pack() {
    let server = TestServer::start().await;
    write_pack(&server.packs().join("Old"));
    server.refresh().await;
    let old = files_under(&server.packs());
    assert_eq!(server.library().await["videosKept"], true);

    let source = tempfile::tempdir().unwrap();
    write_pack(&source.path().join("Kept"));
    upload_good(&server, "kept.zip", zip_tree(source.path())).await;
    let whole = files_under(&source.path().join("Kept"));
    assert_eq!(files_under(&server.packs().join("Kept")), whole);

    assert_eq!(keep(&server, false).await["videosKept"], false);
    // The other choice stays as it was.
    assert_eq!(server.library().await["syncMeasurementEnabled"], true);
    let server = server.started_again().await;
    let source = tempfile::tempdir().unwrap();
    write_pack(&source.path().join("New"));
    upload_good(&server, "new.zip", zip_tree(source.path())).await;
    let mut expected = files_under(&source.path().join("New"));
    expected.retain(|file, _| !CAN_GO.contains(&file.as_str()));
    assert_eq!(expected.len() + CAN_GO.len(), whole.len());
    assert_eq!(files_under(&server.packs().join("New")), expected);
    let packs = files_under(&server.packs());
    assert!(
        old.iter()
            .all(|(file, content)| packs.get(file) == Some(content))
    );
}

#[tokio::test]
async fn library_ac76_ac77_ac78_only_videos_that_a_song_can_do_without_are_deleted() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    write_pack(&pack);
    server.refresh().await;
    let size = async || {
        let packs = server.list("ListPacks", json!({})).await;
        packs[0]["sizeBytes"]
            .as_str()
            .unwrap()
            .parse::<i64>()
            .unwrap()
    };
    // What DeadSync reads, with the background of each song.
    let songs = async || {
        let all = json!({"parent": "packs/-", "include_copies": true});
        let songs = server.list("ListSongs", all).await;
        let about = |song: &Json| {
            ["path", "charts", "backgroundUrl", "bannerUrl"].map(|field| song[field].clone())
        };
        songs.iter().map(about).collect::<Vec<_>>()
    };
    let (size_before, songs_before) = (size().await, songs().await);
    assert_eq!(songs_before.len(), 6);
    assert_eq!(deletable(&server.library().await), (3, 7));
    let refused = server
        .editor()
        .call("PurgeLibraryVideos", json!({"path": "library"}))
        .await;
    assert_eq!(refused.unwrap_err().reason, "ROLE_TOO_LOW");

    let mut expected = files_under(&server.packs());
    expected.retain(|file, _| !CAN_GO.iter().any(|video| file.ends_with(video)));
    let library = purge(&server).await.unwrap();
    assert_eq!(deletable(&library), (0, 0));
    // It deletes what is there, and the choice for new downloads is another one.
    assert_eq!(library["videosKept"], true);
    assert_eq!(size().await, size_before - 7);
    assert_eq!(files_under(&server.packs()), expected);
    let activities = server
        .admin()
        .call("ListActivities", json!({"view": "FULL"}))
        .await
        .unwrap();
    let change = &activities["results"][0]["changes"][0];
    assert_eq!(
        change["fields"],
        json!(["deletable_video_count", "deletable_video_bytes"])
    );
    // Nothing is left, so nothing happens.
    purge(&server).await.unwrap();
    let after = server
        .admin()
        .call("ListActivities", json!({"view": "FULL"}))
        .await
        .unwrap();
    assert_eq!(after["results"], activities["results"]);

    server.refresh().await;
    assert_eq!(songs().await, songs_before);
    assert_eq!(size().await, size_before - 7);
}

#[tokio::test]
async fn a_video_that_cannot_be_deleted_stays_in_the_count() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    write_pack(&pack);
    server.refresh().await;
    let rights =
        |mode| fs::set_permissions(pack.join("Unnamed"), fs::Permissions::from_mode(mode)).unwrap();
    rights(0o555);
    purge(&server).await.unwrap();
    assert!(!pack.join("Named/plain.avi").exists());
    assert_eq!(deletable(&server.library().await), (2, 5));
    let error = purge(&server).await.unwrap_err();
    assert_eq!(error.reason, "BLOCKED_BY_PROBLEM");
    let why = error.json.to_string();
    assert!(why.contains("Unnamed"), "{why}");
    rights(0o755);
    assert_eq!(deletable(&purge(&server).await.unwrap()), (0, 0));
}

#[tokio::test]
async fn videos_in_a_read_only_song_folder_neither_count_nor_go() {
    let server = TestServer::start().await;
    write_pack(&server.packs().join("Pack"));
    let other = server.folder().join("other");
    write_pack(&other.join("Other"));
    mount_read_only(other.clone());
    let song_folder = json!({"song_folder": {"directory": other}});
    let added = server.admin().call("CreateSongFolder", song_folder).await;
    added.unwrap();
    server.refresh().await;
    assert_eq!(server.library().await["packCount"], 2);
    assert_eq!(deletable(&server.library().await), (3, 7));
    let before = files_under(&other);
    assert_eq!(deletable(&purge(&server).await.unwrap()), (0, 0));
    assert_eq!(files_under(&other), before);
}
