//! Folders that are mounted so that nobody can write in them (ADR-0057). That is a choice, and not a fault.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

use deadsync_judge::ScoreFile;
use grooverr::server::files::mount_read_only;
use serde_json::{Value as Json, json};
use tracing_subscriber::fmt::MakeWriter;

use crate::support::{self, TestServer, files::tree, songs::TestSong, write_profile};

const ANN: &str = "0a0a0a0a-0000-4000-8000-000000000001";

/// Keeps the warnings and errors of the log.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Log {
    fn start() -> Self {
        let log = Self::default();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::WARN)
            .with_writer(log.clone());
        subscriber.init();
        log
    }

    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl Write for Log {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Log {
    type Writer = Self;

    fn make_writer(&'a self) -> Self {
        self.clone()
    }
}

/// The paths of what is there.
struct There {
    song: Json,
    pack: Json,
    series: Json,
    list: Json,
    list_etag: Json,
    course: Json,
    course_etag: Json,
    heart: Json,
    play: Json,
}

/// The folder of the user as the game left it.
fn write_all(folder: &Path) {
    TestSong::new("Song").write(&folder.join("packs/Pack"));
    let ini = "[Group]\nVersion=1\nSeries=01 - Made-up\nSyncOffset=ITG\n";
    fs::write(folder.join("packs/Pack/Pack.ini"), ini).unwrap();
    // A crash of a download and of a heart left these. They stay, because nobody may delete them.
    fs::create_dir_all(folder.join("packs/._grooverr/1")).unwrap();
    let profile = write_profile(&folder.join("save/profiles"), "Ann", ANN);
    fs::write(profile.join("favorites.txt.grooverr-part"), "").unwrap();
    fs::write(profile.join("favorites.txt"), HASH).unwrap();
    deadsync_judge::write_score(&profile, HASH, &ScoreFile::default()).unwrap();
    for (name, text) in [
        ("playlists/Mine.txt", "Pack/Song\n"),
        (
            "courses/Weekend.crs",
            "#COURSE:Weekend;\n#SONG:Pack/Song:Hard:;\n",
        ),
    ] {
        let file = folder.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

/// The hash of the chart of a `TestSong`.
const HASH: &str = "995f5aeb1187a4a4";

async fn start_in(folder: tempfile::TempDir) -> (TestServer, There) {
    let server = TestServer::start_in(folder).await;
    server.refresh().await;
    server.read_small_folders().await;
    let player = json!({"player": format!("players/{ANN}")});
    let player = json!({"path": "users/member/access", "user_access": player});
    server
        .admin()
        .call("UpdateUserAccess", player)
        .await
        .unwrap();
    let first = async |method: &str, parent: &str| {
        let all = server.list(method, json!({ "parent": parent })).await;
        all[0]["path"].clone()
    };
    let only = async |method: &str| server.list(method, json!({})).await[0]["path"].clone();
    let etag = async |method: &str, path: &Json| {
        server.call(method, json!({ "path": path })).await["etag"].clone()
    };
    let (list, course) = (only("ListPlaylists").await, only("ListCourses").await);
    let there = There {
        song: first("ListSongs", "packs/-").await,
        pack: only("ListPacks").await,
        series: only("ListSeries").await,
        list_etag: etag("GetPlaylist", &list).await,
        list,
        course_etag: etag("GetCourse", &course).await,
        course,
        heart: first("ListFavorites", "players/-").await,
        play: first("ListPlays", "players/-").await,
    };
    (server, there)
}

/// Each file with its content and the time of its last change, without our database.
fn state(folder: &Path) -> BTreeMap<PathBuf, (Json, SystemTime)> {
    let mut all = BTreeMap::new();
    for name in ["packs", "save", "playlists", "courses"] {
        let place = folder.join(name);
        for (path, content) in tree(&place) {
            let path = place.join(path);
            let changed = fs::metadata(&path).unwrap().modified().unwrap();
            all.insert(path, (json!(content), changed));
        }
    }
    all
}

/// All calls that would change a file.
fn writes(there: &There, new: &Path) -> Vec<(&'static str, Json)> {
    let There {
        song,
        pack,
        series,
        list,
        list_etag,
        course,
        course_etag,
        heart,
        play,
    } = there;
    let player = format!("players/{ANN}");
    let entry = json!({"path": list, "song": song});
    vec![
        ("CreatePlayer", json!({"player": {"display_name": "New"}})),
        (
            "UpdatePlayer",
            json!({"path": player, "player": {"display_name": "Anna"}}),
        ),
        (
            "CreatePlaylist",
            json!({"playlist": {"display_name": "New"}}),
        ),
        (
            "CreatePlaylist",
            json!({"playlist": {"display_name": "New", "player": player}}),
        ),
        (
            "UpdatePlaylist",
            json!({"path": list, "playlist": {"sections": [], "etag": list_etag}, "update_mask": "sections"}),
        ),
        ("RemovePlaylistSong", entry),
        (
            "RenamePlaylist",
            json!({"path": list, "display_name": "Other"}),
        ),
        ("DeletePlaylist", json!({"path": list})),
        (
            "CreateCourse",
            json!({"course": {"display_name": "New", "entries": [{"song": song, "difficulty": "HARD"}]}}),
        ),
        (
            "UpdateCourse",
            json!({"path": course, "course": {"display_name": "Other", "etag": course_etag}, "update_mask": "display_name"}),
        ),
        ("DeleteCourse", json!({"path": course})),
        (
            "CreateFavorite",
            json!({"parent": player, "favorite": {"pack": pack}}),
        ),
        ("DeleteFavorite", json!({"path": heart})),
        ("DeletePlay", json!({"path": play})),
        (
            "UpdatePack",
            json!({"path": pack, "pack": {"display_name": "Other"}}),
        ),
        (
            "UpdateSong",
            json!({"path": song, "song": {"offset_seconds": 0.5}}),
        ),
        ("DeletePack", json!({"path": pack, "force": true})),
        ("OrderSeries", json!({"unordered_series": [series]})),
        (
            "CreateDownload",
            json!({"download": {"url": "http://127.0.0.1:1/pack.zip", "song_folder": support::song_folder()}}),
        ),
        ("CreateSongFolder", json!({"song_folder": {}})),
        (
            "CreateGame",
            json!({"game": {"type": "DEADSYNC", "directory": new}}),
        ),
    ]
}

#[tokio::test]
async fn existing_library_ac18_with_all_read_only_nothing_is_wrong_and_nothing_is_written() {
    let log = Log::start();
    let folder = tempfile::tempdir().unwrap();
    write_all(folder.path());
    let before = state(folder.path());
    mount_read_only(folder.path().to_owned());
    let (server, there) = start_in(folder).await;

    for (method, path) in [
        ("GetSongFolder", support::song_folder()),
        ("GetGame", support::game()),
        (
            "GetGameProfile",
            support::profile_path(&format!("players/{ANN}")),
        ),
    ] {
        let found = server.call(method, json!({ "path": path })).await;
        assert_eq!(found["writable"], false, "{found}");
        assert!(found.get("problems").is_none(), "{found}");
    }
    let mut others = Vec::new();
    for (method, request) in writes(&there, &server.folder().join("new")) {
        let answer = server.admin().call(method, request).await;
        let reason = answer.map_or_else(|failure| failure.reason.clone(), |_| "OK".to_owned());
        if reason != "READ_ONLY" {
            others.push((method, reason));
        }
    }
    assert_eq!(others, Vec::new());
    let upload = server
        .admin()
        .upload("pack.zip", b"PK".to_vec(), None)
        .await;
    assert_eq!(upload.unwrap_err().reason, "READ_ONLY");

    // The work in the background leaves them alone too, also after a start.
    let server = server.started_again().await;
    for _ in 0..3 {
        server.refresh().await;
        server.read_small_folders().await;
    }
    let issues = server.list("ListHealthIssues", json!({})).await;
    assert_eq!(issues, Vec::<Json>::new());
    assert!(state(server.folder()) == before, "a file has changed");
    assert_eq!(log.text(), "");
}

#[tokio::test]
async fn existing_library_ac19_songs_can_be_read_only_and_profiles_not() {
    let folder = tempfile::tempdir().unwrap();
    write_all(folder.path());
    mount_read_only(folder.path().join("packs"));
    let (server, there) = start_in(folder).await;
    let heart = json!({"parent": "players/me", "favorite": {"pack": there.pack}});
    server.call("CreateFavorite", heart).await;
    let hearts = server.profiles().join("Ann/favorited_packs.txt");
    assert_eq!(fs::read_to_string(hearts).unwrap().trim(), "Pack");
    let list = json!({"playlist": {"display_name": "New", "player": "players/me"}});
    server.call("CreatePlaylist", list).await;
    assert!(server.profiles().join("Ann/playlists/New.txt").is_file());
    let correction = json!({"path": there.song, "song": {"offset_seconds": 0.5}});
    let refused = server.editor().call("UpdateSong", correction).await;
    assert_eq!(refused.unwrap_err().reason, "READ_ONLY");
}
