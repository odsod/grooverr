//! Downloads from links and uploads, through the API.

use std::{
    fs,
    io::{Cursor, Write},
    os::unix::fs::PermissionsExt,
    pin::pin,
    time::Duration,
};

use grooverr_proto::v1::Download;
use reqwest::header::ORIGIN;
use serde_json::{Value as Json, json};
use tokio::{io::AsyncWriteExt, net::TcpStream};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::support::{
    self, Client, Failure, PASSWORD, TestServer, assert_fits_rules,
    files::{
        create_link, files_under, get_download, judged_packs as judge, stopped_link, upload_good,
        upload_sources, visible_in_folder, wait_state,
    },
    site::{FakeSite, Gate, Reply, serve, serve_behind},
    smo::smo_alpha_site_with,
    songs::{TestSong, bare_zip, song_zip, zip_tree, zip_with},
};

async fn upload(client: &Client, name: &str, body: Vec<u8>) -> Result<Json, Failure> {
    client.upload(name, body, None).await
}

#[tokio::test]
async fn discovery_ac2_only_request_makes_download() {
    let server = TestServer::start().await;
    server.refresh().await;
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 0);
    assert_eq!(visible_in_folder(&server), 0);

    let url = serve(song_zip("Pack", &["Song"])).await;
    let made = create_link(&server, &url).await;
    assert_eq!(made["state"], "PENDING");
    let path = made["path"].as_str().unwrap().to_owned();
    let done = wait_state(&server, &path, "SUCCEEDED").await;
    assert_eq!(done["packs"].as_array().unwrap().len(), 1);
    assert!(server.packs().join("Pack/Song/song.sm").is_file());

    let uploaded = upload(server.editor(), "other.zip", song_zip("Other", &["Song"]))
        .await
        .unwrap();
    assert_eq!(uploaded["type"], "UPLOAD");
    assert_eq!(uploaded["fileName"], "other.zip");
    let path = uploaded["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    assert!(server.packs().join("Other/Song/song.sm").is_file());

    let bare = upload_good(&server, "bare.zip", bare_zip("Solo")).await;
    assert!(bare["song"].is_string());
    assert!(server.packs().join("Singles/Solo/song.sm").is_file());
    assert!(!server.packs().join("Singles/Pack.ini").exists());
}

#[tokio::test]
async fn a_hidden_folder_in_an_archive_is_not_unpacked() {
    let source = tempfile::tempdir().unwrap();
    TestSong::new("Song").write(&source.path().join("Pack"));
    let hidden = source.path().join("Pack/._grooverr");
    fs::create_dir_all(hidden.join("Song")).unwrap();
    fs::write(hidden.join("Pack.ini"), "[Group]\nVersion=1\n").unwrap();
    fs::write(hidden.join("Song/song.sm"), "#TITLE:Old;\n").unwrap();
    fs::write(source.path().join("Pack/._hidden.txt"), "hidden").unwrap();

    let server = TestServer::start().await;
    server.refresh().await;
    upload_good(&server, "hidden.zip", zip_tree(source.path())).await;
    assert!(server.packs().join("Pack/Song/song.sm").is_file());
    assert!(!server.packs().join("Pack/._grooverr").exists());
    assert!(!server.packs().join("Pack/._hidden.txt").exists());
}

fn archive_of(names: &[&str]) -> Vec<u8> {
    let files = names
        .iter()
        .map(|name| ((*name).to_owned(), b"#TITLE:Song;\n".to_vec()))
        .collect::<Vec<_>>();
    zip_with(&files)
}

#[tokio::test]
async fn loose_files_beside_the_pack_folder_are_left_out() {
    let server = TestServer::start().await;
    server.refresh().await;
    let archive = archive_of(&["README.md", "Pack/One/song.sm", "Pack/banner.png"]);
    let done = upload_good(&server, "loose.zip", archive).await;
    assert_eq!(done["packs"].as_array().unwrap().len(), 1, "{done}");
    assert_eq!(
        files_under(&server.packs()).keys().collect::<Vec<_>>(),
        ["Pack/One/song.sm", "Pack/banner.png"]
    );
}

#[tokio::test]
async fn a_folder_that_the_game_cannot_use_is_no_success() {
    let server = TestServer::start().await;
    let song = server.packs().join("Pack/One");
    std::fs::create_dir_all(&song).unwrap();
    std::fs::write(song.join("song.dwi"), "#TITLE:One;").unwrap();
    server.refresh().await;
    let made = upload(
        server.editor(),
        "new.zip",
        archive_of(&["Pack/One/song.sm"]),
    )
    .await
    .unwrap();
    let failed = wait_state(&server, made["path"].as_str().unwrap(), "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "STORAGE_FAILED",
        "{failed}"
    );
    assert!(!song.join("song.sm").exists());
}

#[tokio::test]
async fn an_outer_songs_folder_is_taken_off() {
    let server = TestServer::start().await;
    server.refresh().await;
    let pack = archive_of(&[
        "smzip.ctl",
        "Songs/readme.txt",
        "Songs/Pack/One/song.sm",
        "Songs/Pack/Two/song.sm",
    ]);
    upload_good(&server, "pack.smzip", pack).await;
    let song = archive_of(&["Songs/Solo/song.sm"]);
    upload_good(&server, "song.zip", song).await;
    assert_eq!(
        files_under(&server.packs()).keys().collect::<Vec<_>>(),
        [
            "Pack/One/song.sm",
            "Pack/Two/song.sm",
            "Singles/Solo/song.sm",
        ]
    );
}

/// The files of the library after an upload of an archive with these, or the message of its problem.
async fn files_after(names: &[&str]) -> Result<Vec<String>, String> {
    let server = TestServer::start().await;
    server.refresh().await;
    let made = upload(server.editor(), "deep.zip", archive_of(names)).await;
    let path = made.unwrap()["path"].as_str().unwrap().to_owned();
    let done = async || get_download(&server, &path).await;
    let is_done =
        async || ["SUCCEEDED", "FAILED"].contains(&done().await["state"].as_str().unwrap());
    server.until(is_done).await;
    let done = done().await;
    let files = files_under(&server.packs()).into_keys().collect::<Vec<_>>();
    if done["state"] == "SUCCEEDED" {
        return Ok(files);
    }
    assert_eq!(files, Vec::<String>::new());
    assert_eq!(done["problems"][0]["reason"], "ARCHIVE_REFUSED", "{done}");
    Err(done["problems"][0]["message"].as_str().unwrap().to_owned())
}

#[tokio::test]
async fn simfiles_deeper_than_the_songs_are_files_of_the_pack() {
    let all = [
        "Pack/Extras/Three/song.sm",
        "Pack/One/FileBackup/old.sm",
        "Pack/One/song.sm",
        "Pack/Two/song.sm",
    ];
    assert_eq!(files_after(&all).await.unwrap(), all);
    // The order in the archive says nothing.
    let single = ["Solo/Old/Older/old.sm", "Solo/song.sm"];
    let files = ["Singles/Solo/Old/Older/old.sm", "Singles/Solo/song.sm"];
    assert_eq!(files_after(&single).await.unwrap(), files);
}

#[tokio::test]
async fn what_is_beside_the_songs_is_left_out() {
    for song in ["Pack/One/song.sm", "Songs/Pack/One/song.sm"] {
        let names = [song, "Themes/Blue/theme.ini", "smzip.ctl"];
        assert_eq!(files_after(&names).await.unwrap(), ["Pack/One/song.sm"]);
    }
    let single = ["Solo/song.sm", "Pictures/me.png", "readme.txt"];
    assert_eq!(
        files_after(&single).await.unwrap(),
        ["Singles/Solo/song.sm"]
    );
}

#[tokio::test]
async fn an_archive_that_is_not_clear_adds_nothing() {
    for (names, why) in [
        (
            &["A/One/song.sm", "B/Two/song.sm"][..],
            "more than one pack",
        ),
        (
            &["A/One/song.sm", "B/More/Two/song.sm"],
            "more than one pack",
        ),
        (&["Solo/song.sm", "B/Two/song.sm"], "more than one pack"),
        (&["One/song.sm", "Two/song.sm"], "no folder of a pack"),
        (&["Site/Year/Pack/One/song.sm"], "too deep"),
        (&["song.sm", "song.ogg"], "in no folder"),
    ] {
        let message = files_after(names).await.expect_err("it is not clear");
        assert!(message.contains(why), "{names:?}: {message}");
    }
}

#[tokio::test]
async fn discovery_ac3_stop_leaves_no_partial_song() {
    let server = TestServer::start().await;
    server.refresh().await;
    let bad = upload(
        server.editor(),
        "bad.zip",
        zip_with(&[("Pack/readme.txt".to_owned(), b"no songs".to_vec())]),
    )
    .await
    .unwrap();
    let bad_path = bad["path"].as_str().unwrap().to_owned();
    wait_state(&server, &bad_path, "FAILED").await;
    assert_eq!(upload_sources(&server).len(), 1);

    let path = stopped_link(
        &server,
        song_zip("Pack", &["One", "Two", "Three", "Four"]),
        10,
    )
    .await;
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(failed["problems"][0]["reason"], "STORAGE_FAILED");
    let packs = server.packs();
    assert_eq!(judge(&packs), Vec::<usize>::new());
    let before = packs.clone();
    let server = server
        .started_again_after(move || {
            assert!(!before.join("Pack").exists());
        })
        .await;
    assert_eq!(upload_sources(&server).len(), 1);
    server
        .editor()
        .call("RetryDownload", json!({"path": path}))
        .await
        .unwrap();
    wait_state(&server, &path, "SUCCEEDED").await;
    assert!(server.packs().join("Pack/Four/song.wav").is_file());

    let gate = Gate::closed();
    let url = serve_behind(song_zip("Pack", &["Five"]), &gate).await;
    let made = create_link(&server, &url).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "DOWNLOADING").await;
    let server = server.started_again().await;
    gate.open();
    wait_state(&server, &path, "SUCCEEDED").await;
    assert!(server.packs().join("Pack/Five/song.sm").is_file());
    let _ = server.stop().await;
}

#[tokio::test]
async fn discovery_ac3_stop_in_commit_leaves_no_partial_song() {
    let server = TestServer::start().await;
    server.refresh().await;
    let first = stopped_link(
        &server,
        song_zip("Pack", &["One", "Two", "Three", "Four"]),
        10,
    )
    .await;
    let failed = wait_state(&server, &first, "FAILED").await;
    assert_eq!(failed["problems"][0]["reason"], "STORAGE_FAILED");
    let server = server.started_again().await;
    server
        .editor()
        .call("RetryDownload", json!({"path": first}))
        .await
        .unwrap();
    wait_state(&server, &first, "SUCCEEDED").await;

    let path = stopped_link(
        &server,
        song_zip(
            "Pack",
            &[
                "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve",
            ],
        ),
        38,
    )
    .await;
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(failed["problems"][0]["reason"], "STORAGE_FAILED");
    let packs = server.packs();
    let counts = judge(&packs);
    assert_eq!(counts.len(), 1);
    assert!(counts[0] > 4 && counts[0] < 12, "{counts:?}");
    let before = packs.clone();
    let server = server
        .started_again_after(move || {
            let songs = fs::read_dir(before.join("Pack")).unwrap().count();
            assert!(songs > 4 && songs < 12, "{songs}");
        })
        .await;
    server
        .editor()
        .call("RetryDownload", json!({"path": path}))
        .await
        .unwrap();
    wait_state(&server, &path, "SUCCEEDED").await;
    assert!(server.packs().join("Pack/Twelve/song.sm").is_file());
    let folders = fs::read_dir(server.packs().join("Pack")).unwrap().count();
    assert_eq!(folders, 12);
    let _ = server.stop().await;
}

fn refused_archives() -> Vec<(String, Vec<u8>)> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut cases = vec![
        (
            "traversal".to_owned(),
            zip_with(&[("Pack/../evil.sm".to_owned(), b"x".to_vec())]),
        ),
        (
            "absolute".to_owned(),
            zip_with(&[("/Pack/evil.sm".to_owned(), b"x".to_vec())]),
        ),
    ];
    let mut two_roots = Vec::new();
    let tmp = tempfile::tempdir().unwrap();
    TestSong::new("One").write(&tmp.path().join("Pack"));
    TestSong::new("Two").write(&tmp.path().join("Other"));
    two_roots.push(zip_tree(tmp.path()));
    cases.push(("second root".to_owned(), two_roots.remove(0)));
    cases.extend(
        [
            (
                "second root in Songs",
                ["Songs/Pack/One/a.sm", "Songs/Other/Two/a.sm"],
            ),
            ("two depths", ["Pack/One/a.sm", "Two/a.sm"]),
            ("too deep", ["Pack/One/a.sm", "Series/Pack/One/a.sm"]),
            (
                "traversal beside the pack",
                ["Pack/One/a.sm", "../evil.txt"],
            ),
        ]
        .map(|(name, files)| (name.to_owned(), archive_of(&files))),
    );
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("Pack/Song/song.sm", options).unwrap();
    zip.write_all(b"x").unwrap();
    zip.add_symlink("Pack/Song/link.sm", "../../outside", options)
        .unwrap();
    cases.push(("symlink".to_owned(), zip.finish().unwrap().into_inner()));
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let special = options.external_attributes(0o010_644 << 16);
    zip.start_file("Pack/Song/song.sm", options).unwrap();
    zip.write_all(b"x").unwrap();
    zip.start_file("Pack/Song/pipe", special).unwrap();
    cases.push((
        "special file".to_owned(),
        zip.finish().unwrap().into_inner(),
    ));
    cases.push((
        "duplicate case".to_owned(),
        zip_with(&[
            ("Pack/Song/song.sm".to_owned(), b"one".to_vec()),
            ("Pack/Song/SONG.SM".to_owned(), b"two".to_vec()),
        ]),
    ));
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..200_001 {
        zip.start_file(format!("Pack/many/{index}"), options)
            .unwrap();
    }
    cases.push((
        "too many entries".to_owned(),
        zip.finish().unwrap().into_inner(),
    ));
    let mut bytes = song_zip("Pack", &["Song"]);
    let central = bytes
        .windows(4)
        .position(|window| window == b"PK\x01\x02")
        .unwrap();
    bytes[central + 24..central + 28].copy_from_slice(&(300_u32 * 1024 * 1024).to_le_bytes());
    cases.push(("too large".to_owned(), bytes));
    cases.push((
        "no simfile".to_owned(),
        zip_with(&[("Pack/readme.txt".to_owned(), b"nothing".to_vec())]),
    ));
    cases
}

#[tokio::test]
async fn discovery_ac4_unsafe_archive_refused() {
    let server = TestServer::start().await;
    server.refresh().await;
    for (index, (name, archive)) in refused_archives().into_iter().enumerate() {
        let made = upload(server.editor(), &format!("bad-{index}.zip"), archive)
            .await
            .unwrap_or_else(|failure| panic!("{name}: {failure}"));
        let path = made["path"].as_str().unwrap().to_owned();
        let failed = wait_state(&server, &path, "FAILED").await;
        assert_eq!(
            failed["problems"][0]["reason"], "ARCHIVE_REFUSED",
            "{name}: {failed}"
        );
    }
    assert_eq!(visible_in_folder(&server), 0);
    assert_eq!(server.list("ListPacks", json!({})).await.len(), 0);
    assert_eq!(
        server
            .list("ListSongs", json!({"parent": "packs/-"}))
            .await
            .len(),
        0
    );
}

#[tokio::test]
async fn discovery_ac5_single_then_pack_same_files() {
    let pack = song_zip("Pack", &["One", "Two"]);
    let single = song_zip("Pack", &["One"]);

    let server = TestServer::start().await;
    server.refresh().await;
    let done = upload_good(&server, "single.zip", single.clone()).await;
    assert!(done["song"].is_string());
    assert_eq!(done["packs"].as_array().unwrap().len(), 1);
    let after_single_pack = upload_good(&server, "pack.zip", pack.clone()).await;
    assert!(after_single_pack.get("song").is_none());
    let one_then_pack = files_under(&server.packs());
    let _ = server.stop().await;

    let server = TestServer::start().await;
    server.refresh().await;
    upload_good(&server, "pack.zip", pack.clone()).await;
    let pack_at_once = files_under(&server.packs());
    let _ = server.stop().await;

    let server = TestServer::start().await;
    server.refresh().await;
    upload_good(&server, "pack.zip", pack).await;
    upload_good(&server, "single.zip", single).await;
    let pack_then_single = files_under(&server.packs());
    let _ = server.stop().await;

    assert_eq!(one_then_pack, pack_at_once);
    assert_eq!(pack_then_single, pack_at_once);
}

/// The cleanup deletes the folder of the uploads while it is empty, and has the lock. So an upload must wait for the lock before
/// it makes the folder, and have it until its file is there.
#[tokio::test]
async fn an_upload_waits_until_others_are_cleaned() {
    let server = TestServer::start().await;
    let hidden = server.packs().join("._grooverr");
    let cleaning = server.running.app.files.lock().await;
    let mut made = pin!(upload(
        server.editor(),
        "pack.zip",
        song_zip("Pack", &["Song"])
    ));
    let early = tokio::time::timeout(Duration::from_millis(300), &mut made).await;
    assert!(early.is_err(), "{early:?}");
    assert!(!hidden.exists(), "the upload did not wait");
    drop(cleaning);

    let made = made.await.unwrap();
    wait_state(&server, made["path"].as_str().unwrap(), "SUCCEEDED").await;
    server.until(async || !hidden.exists()).await;
}

/// An upload that stops leaves no folder, also if no download comes after it.
#[tokio::test]
async fn an_upload_that_stops_leaves_nothing() {
    let server = TestServer::start().await;
    let hidden = server.packs().join("._grooverr");
    let headers = server.editor().headers.iter();
    let headers = headers.map(|(name, value)| format!("{name}: {}\r\n", value.to_str().unwrap()));
    let request = format!(
        "POST /uploads/pack.zip?song_folder={} HTTP/1.1\r\nhost: localhost\r\ncontent-length: 1000\r\n{}\r\nonly a part",
        support::song_folder(),
        headers.collect::<String>()
    );
    let mut browser = TcpStream::connect(server.running.address).await.unwrap();
    browser.write_all(request.as_bytes()).await.unwrap();
    server.until(async || hidden.exists()).await;
    drop(browser);
    server.until(async || !hidden.exists()).await;
}

#[tokio::test]
async fn uploads_need_editor_and_origin() {
    let server = TestServer::start().await;
    server.refresh().await;
    let zip = || song_zip("Pack", &["Song"]);

    let low = upload(server.member(), "pack.zip", zip())
        .await
        .unwrap_err();
    assert_eq!(low.reason, "ROLE_TOO_LOW", "{low}");

    let browser = server.nobody().log_in("users/admin", PASSWORD).await;
    let other = browser.with(ORIGIN, "http://127.0.0.1:1");
    let wrong = upload(&other, "pack.zip", zip()).await.unwrap_err();
    assert_eq!(wrong.reason, "NOT_SIGNED_IN", "{wrong}");

    let made = upload(server.editor(), "pack.zip", zip()).await.unwrap();
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let activities = server
        .admin()
        .call(
            "ListActivities",
            json!({"filter": "method == \"CreateDownload\"", "view": "FULL"}),
        )
        .await
        .unwrap();
    let activities = activities["results"].as_array().unwrap();
    assert_eq!(activities.len(), 1, "{activities:?}");
    assert_eq!(activities[0]["changes"][0]["type"], "CREATE");
    assert_eq!(activities[0]["changes"][0]["resource"], path);
}

#[tokio::test]
async fn upload_cap_and_bad_name() {
    let server = TestServer::start().await;
    server.refresh().await;
    let bad = upload(server.editor(), "bad%5Cname.zip", b"x".to_vec())
        .await
        .unwrap_err();
    assert_eq!(bad.reason, "INVALID_FIELD", "{bad}");
    let big = server
        .editor()
        .upload("big.zip", Vec::new(), Some(64_u64 * 1024 * 1024 * 1024 + 1))
        .await
        .unwrap_err();
    assert_eq!(big.reason, "INVALID_FIELD", "{big}");
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 0);
    assert_eq!(visible_in_folder(&server), 0);

    fs::set_permissions(server.packs(), fs::Permissions::from_mode(0o555)).unwrap();
    let blocked = upload(server.editor(), "pack.zip", song_zip("Pack", &["Song"]))
        .await
        .unwrap_err();
    fs::set_permissions(server.packs(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(blocked.reason, "BLOCKED_BY_PROBLEM", "{blocked}");
    assert_eq!(
        blocked.json["details"][1]["debug"]["reason"], "NOT_WRITABLE",
        "{blocked}"
    );
}

#[tokio::test]
async fn create_same_link_returns_existing() {
    let server = TestServer::start().await;
    server.refresh().await;
    let gate = Gate::closed();
    let url = serve_behind(song_zip("Pack", &["Song"]), &gate).await;
    let first = create_link(&server, &url).await;
    let again = create_link(&server, &url).await;
    assert_eq!(first["path"], again["path"]);
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 1);
    gate.open();
    let path = first["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let later = create_link(&server, &url).await;
    assert_ne!(later["path"], first["path"]);
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 2);
    let later = later["path"].as_str().unwrap().to_owned();
    wait_state(&server, &later, "SUCCEEDED").await;

    let down = create_link(&server, "http://127.0.0.1:1/archive.zip").await;
    let path = down["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(failed["problems"][0]["reason"], "SITE_DOWN");
}

#[tokio::test]
async fn a_pasted_pack_page_gets_the_pack_from_stepmaniaonline() {
    let archive = song_zip("Alpha", &["First Song"]);
    let site = FakeSite::start(smo_alpha_site_with(Some(archive))).await;
    let server = TestServer::start().await;
    let server = server
        .started_again_with(|config| {
            config
                .site_urls
                .insert("stepmania-online", site.url.clone());
        })
        .await;
    let made = create_link(&server, "https://www.stepmaniaonline.net/pack/1").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let done = wait_state(&server, &path, "SUCCEEDED").await;
    assert_eq!(done["state"], "SUCCEEDED", "{done}");
    assert!(server.packs().join("Alpha/First Song/song.sm").is_file());
    assert!(
        site.paths().iter().any(|path| path == "/download/pack/1/"),
        "{:?}",
        site.paths()
    );
}

#[tokio::test]
async fn a_link_to_mega_is_not_supported() {
    let server = TestServer::start().await;
    let made = create_link(&server, "https://mega.nz/file/abc#key").await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "LINK_UNSUPPORTED",
        "{failed}"
    );
    let message = failed["problems"][0]["message"].as_str().unwrap();
    assert!(message.contains("mega.nz"), "{message}");
    assert!(message.contains("upload"), "{message}");
    assert_fits_rules::<Download>(&failed);
}

#[tokio::test]
async fn a_link_that_sends_a_web_page_is_not_supported() {
    let site = FakeSite::start(|_| {
        Reply::ok("<html><body>Sign in</body></html>")
            .header("Content-Type", "text/html; charset=utf-8")
    })
    .await;
    let server = TestServer::start().await;
    let url = format!("{}/file.zip", site.url);
    let made = create_link(&server, &url).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let failed = wait_state(&server, &path, "FAILED").await;
    assert_eq!(
        failed["problems"][0]["reason"], "LINK_UNSUPPORTED",
        "{failed}"
    );
    let message = failed["problems"][0]["message"].as_str().unwrap();
    assert!(message.contains("web page"), "{message}");
    assert!(message.contains("upload"), "{message}");
}

#[tokio::test]
async fn retry_only_failed() {
    let server = TestServer::start().await;
    server.refresh().await;
    let bad = upload(
        server.editor(),
        "bad.zip",
        zip_with(&[("Pack/readme.txt".to_owned(), b"no songs".to_vec())]),
    )
    .await
    .unwrap();
    let bad_path = bad["path"].as_str().unwrap().to_owned();
    wait_state(&server, &bad_path, "FAILED").await;
    assert_eq!(upload_sources(&server).len(), 1);
    let retried = server
        .editor()
        .call("RetryDownload", json!({"path": bad_path}))
        .await
        .unwrap();
    assert_eq!(retried["state"], "PENDING");
    wait_state(&server, &bad_path, "FAILED").await;
    assert_eq!(upload_sources(&server).len(), 1);

    let url = serve(song_zip("Pack", &["Song"])).await;
    let made = create_link(&server, &url).await;
    let good_path = made["path"].as_str().unwrap().to_owned();
    let done = wait_state(&server, &good_path, "SUCCEEDED").await;
    let update_time = done["updateTime"].clone();
    let same = server
        .editor()
        .call("RetryDownload", json!({"path": good_path}))
        .await
        .unwrap();
    assert_eq!(same["state"], "SUCCEEDED");
    assert_eq!(same["updateTime"], update_time);
}

#[tokio::test]
async fn delete_stops_worker_and_keeps_songs() {
    let server = TestServer::start().await;
    server.refresh().await;
    upload_good(&server, "keep.zip", song_zip("Keep", &["Song"])).await;
    let url = serve_behind(song_zip("Slow", &["Song"]), &Gate::closed()).await;
    let made = create_link(&server, &url).await;
    let path = made["path"].as_str().unwrap().to_owned();
    let id = path.rsplit('/').next().unwrap().to_owned();
    wait_state(&server, &path, "DOWNLOADING").await;
    server
        .editor()
        .call("DeleteDownload", json!({"path": path}))
        .await
        .unwrap();
    let gone = server
        .admin()
        .call("GetDownload", json!({"path": path}))
        .await
        .unwrap_err();
    assert_eq!(gone.reason, "NOT_FOUND");
    let temp = server.packs().join("._grooverr").join(&id);
    server.until(async || !temp.exists()).await;
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0]["packDisplayName"], "Keep");
    assert!(!server.packs().join("Slow").exists());
}

#[tokio::test]
async fn list_downloads_filters_match_library() {
    let server = TestServer::start().await;
    TestSong::new("Keep").write(&server.packs().join("KeepPack"));
    server.refresh().await;
    let done = upload_good(&server, "one.zip", song_zip("Pack", &["Song"])).await;
    let path = done["path"].as_str().unwrap().to_owned();
    let pack = done["packs"][0].as_str().unwrap().to_owned();
    let song = done["song"].as_str().unwrap().to_owned();

    let filter = |filter: String| json!({"filter": filter});
    for (condition, expected) in [
        (format!("\"{pack}\" in packs"), 1),
        ("packs.size() == 1".to_owned(), 1),
        (format!("song == \"{song}\""), 1),
    ] {
        assert_eq!(
            server.list("ListDownloads", filter(condition)).await.len(),
            expected
        );
    }

    fs::remove_dir_all(server.packs().join("Pack")).unwrap();
    server.refresh().await;
    let after = get_download(&server, &path).await;
    assert!(after.get("packs").is_none(), "{after}");
    assert!(after.get("song").is_none(), "{after}");
    assert_eq!(
        server
            .list("ListDownloads", filter("packs.size() == 0".to_owned()))
            .await
            .len(),
        1
    );
    assert_eq!(
        server
            .list("ListDownloads", filter(format!("\"{pack}\" in packs")))
            .await
            .len(),
        0
    );

    server
        .admin()
        .call("DeleteUser", json!({"path": "users/editor", "force": true}))
        .await
        .unwrap();
    let after = get_download(&server, &path).await;
    assert!(after.get("user").is_none(), "{after}");
}
