//! Downloads from links and uploads, through the API.

use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Write},
    os::unix::fs::PermissionsExt,
    path::Path,
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, HeaderValue},
    routing::get as get_route,
};
use grooverr::server::start::Running;
use reqwest::header::{CONTENT_LENGTH, CONTENT_TYPE, ORIGIN};
use serde_json::{Value as Json, json};
use tokio::net::TcpListener;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::support::{Client, Failure, PASSWORD, TestServer, songs::TestSong};

fn simfile(title: &str) -> Vec<u8> {
    format!(
        "#TITLE:{title};\n#ARTIST:Tester;\n#MUSIC:song.wav;\n#OFFSET:0.009;\n#BPMS:0=120;\n\
         #STOPS:;\n#NOTES:\ndance-single:\ntester:\nHard:\n7:\n0,0,0,0,0:\n\
         1000\n0100\n0010\n0001\n;\n"
    )
    .into_bytes()
}

fn wav() -> Vec<u8> {
    const RATE: u32 = 8000;
    let size = RATE * 2;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend(size.to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.resize(wav.len() + size as usize, 0);
    wav
}

fn pack_files(pack: &str, songs: &[&str]) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for song in songs {
        files.push((format!("{pack}/{song}/song.sm"), simfile(song)));
        files.push((format!("{pack}/{song}/song.wav"), wav()));
    }
    files
}

fn zip_of(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(name, options).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn single_zip(pack: &str, song: &str) -> Vec<u8> {
    zip_of(&pack_files(pack, &[song]))
}

async fn serve_slow(body: Vec<u8>, chunks: usize, delay: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = Router::new().route(
        "/archive.zip",
        get_route(move || {
            let body = body.clone();
            async move {
                let size = body.len().max(1);
                let part = (size / chunks.max(1)).max(1);
                let parts = body.chunks(part).map(<[u8]>::to_vec).collect::<Vec<_>>();
                let stream = futures_util::stream::unfold(
                    (parts, 0_usize),
                    move |(parts, index)| async move {
                        if index >= parts.len() {
                            return None;
                        }
                        if index > 0 && !delay.is_zero() {
                            tokio::time::sleep(delay).await;
                        }
                        let chunk = bytes::Bytes::from(parts[index].clone());
                        Some((Ok::<_, std::io::Error>(chunk), (parts, index + 1)))
                    },
                );
                let mut headers = HeaderMap::new();
                headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/zip"));
                headers.insert(
                    CONTENT_LENGTH,
                    HeaderValue::from_str(&body.len().to_string()).unwrap(),
                );
                (headers, Body::from_stream(stream))
            }
        }),
    );
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{address}/archive.zip")
}

async fn serve(body: Vec<u8>) -> String {
    serve_slow(body, 1, Duration::ZERO).await
}

async fn parse_upload(response: reqwest::Response) -> Result<Json, Failure> {
    let status = response.status().as_u16();
    let json = response.json::<Json>().await.unwrap();
    if status == 200 {
        return Ok(json);
    }
    let reason = json["details"][0]["debug"]["reason"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    Err(Failure {
        status,
        reason,
        json,
    })
}

async fn upload(
    server: &TestServer,
    client: &Client,
    name: &str,
    body: Vec<u8>,
) -> Result<Json, Failure> {
    let response = reqwest::Client::new()
        .post(format!("http://{}/uploads/{name}", server.running.address))
        .headers(client.headers.clone())
        .body(body)
        .send()
        .await
        .unwrap();
    parse_upload(response).await
}

async fn upload_with_length(
    server: &TestServer,
    client: &Client,
    name: &str,
    body: Vec<u8>,
    length: u64,
) -> Result<Json, Failure> {
    let response = reqwest::Client::new()
        .post(format!("http://{}/uploads/{name}", server.running.address))
        .headers(client.headers.clone())
        .header(CONTENT_LENGTH, length.to_string())
        .body(body)
        .send()
        .await
        .unwrap();
    parse_upload(response).await
}

async fn get_download(server: &TestServer, path: &str) -> Json {
    server
        .admin()
        .call("GetDownload", json!({"path": path}))
        .await
        .unwrap()
}

async fn wait_state(server: &TestServer, path: &str, state: &str) -> Json {
    server
        .until(async || get_download(server, path).await["state"] == state)
        .await;
    get_download(server, path).await
}

async fn wait_state_at(running: &Running, client: &Client, path: &str, state: &str) -> Json {
    let client = client.at(running);
    let wait = async {
        loop {
            let answer = client
                .call("GetDownload", json!({"path": path}))
                .await
                .unwrap();
            if answer["state"] == state {
                return answer;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), wait)
        .await
        .expect("it takes too long")
}

async fn create_link(server: &TestServer, url: &str) -> Json {
    server
        .editor()
        .call("CreateDownload", json!({"download": {"url": url}}))
        .await
        .unwrap()
}

async fn upload_good(server: &TestServer, name: &str, zip: Vec<u8>) -> Json {
    let made = upload(server, server.editor(), name, zip).await.unwrap();
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(server, &path, "SUCCEEDED").await
}

fn files_under(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("._") {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                files.insert(relative, fs::read(&path).unwrap());
            }
        }
    }
    files
}

fn visible_in_library(server: &TestServer) -> usize {
    fs::read_dir(server.packs())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with("._"))
        .count()
}

#[tokio::test]
async fn discovery_ac2_only_request_makes_download() {
    let server = TestServer::start().await;
    server.refresh().await;
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 0);
    assert_eq!(visible_in_library(&server), 0);

    let url = serve(single_zip("Pack", "Song")).await;
    let made = create_link(&server, &url).await;
    assert_eq!(made["state"], "PENDING");
    let path = made["path"].as_str().unwrap().to_owned();
    let done = wait_state(&server, &path, "SUCCEEDED").await;
    assert_eq!(done["packs"].as_array().unwrap().len(), 1);
    assert!(server.packs().join("Pack/Song/song.sm").is_file());

    let uploaded = upload(
        &server,
        server.editor(),
        "other.zip",
        single_zip("Other", "Song"),
    )
    .await
    .unwrap();
    assert_eq!(uploaded["type"], "UPLOAD");
    assert_eq!(uploaded["fileName"], "other.zip");
    let path = uploaded["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    assert!(server.packs().join("Other/Song/song.sm").is_file());
}

#[tokio::test]
async fn discovery_ac3_stop_leaves_no_partial_song() {
    let server = TestServer::start().await;
    server.refresh().await;
    let editor = server.editor().clone();
    let url = serve_slow(single_zip("Pack", "Song"), 10, Duration::from_millis(150)).await;
    let made = create_link(&server, &url).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "DOWNLOADING").await;
    let (running, folder) = server.restart().await;
    wait_state_at(&running, &editor, &path, "SUCCEEDED").await;
    running.stop().await.unwrap();

    let packs = folder.path().join("packs");
    assert!(packs.join("Pack/Song/song.sm").is_file());
    let cache = tempfile::tempdir().unwrap();
    let packs = deadsync_judge::load(&packs, cache.path()).unwrap();
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].songs.len(), 1);
}

fn refused_archives() -> Vec<(String, Vec<u8>)> {
    let mut cases = Vec::new();
    cases.push((
        "traversal".to_owned(),
        zip_of(&[("Pack/../evil.sm".to_owned(), simfile("Evil"))]),
    ));
    cases.push((
        "absolute".to_owned(),
        zip_of(&[("/Pack/song.sm".to_owned(), simfile("Evil"))]),
    ));
    let mut two_roots = pack_files("Pack", &["One"]);
    two_roots.extend(pack_files("Other", &["Two"]));
    cases.push(("second root".to_owned(), zip_of(&two_roots)));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("Pack/Song/song.sm", options).unwrap();
    zip.write_all(&simfile("Song")).unwrap();
    zip.add_symlink("Pack/Song/link.sm", "../../outside", options)
        .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    cases.push(("symlink".to_owned(), bytes));
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let special = options.external_attributes(0o010_644 << 16);
    zip.start_file("Pack/Song/song.sm", options).unwrap();
    zip.write_all(&simfile("Song")).unwrap();
    zip.start_file("Pack/Song/pipe", special).unwrap();
    zip.write_all(b"").unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    cases.push(("special file".to_owned(), bytes));
    cases.push((
        "duplicate case".to_owned(),
        zip_of(&[
            ("Pack/Song/song.sm".to_owned(), simfile("One")),
            ("Pack/Song/SONG.SM".to_owned(), simfile("Two")),
        ]),
    ));
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..200_001 {
        zip.start_file(format!("Pack/many/{index}"), options)
            .unwrap();
    }
    zip.start_file("Pack/Song/song.sm", options).unwrap();
    zip.write_all(&simfile("Song")).unwrap();
    cases.push((
        "too many entries".to_owned(),
        zip.finish().unwrap().into_inner(),
    ));
    let mut bytes = single_zip("Pack", "Song");
    let central = bytes
        .windows(4)
        .position(|window| window == b"PK\x01\x02")
        .unwrap();
    bytes[central + 24..central + 28].copy_from_slice(&(300_u32 * 1024 * 1024).to_le_bytes());
    cases.push(("too large".to_owned(), bytes));
    cases.push((
        "no simfile".to_owned(),
        zip_of(&[("Pack/readme.txt".to_owned(), b"nothing".to_vec())]),
    ));
    cases
}

#[tokio::test]
async fn discovery_ac4_unsafe_archive_refused() {
    let server = TestServer::start().await;
    server.refresh().await;
    for (index, (name, archive)) in refused_archives().into_iter().enumerate() {
        let made = upload(
            &server,
            server.editor(),
            &format!("bad-{index}.zip"),
            archive,
        )
        .await
        .unwrap_or_else(|failure| panic!("{name}: {failure}"));
        let path = made["path"].as_str().unwrap().to_owned();
        let failed = wait_state(&server, &path, "FAILED").await;
        assert_eq!(
            failed["problems"][0]["reason"], "ARCHIVE_REFUSED",
            "{name}: {failed}"
        );
    }
    assert_eq!(visible_in_library(&server), 0);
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
    let pack = zip_of(&pack_files("Pack", &["One", "Two"]));
    let single = single_zip("Pack", "One");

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

#[tokio::test]
async fn uploads_need_editor_and_origin() {
    let server = TestServer::start().await;
    server.refresh().await;
    let zip = || single_zip("Pack", "Song");

    let low = upload(&server, server.member(), "pack.zip", zip())
        .await
        .unwrap_err();
    assert_eq!(low.reason, "ROLE_TOO_LOW", "{low}");

    let browser = server.nobody().log_in("users/admin", PASSWORD).await;
    let other = browser.with(ORIGIN, "http://127.0.0.1:1");
    let wrong = upload(&server, &other, "pack.zip", zip())
        .await
        .unwrap_err();
    assert_eq!(wrong.reason, "NOT_SIGNED_IN", "{wrong}");

    let made = upload(&server, server.editor(), "pack.zip", zip())
        .await
        .unwrap();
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
    let bad = upload(&server, server.editor(), "bad%5Cname.zip", b"x".to_vec())
        .await
        .unwrap_err();
    assert_eq!(bad.reason, "INVALID_FIELD", "{bad}");
    let big = upload_with_length(
        &server,
        server.editor(),
        "big.zip",
        Vec::new(),
        64_u64 * 1024 * 1024 * 1024 + 1,
    )
    .await
    .unwrap_err();
    assert_eq!(big.reason, "INVALID_FIELD", "{big}");
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 0);
    assert_eq!(visible_in_library(&server), 0);

    fs::set_permissions(server.packs(), fs::Permissions::from_mode(0o555)).unwrap();
    let blocked = upload(
        &server,
        server.editor(),
        "pack.zip",
        single_zip("Pack", "Song"),
    )
    .await
    .unwrap_err();
    fs::set_permissions(server.packs(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(blocked.reason, "BLOCKED_BY_PROBLEM", "{blocked}");
    assert_eq!(
        blocked.json["details"][1]["debug"]["reason"], "STORAGE_FAILED",
        "{blocked}"
    );
}

#[tokio::test]
async fn create_same_link_returns_existing() {
    let server = TestServer::start().await;
    server.refresh().await;
    let url = serve_slow(single_zip("Pack", "Song"), 10, Duration::from_millis(150)).await;
    let first = create_link(&server, &url).await;
    let again = create_link(&server, &url).await;
    assert_eq!(first["path"], again["path"]);
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 1);
    let path = first["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "SUCCEEDED").await;
    let later = create_link(&server, &url).await;
    assert_ne!(later["path"], first["path"]);
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 2);
    let later = later["path"].as_str().unwrap().to_owned();
    wait_state(&server, &later, "SUCCEEDED").await;
}

#[tokio::test]
async fn retry_only_failed() {
    let server = TestServer::start().await;
    server.refresh().await;
    let bad = upload(
        &server,
        server.editor(),
        "bad.zip",
        zip_of(&[("Pack/readme.txt".to_owned(), b"no songs".to_vec())]),
    )
    .await
    .unwrap();
    let bad_path = bad["path"].as_str().unwrap().to_owned();
    let id = bad_path.rsplit('/').next().unwrap().to_owned();
    let source = server.packs().join("._grooverr/uploads").join(&id);
    wait_state(&server, &bad_path, "FAILED").await;
    assert!(
        source.is_file(),
        "the source of an upload stays for a retry"
    );
    let retried = server
        .editor()
        .call("RetryDownload", json!({"path": bad_path}))
        .await
        .unwrap();
    assert_eq!(retried["state"], "PENDING");
    wait_state(&server, &bad_path, "FAILED").await;
    assert!(source.is_file());

    let url = serve(single_zip("Pack", "Song")).await;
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
    upload_good(&server, "keep.zip", single_zip("Keep", "Song")).await;
    let url = serve_slow(single_zip("Slow", "Song"), 40, Duration::from_millis(150)).await;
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
async fn download_survives_restart() {
    let server = TestServer::start().await;
    server.refresh().await;
    let editor = server.editor().clone();
    let bad = upload(
        &server,
        server.editor(),
        "bad.zip",
        zip_of(&[("Pack/readme.txt".to_owned(), b"no songs".to_vec())]),
    )
    .await
    .unwrap();
    let bad_path = bad["path"].as_str().unwrap().to_owned();
    let bad_id = bad_path.rsplit('/').next().unwrap().to_owned();
    wait_state(&server, &bad_path, "FAILED").await;
    let source = server.packs().join("._grooverr/uploads").join(bad_id);
    let url = serve_slow(single_zip("Pack", "Song"), 10, Duration::from_millis(150)).await;
    let made = create_link(&server, &url).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(&server, &path, "DOWNLOADING").await;

    let (running, folder) = server.restart().await;
    assert!(
        source.is_file(),
        "an upload that waits stays after a restart"
    );
    wait_state_at(&running, &editor, &path, "SUCCEEDED").await;
    assert!(folder.path().join("packs/Pack/Song/song.sm").is_file());
    let songs = editor
        .at(&running)
        .call("ListSongs", json!({"parent": "packs/-"}))
        .await
        .unwrap();
    assert_eq!(songs["totalSize"], 1);
    running.stop().await.unwrap();
}

#[tokio::test]
async fn list_downloads_filters_match_catalog() {
    let server = TestServer::start().await;
    TestSong::new("Keep").write(&server.packs().join("KeepPack"));
    server.refresh().await;
    let done = upload_good(&server, "one.zip", single_zip("Pack", "Song")).await;
    let path = done["path"].as_str().unwrap().to_owned();
    let pack = done["packs"][0].as_str().unwrap().to_owned();
    let song = done["song"].as_str().unwrap().to_owned();

    let filter = |filter: String| json!({"filter": filter});
    assert_eq!(
        server
            .list("ListDownloads", filter(format!("\"{pack}\" in packs")))
            .await
            .len(),
        1
    );
    assert_eq!(
        server
            .list("ListDownloads", filter("packs.size() == 1".to_owned()))
            .await
            .len(),
        1
    );
    assert_eq!(
        server
            .list("ListDownloads", filter(format!("song == \"{song}\"")))
            .await
            .len(),
        1
    );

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
