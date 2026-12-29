//! `ProjectionService`, and the folders that it makes.

use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
};

use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::{
    players::write_later,
    support::{TestServer, config, songs::TestSong},
};

/// The content of all files in a folder, by their paths in it. A folder has none.
type Tree = BTreeMap<PathBuf, Option<Vec<u8>>>;

pub fn tree(folder: &Path) -> Tree {
    let mut found = Tree::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).into_iter().flatten() {
            let path = entry.unwrap().path();
            let content = path.is_file().then(|| fs::read(&path).unwrap());
            if path.is_dir() {
                folders.push(path.clone());
            }
            found.insert(path.strip_prefix(folder).unwrap().to_owned(), content);
        }
    }
    found
}

/// The folders of the songs, such as `Pack/Song`.
pub fn songs_in(folder: &Path) -> Vec<String> {
    let files = tree(folder).into_keys();
    let simfiles = files.filter(|file| file.ends_with("song.sm"));
    simfiles
        .map(|file| file.parent().unwrap().to_str().unwrap().to_owned())
        .collect()
}

impl TestServer {
    pub fn arcade(&self) -> PathBuf {
        self.folder().join("projections/arcade")
    }

    /// Makes `projections/arcade` and waits until it is as asked, or cannot be.
    pub async fn project(&self, projection: Json) -> Json {
        let request = json!({"id": "arcade", "projection": projection});
        let created = self.admin().call("CreateProjection", request).await;
        assert_eq!(created.unwrap()["state"], "CREATING");
        self.settled().await
    }

    pub async fn change(&self, projection: Json, mask: Option<&str>) -> Json {
        let mut request = json!({"path": "projections/arcade", "projection": projection});
        if let Some(mask) = mask {
            request["updateMask"] = json!(mask);
        }
        let changed = self.editor().call("UpdateProjection", request).await;
        changed.unwrap();
        self.settled().await
    }

    /// The projection when the worker has done all that it can.
    pub async fn settled(&self) -> Json {
        let get = async || {
            let path = json!({"path": "projections/arcade"});
            self.member().call("GetProjection", path).await.unwrap()
        };
        self.until(async || {
            ["ACTIVE", "FAILED"]
                .map(Json::from)
                .contains(&get().await["state"])
        })
        .await;
        get().await
    }
}

fn ini(pack: &Path, text: &str) {
    fs::create_dir_all(pack).unwrap();
    fs::write(pack.join("Pack.ini"), format!("[Group]\nVersion=1\n{text}")).unwrap();
}

/// The songs `Pack/One` and `Pack/Two`, with a banner.
async fn two_songs() -> TestServer {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    ini(&pack, "SyncOffset=ITG\n");
    fs::create_dir(pack.join("Images")).unwrap();
    fs::write(pack.join("Images/banner.png"), "an image").unwrap();
    TestSong::new("One").write(&pack);
    // With other steps, so that it is no copy.
    let two = TestSong {
        charts: vec![("dance-single", "Hard", 9, "0001\n0010\n0100\n1000")],
        ..TestSong::new("Two")
    };
    two.write(&pack);
    server.refresh().await;
    server
}

#[tokio::test]
async fn catalog_ac1_add_and_remove_change_no_original() {
    let server = two_songs().await;
    let before = tree(&server.packs());
    let made = server.project(json!({"filter": "true"})).await;
    assert_eq!(
        (&made["state"], &made["songCount"]),
        (&json!("ACTIVE"), &json!(2))
    );
    assert_eq!(tree(&server.arcade()), tree(&server.packs()));

    server.change(json!({"sync": "NULL_SYNC"}), None).await;
    assert_ne!(tree(&server.arcade()), before);
    server
        .change(json!({"filter": "display_name == \"One\""}), None)
        .await;
    assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);
    server.change(json!({"filter": "false"}), None).await;
    assert_eq!(tree(&server.arcade()), Tree::new());
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn catalog_ac2_a_song_takes_almost_no_space() {
    let server = two_songs().await;
    let movie = server.packs().join("Pack/One/movie.avi");
    fs::write(&movie, vec![7; 3_000_000]).unwrap();
    server.refresh().await;
    server
        .project(json!({"filter": "true", "sync": "NULL_SYNC"}))
        .await;
    let own = tree(&server.arcade())
        .into_keys()
        .map(|file| server.arcade().join(file));
    let own = own
        .map(|file| fs::metadata(file).unwrap())
        .filter(|about| about.nlink() == 1);
    let bytes = own.map(|about| about.blocks() * 512).sum::<u64>();
    assert!(bytes < 1_000_000, "{bytes}");
    assert_eq!(fs::metadata(&movie).unwrap().nlink(), 2);
}

/// Stops the server at each change of a file, as a kill does, and starts it again.
#[tokio::test]
async fn catalog_ac3_ac13_a_kill_leaves_no_half_song_and_changes_nothing_in_the_end() {
    let mut server = two_songs().await;
    TestSong::new("Three").write(&server.packs().join("Pack"));
    TestSong::new("Four").write(&server.packs().join("Other"));
    server.refresh().await;
    // From one to the other, songs come, go and change, and so do packs.
    let before = json!({"filter": "display_name in [\"One\", \"Two\"]", "sync": null});
    let after =
        json!({"filter": "display_name in [\"One\", \"Three\", \"Four\"]", "sync": "NULL_SYNC"});
    let both = Some("filter,sync");
    server.project(after.clone()).await;
    let expected = tree(&server.arcade());
    assert_eq!(songs_in(&server.arcade()).len(), 3);
    for changes in 0.. {
        server.change(before.clone(), both).await;
        assert_eq!(songs_in(&server.arcade()), ["Pack/One", "Pack/Two"]);
        server.running.app.files.stop_after(changes);
        let settled = server.change(after.clone(), both).await;
        for song in songs_in(&server.arcade()) {
            let there = tree(&server.arcade().join(&song));
            let original = tree(&server.packs().join(&song));
            assert!(
                there.keys().eq(original.keys()),
                "{changes}: half of {song}"
            );
        }
        server = server.started_again().await;
        server
            .until(async || server.settled().await["state"] == "ACTIVE")
            .await;
        assert_eq!(tree(&server.arcade()), expected, "after {changes} changes");
        if settled["state"] == "ACTIVE" {
            assert!(changes > 20, "it did not stop anywhere");
            return;
        }
    }
}

/// Starts the server again as after an upgrade, which empties the index. `change` comes between the two.
async fn upgraded_after(server: TestServer, change: impl FnOnce()) -> TestServer {
    let clear = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute_batch("UPDATE index_version SET version = 'old'")?;
        Ok(())
    };
    let nobody = grooverr::server::caller::Caller::server();
    server.running.app.db.write(&nobody, clear).await.unwrap();
    server.started_again_after(change).await
}

/// Waits until the projection has this state, and gives its first problem.
async fn first_problem(server: &TestServer, state: &str) -> Json {
    server
        .until(async || server.settled().await["state"] == state)
        .await;
    server.settled().await["problems"][0].clone()
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

const ON_A_LIST: &str = r#"in_playlist("playlists/-") || in_course("courses/-")"#;

/// Makes a playlist with `Pack/One`, for a player or for everybody.
async fn playlist_with_one(server: &TestServer, player: Json) {
    let playlist = json!({"display_name": "Mine", "player": player,
        "sections": [{"entries": [{"unresolved_song": "Pack/One"}]}]});
    let request = json!({"playlist": playlist});
    server.call("CreatePlaylist", request).await;
}

/// An upgrade can empty the index at a moment when a disk is not there.
#[tokio::test]
async fn no_song_leaves_while_a_folder_is_gone() {
    for folder in ["profiles", "playlists", "courses"] {
        let server = two_songs().await;
        server.player("Ann", "users/member").await;
        match folder {
            "profiles" => playlist_with_one(&server, json!("players/me")).await,
            "playlists" => playlist_with_one(&server, Json::Null).await,
            _ => {
                let songs = json!({"parent": "packs/-", "filter": "display_name == \"One\""});
                let song = server.list("ListSongs", songs).await.remove(0);
                let entry = json!({"song": song["path"], "difficulty": "HARD"});
                let course = json!({"display_name": "Mine", "entries": [entry]});
                let made = server
                    .editor()
                    .call("CreateCourse", json!({"course": course}));
                made.await.unwrap();
            }
        }
        server.project(json!({"filter": ON_A_LIST})).await;
        assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);

        let (place, away) = (server.folder().join(folder), server.folder().join("away"));
        let server = upgraded_after(server, || fs::rename(&place, &away).unwrap()).await;
        let problem = first_problem(&server, "FAILED").await;
        assert_eq!(problem["folder"], json!(place), "{problem}");
        assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);
        // Others can come.
        let more = format!("{ON_A_LIST} || display_name == \"Two\"");
        server.change(json!({"filter": more}), None).await;
        assert_eq!(songs_in(&server.arcade()).len(), 2);

        fs::rename(&away, &place).unwrap();
        assert_eq!(first_problem(&server, "ACTIVE").await, Json::Null);
        assert_eq!(songs_in(&server.arcade()).len(), 2);
    }
}

#[tokio::test]
async fn no_song_leaves_while_a_file_of_a_player_cannot_be_read() {
    let server = two_songs().await;
    let (_, profile) = server.player("Ann", "users/member").await;
    // If it is not there, nobody knows if `Mine` was in it.
    fs::create_dir(server.folder().join("playlists")).unwrap();
    playlist_with_one(&server, json!("players/me")).await;
    server.project(json!({"filter": ON_A_LIST})).await;
    assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);

    let file = profile.join("playlists/Mine.txt");
    let server = upgraded_after(server, || set_mode(&file, 0o000)).await;
    let problem = first_problem(&server, "FAILED").await;
    assert_eq!(problem["file"], json!(file), "{problem}");
    assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);

    // Now it is really gone, and not only out of reach.
    fs::remove_file(&file).unwrap();
    assert_eq!(first_problem(&server, "ACTIVE").await, Json::Null);
    assert_eq!(songs_in(&server.arcade()), Vec::<String>::new());
}

#[tokio::test]
async fn no_song_leaves_while_a_course_cannot_be_read() {
    let server = two_songs().await;
    let folder = server.folder().join("courses/Nested");
    let file = folder.join("Mine.crs");
    fs::create_dir_all(&folder).unwrap();
    fs::write(&file, "#COURSE:Mine;\n#SONG:Pack/One:Hard:;\n").unwrap();
    server.read_small_folders().await;
    server.project(json!({"filter": ON_A_LIST})).await;
    assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);
    let courses = server.list("ListCourses", json!({})).await;

    // The index keeps what it has, so there is nothing to hold.
    let wrong = async |field: &str, place: &Path| {
        server.read_small_folders().await;
        let issues = server.list("ListHealthIssues", json!({})).await;
        assert_eq!(issues[0]["problem"][field], json!(place), "{issues:?}");
        assert_eq!(server.list("ListCourses", json!({})).await, courses);
        assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);
    };
    set_mode(&folder, 0o000);
    wrong("folder", &folder).await;
    set_mode(&folder, 0o755);
    let change = || {
        write_later(&file, "#COURSE:Mine;\n#SONG:Pack/One:Easy:;\n");
        set_mode(&file, 0o000);
    };
    server.locked(change).await;
    wrong("file", &file).await;
    set_mode(&file, 0o644);
    server.read_small_folders().await;
    assert_eq!(
        server.list("ListHealthIssues", json!({})).await,
        Vec::<Json>::new()
    );

    // A person is in the middle of an edit.
    write_later(&file, "#COURSE");
    let problem = first_problem(&server, "FAILED").await;
    assert_eq!(problem["file"], json!(file), "{problem}");
    assert_eq!(songs_in(&server.arcade()), ["Pack/One"]);

    fs::remove_file(&file).unwrap();
    assert_eq!(first_problem(&server, "ACTIVE").await, Json::Null);
    assert_eq!(songs_in(&server.arcade()), Vec::<String>::new());
}

#[tokio::test]
async fn catalog_ac4_without_the_database_the_songs_stay() {
    let server = two_songs().await;
    server.project(json!({"filter": "true"})).await;
    let before = tree(&server.arcade());
    let folder = server.stop().await;
    fs::remove_dir_all(folder.path().join("config")).unwrap();

    let server = TestServer::start_in(folder).await;
    server.refresh().await;
    assert_eq!(
        server.list("ListProjections", json!({})).await,
        Vec::<Json>::new()
    );
    assert_eq!(tree(&server.arcade()), before);
    // It takes the folder over. A song that nobody knows stays, and so does what is not a pack.
    TestSong::new("Lost").write(&server.arcade().join("Lost Pack"));
    TestSong::new("Deep").write(&server.arcade().join("Series/Deep Pack"));
    fs::create_dir(server.arcade().join(".stfolder")).unwrap();
    fs::create_dir(server.arcade().join("Notes")).unwrap();
    let made = server
        .project(json!({"filter": "display_name == \"One\""}))
        .await;
    assert_eq!(made["state"], "FAILED");
    let reasons = made["problems"].as_array().unwrap().iter();
    let reasons = reasons.map(|problem| (problem["reason"].clone(), problem["folder"].clone()));
    let lost = ["Lost Pack/Lost", "Series/Deep Pack"].map(|song| {
        let folder = server.arcade().join(song);
        (json!("ORIGINAL_MISSING"), json!(folder))
    });
    assert_eq!(reasons.collect::<Vec<_>>(), lost);
    assert_eq!(
        songs_in(&server.arcade()),
        ["Lost Pack/Lost", "Pack/One", "Series/Deep Pack/Deep"]
    );
    assert!(server.arcade().join(".stfolder").exists() && server.arcade().join("Notes").exists());
}

/// Nothing if the song is not there, as for a moment while another one takes its place.
fn offset(song: &Path) -> Option<f32> {
    let simfile = fs::read_to_string(song.join("song.sm")).ok()?;
    let offset = simfile.split("#OFFSET:").nth(1).unwrap();
    Some(offset.split(';').next().unwrap().parse().unwrap())
}

#[tokio::test]
async fn catalog_ac7_a_song_with_itg_sync_moves_by_9_ms() {
    let server = two_songs().await;
    // The simfiles of a test have the offset 0.009.
    server
        .project(json!({"filter": "true", "sync": "NULL_SYNC"}))
        .await;
    let charts = server.list("ListCharts", json!({})).await;
    let song = server.arcade().join("Pack/One");
    assert!(offset(&song).unwrap().abs() < 0.000_1);
    let cache = tempfile::tempdir().unwrap();
    let judged = deadsync_judge::load(&server.arcade(), cache.path()).unwrap();
    assert_eq!((judged.len(), judged[0].sync), (1, Some("NULL")));
    assert_eq!(judged[0].songs.len(), 2);
    for chart in judged[0].songs.iter().flat_map(|song| &song.charts) {
        let path = json!(format!("charts/{}", chart.hash));
        assert!(charts.iter().any(|ours| ours["path"] == path));
    }
    // DeadSync also reads an offset without its `;`.
    let open = server.packs().join("Pack/One/song.sm");
    let simfile = fs::read_to_string(&open).unwrap();
    fs::write(&open, simfile.replace("#OFFSET:0.009;", "#OFFSET:0.109")).unwrap();
    server.refresh().await;
    let one = json!({"parent": "packs/-", "filter": "display_name == \"One\""});
    let read = server.list("ListSongs", one).await[0]["offsetSeconds"].clone();
    assert!((read.as_f64().unwrap() - 0.109).abs() < 0.000_1);
    server
        .until(async || offset(&song).is_some_and(|offset| (offset - 0.1).abs() < 0.000_1))
        .await;

    // Back to the sync of the original, and then as it was published.
    server.change(json!({"sync": "ITG_SYNC"}), None).await;
    assert_eq!(tree(&server.arcade()), tree(&server.packs()));
    server.change(json!({"sync": "NULL_SYNC"}), None).await;
    server.change(json!({}), Some("sync")).await;
    assert_eq!(tree(&server.arcade()), tree(&server.packs()));
}

#[tokio::test]
async fn catalog_ac8_a_song_with_unknown_sync_stays_as_it_is() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    server
        .project(json!({"filter": "true", "sync": "ITG_SYNC"}))
        .await;
    let song = |folder: PathBuf| tree(&folder.join("Pack/Song"));
    assert_eq!(song(server.arcade()), song(server.packs()));
    // The game must know what the others have.
    let ini = fs::read_to_string(server.arcade().join("Pack/Pack.ini")).unwrap();
    assert_eq!(ini, "[Group]\nSyncOffset=ITG\nVersion=1\n");
}

#[tokio::test]
async fn catalog_ac9_copies_are_all_in_the_folder() {
    let server = TestServer::start().await;
    for pack in ["A", "B", "C"] {
        TestSong::new("Same").write(&server.packs().join(pack));
    }
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);
    let made = server.project(json!({"filter": "true"})).await;
    assert_eq!(made["songCount"], 3);
    assert_eq!(songs_in(&server.arcade()), ["A/Same", "B/Same", "C/Same"]);
}

#[tokio::test]
async fn catalog_ac10_a_song_on_the_list_comes_and_goes() {
    let server = two_songs().await;
    let playlist = json!({"playlist": {"display_name": "Party"}});
    let playlist = server
        .member()
        .call("CreatePlaylist", playlist)
        .await
        .unwrap();
    let playlist = playlist["path"].as_str().unwrap();
    let made = server
        .project(json!({"filter": format!("in_playlist(\"{playlist}\")")}))
        .await;
    assert_eq!(
        (&made["state"], &made["songCount"]),
        (&json!("ACTIVE"), &json!(0))
    );
    let one = json!({"parent": "packs/-", "filter": "display_name == \"One\""});
    let one = server.list("ListSongs", one).await[0]["path"].clone();
    let entry = json!({"path": playlist, "song": one});
    for (method, expected) in [
        ("AddPlaylistSong", vec!["Pack/One"]),
        ("RemovePlaylistSong", vec![]),
    ] {
        server.member().call(method, entry.clone()).await.unwrap();
        server
            .until(async || songs_in(&server.arcade()) == expected)
            .await;
    }
    // Also when somebody else changes the file.
    fs::write(server.folder().join("playlists/Party.txt"), "Pack/Two\n").unwrap();
    server
        .until(async || songs_in(&server.arcade()) == ["Pack/Two"])
        .await;
}

#[tokio::test]
async fn catalog_ac12_a_mistake_elsewhere_takes_no_song_out() {
    let server = two_songs().await;
    let playlist = json!({"playlist": {"display_name": "Party"}});
    let playlist = server
        .member()
        .call("CreatePlaylist", playlist)
        .await
        .unwrap();
    let path = playlist["path"].as_str().unwrap();
    server
        .project(json!({"filter": format!("!in_playlist(\"{path}\")")}))
        .await;
    let before = tree(&server.arcade());
    let delete = json!({"path": path});
    server
        .member()
        .call("DeletePlaylist", delete)
        .await
        .unwrap();
    server
        .until(async || server.settled().await["state"] == "FAILED")
        .await;
    let problem = &server.settled().await["problems"][0];
    assert_eq!(problem["reason"], "UNRESOLVED_FILTER");
    assert_eq!(problem["missingResource"], path);
    assert_eq!(tree(&server.arcade()), before);

    // A disk that is gone, and a song that somebody deleted by hand.
    let away = server.folder().join("away");
    fs::rename(server.packs(), &away).unwrap();
    let changed = server.change(json!({"filter": "false"}), None).await;
    assert_eq!(changed["state"], "FAILED");
    assert_eq!(changed["problems"].as_array().unwrap().len(), 2);
    assert_eq!(changed["problems"][0]["reason"], "ORIGINAL_MISSING");
    assert_eq!(tree(&server.arcade()), before);
    let delete = json!({"path": "projections/arcade"});
    let failure = server
        .admin()
        .call("DeleteProjection", delete)
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM");
    assert_eq!(tree(&server.arcade()), before);
    fs::rename(&away, server.packs()).unwrap();
    fs::remove_dir_all(server.packs().join("Pack/Two")).unwrap();
    server.refresh().await;
    server
        .until(async || songs_in(&server.arcade()) == ["Pack/Two"])
        .await;
    assert_eq!(
        server.settled().await["problems"][0]["reason"],
        "ORIGINAL_MISSING"
    );
}

#[tokio::test]
async fn catalog_ac14_one_bad_song_does_not_stop_the_others() {
    let server = two_songs().await;
    let bad = server.packs().join("Pack/One");
    symlink("nowhere", bad.join("movie.avi")).unwrap();
    let made = server.project(json!({"filter": "true"})).await;
    assert_eq!(made["state"], "FAILED");
    assert_eq!(made["pendingSongCount"], 1);
    assert_eq!(made["problems"][0]["reason"], "STORAGE_FAILED");
    assert_eq!(made["problems"][0]["folder"], json!(bad));
    assert_eq!(songs_in(&server.arcade()), ["Pack/Two"]);

    // Only a person can correct a simfile, so there is no second try.
    fs::remove_file(bad.join("movie.avi")).unwrap();
    // DeadSync reads the first one by name, and that is still good.
    let other = bad.join("z.sm");
    fs::write(&other, "#OFFSET:abc;").unwrap();
    server.refresh().await;
    let changed = server.change(json!({"sync": "NULL_SYNC"}), None).await;
    assert_eq!(changed["state"], "FAILED");
    assert_eq!(changed["problems"][0]["file"], json!(other));

    fs::remove_file(other).unwrap();
    let again = json!({"path": "projections/arcade"});
    let again = server
        .member()
        .call("RefreshProjection", again)
        .await
        .unwrap();
    assert_eq!(again["state"], "UPDATING");
    let settled = server.settled().await;
    assert_eq!(
        (&settled["state"], &settled["songCount"]),
        (&json!("ACTIVE"), &json!(2))
    );
    assert_eq!(settled.get("problems"), None);
}

#[tokio::test]
async fn what_the_songs_of_a_pack_share_comes_and_goes_with_them() {
    let server = two_songs().await;
    // The folder of a series is not in the projection, so `Pack.ini` says it.
    let deep = server.packs().join("The Series/Deep");
    ini(&deep, "DisplayTitle=Deep Pack\n");
    TestSong::new("Three").write(&deep);
    server.refresh().await;
    server.project(json!({"filter": "true"})).await;
    let read = |file: &str| fs::read_to_string(server.arcade().join(file)).unwrap();
    assert_eq!(
        read("Deep/Pack.ini"),
        "[Group]\nSeries=The Series\nVersion=1\nDisplayTitle=Deep Pack\n"
    );
    // `Pack.ini` is a copy, so a program that writes in it does not change the original.
    let links = |file| fs::metadata(server.arcade().join(file)).unwrap().nlink();
    assert_eq!(
        (links("Pack/Pack.ini"), links("Pack/Images/banner.png")),
        (1, 2)
    );

    // Somebody changes the original, and the projection by hand.
    fs::remove_dir_all(server.packs().join("Pack/Images")).unwrap();
    fs::write(server.packs().join("Pack/Images"), "a file now").unwrap();
    fs::write(server.arcade().join("Pack/Pack.ini"), "wrong").unwrap();
    fs::write(server.arcade().join("Pack/One/extra.txt"), "wrong").unwrap();
    let path = json!({"path": "projections/arcade"});
    server
        .member()
        .call("RefreshProjection", path)
        .await
        .unwrap();
    server.settled().await;
    assert_eq!(
        tree(&server.arcade().join("Pack")),
        tree(&server.packs().join("Pack"))
    );
    // The last song takes the rest along.
    let rest = json!({"filter": "display_name == \"Three\""});
    server.change(rest, None).await;
    assert!(!server.arcade().join("Pack").exists());
}

#[tokio::test]
async fn a_library_that_is_taken_out_takes_its_songs_along() {
    let server = two_songs().await;
    let second = server.folder().join("second");
    TestSong::new("Other").write(&second.join("Other Pack"));
    let library = json!({"library": {"folder": second}});
    let library = server.admin().call("CreateLibrary", library).await.unwrap();
    server.refresh().await;
    server.project(json!({"filter": "true"})).await;
    assert_eq!(songs_in(&server.arcade()).len(), 3);
    let path = json!({"path": library["path"]});
    server.admin().call("DeleteLibrary", path).await.unwrap();
    // The folder of the pack leaves after its last song.
    server
        .until(async || !server.arcade().join("Other Pack").exists())
        .await;
    assert_eq!(songs_in(&server.arcade()), ["Pack/One", "Pack/Two"]);
    assert_eq!(server.settled().await["state"], "ACTIVE");
}

#[tokio::test]
async fn a_projection_is_made_changed_and_deleted() {
    let server = two_songs().await;
    let create = async |id: &str, projection: Json| {
        let request = json!({"id": id, "projection": projection});
        server.admin().call("CreateProjection", request).await
    };
    for (projection, reason) in [
        (json!({"filter": "nope == 1"}), "INVALID_FILTER"),
        (
            json!({"filter": "in_playlist(\"playlists/gone\")"}),
            "NOT_FOUND",
        ),
        (
            json!({"filter": "favorited_by(\"players/me\")"}),
            "INVALID_FIELD",
        ),
        (json!({}), "INVALID_FIELD"),
    ] {
        assert_eq!(
            create("arcade", projection).await.unwrap_err().reason,
            reason
        );
    }
    server.project(json!({"filter": "true"})).await;
    let again = create("arcade", json!({"filter": "true"})).await;
    assert_eq!(again.unwrap_err().reason, "ALREADY_EXISTS");
    create("home", json!({"filter": "false", "display_name": "A home"}))
        .await
        .unwrap();
    let all = server.list("ListProjections", json!({})).await;
    let names = all
        .iter()
        .map(|one| one["path"].clone())
        .collect::<Vec<_>>();
    assert_eq!(names, ["projections/home", "projections/arcade"]);

    // A new name is no work.
    let renamed = json!({"path": "projections/arcade", "projection": {"display_name": "Pads"}});
    let renamed = server
        .editor()
        .call("UpdateProjection", renamed)
        .await
        .unwrap();
    assert_eq!(
        (&renamed["displayName"], &renamed["state"]),
        (&json!("Pads"), &json!("ACTIVE"))
    );
    let no_filter = json!({"path": "projections/arcade", "projection": {}, "updateMask": "filter"});
    let failure = server
        .editor()
        .call("UpdateProjection", no_filter)
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD");

    let in_it = json!({"parent": "packs/-", "filter": "in_projection(\"projections/arcade\")"});
    assert_eq!(server.list("ListSongs", in_it).await.len(), 2);
    let stats = json!({"path": "projections/arcade/stats"});
    let stats = server
        .member()
        .call("GetProjectionStats", stats)
        .await
        .unwrap();
    assert_eq!(
        stats["levels"],
        json!([
            {"stepsType": "DANCE_SINGLE", "level": 7, "songCount": 1},
            {"stepsType": "DANCE_SINGLE", "level": 9, "songCount": 1},
        ])
    );
    assert_eq!(
        (&stats["packCount"], &stats["lengthSeconds"]),
        (&json!(1), &json!(2))
    );

    let path = json!({"path": "projections/arcade"});
    server
        .admin()
        .call("DeleteProjection", path.clone())
        .await
        .unwrap();
    server
        .until(async || {
            server
                .member()
                .call("GetProjection", path.clone())
                .await
                .is_err()
        })
        .await;
    assert!(!server.arcade().exists());
    assert!(!server.folder().join("projections/.grooverr").exists());
    assert_eq!(songs_in(&server.packs()).len(), 2);
}

#[tokio::test]
async fn a_disk_without_links_gets_copies() {
    // Another disk, if this computer has one here.
    let Ok(other) = tempfile::tempdir_in("/dev/shm") else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let mut config = config(folder.path());
    config.packs_dir = other.path().join("packs");
    TestSong::new("Song").write(&config.packs_dir.join("Pack"));
    let packs = config.packs_dir.clone();
    let server = TestServer::with(start(config).await.unwrap(), folder).await;
    server.refresh().await;
    server.project(json!({"filter": "true"})).await;
    assert_eq!(tree(&server.arcade()), tree(&packs));
    let copy = || fs::metadata(server.arcade().join("Pack/Song/song.wav")).unwrap();
    let before = copy().ino();
    let path = json!({"path": "projections/arcade"});
    server
        .member()
        .call("RefreshProjection", path)
        .await
        .unwrap();
    server.settled().await;
    assert_eq!(copy().ino(), before, "it is not copied again");
}
