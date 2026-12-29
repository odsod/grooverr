//! What is in the libraries.

use std::{collections::BTreeSet, fs, os::unix::fs::PermissionsExt};

use grooverr::library::refresh;
use serde_json::{Value as Json, json};

use crate::support::{TestServer, songs::TestSong};

#[tokio::test]
async fn catalog_ac5_same_songs_as_deadsync() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Test Pack");
    TestSong::new("Plain").write(&pack);
    let many = TestSong {
        charts: vec![
            ("dance-single", "Beginner", 1, "1000\n0000\n0000\n0000"),
            ("dance-single", "Challenge", 12, "1100\nM000\n0010\n0001"),
            (
                "dance-double",
                "Hard",
                9,
                "10000000\n01000000\n00000010\n00000001",
            ),
        ],
        ..TestSong::new("Many Charts")
    };
    many.write(&pack);
    server.refresh().await;

    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let mut ours = BTreeSet::new();
    for song in &songs {
        let filter = format!("in_song(\"{}\")", song["path"].as_str().unwrap());
        for chart in server.list("ListCharts", json!({"filter": filter})).await {
            ours.insert((
                text(song, "displayName"),
                text(&chart, "path").replace("charts/", ""),
                chart["steps"][0]["level"].as_u64().unwrap(),
            ));
        }
    }

    let cache = tempfile::tempdir().unwrap();
    let judged = deadsync_judge::load(&server.packs(), cache.path()).unwrap();
    let theirs = judged[0].songs.iter().flat_map(|song| {
        let charts = song.charts.iter();
        charts.map(|chart| (song.title.clone(), chart.hash.clone(), chart.level.into()))
    });
    assert_eq!(ours, theirs.collect());
    assert_eq!(ours.len(), 4);
}

#[tokio::test]
async fn catalog_ac15_copied_pack_shows() {
    let server = TestServer::start().await;
    TestSong::new("Later").write(&server.packs().join("Copied"));
    // Nobody asks for it: the server sees it by itself.
    server
        .until(async || !server.list("ListPacks", json!({})).await.is_empty())
        .await;
    let packs = server.list("ListPacks", json!({})).await;
    assert_eq!(packs[0]["folderName"], "Copied");
}

#[tokio::test]
async fn a_changed_song_is_read_again_and_a_deleted_one_goes() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Stays").write(&pack);
    TestSong::new("Goes").write(&pack);
    server.refresh().await;
    let simfile = pack.join("Stays/song.sm");
    let changed = fs::read_to_string(&simfile).unwrap();
    fs::write(&simfile, changed.replace("Tester", "Somebody Else")).unwrap();
    fs::remove_dir_all(pack.join("Goes")).unwrap();
    server.refresh().await;

    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0]["artist"], "Somebody Else");
    // The chart was first in the song that is gone.
    let charts = server.list("ListCharts", json!({})).await;
    assert_eq!(charts.len(), 1);
    assert_eq!(charts[0]["displayName"], "Stays");
}

#[tokio::test]
async fn copies_are_one_song_in_a_list() {
    let server = TestServer::start().await;
    for pack in ["First", "Second"] {
        TestSong::new("Same").write(&server.packs().join(pack));
    }
    let other = TestSong {
        charts: vec![("dance-single", "Hard", 7, "0001\n0010\n0100\n1000")],
        ..TestSong::new("Other")
    };
    other.write(&server.packs().join("First"));
    // Without an arrow, all have the same hash, and are still not copies.
    for title in ["Empty", "Also Empty"] {
        let empty = TestSong {
            charts: vec![("dance-single", "Hard", 1, "0000\n0000\n0000\n0000")],
            ..TestSong::new(title)
        };
        empty.write(&server.packs().join("First"));
    }
    server.refresh().await;

    let all = json!({"parent": "packs/-"});
    let answer = server.member().call("ListSongs", all).await.unwrap();
    assert_eq!(answer["totalSize"], 4);
    let copies =
        json!({"parent": "packs/-", "include_copies": true, "filter": "display_name == \"Same\""});
    let copies = server.list("ListSongs", copies).await;
    assert_eq!(copies.len(), 2);
    assert_eq!(copies[0]["copySongs"], json!([copies[1]["path"]]));
    // What is shown fits the filter itself, also if another copy comes first.
    let second = json!({"parent": "packs/-", "filter": "pack_display_name == \"Second\""});
    let second = server.list("ListSongs", second).await;
    assert_eq!(second[0]["packDisplayName"], "Second");
}

#[tokio::test]
async fn a_library_that_is_gone_keeps_its_songs() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    let away = server.packs().with_file_name("away");
    fs::rename(server.packs(), &away).unwrap();
    server.refresh().await;
    let failed = |library: Json| {
        assert_eq!(library["state"], "FAILED", "{library}");
        assert_eq!(library["problems"][0]["reason"], "STORAGE_FAILED");
    };
    failed(server.libraries().await.remove(0));
    // A disk that is not mounted is an empty folder.
    fs::create_dir(server.packs()).unwrap();
    server.refresh().await;
    failed(server.libraries().await.remove(0));
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);

    fs::remove_dir(server.packs()).unwrap();
    fs::rename(&away, server.packs()).unwrap();
    server.refresh().await;
    let library = server.libraries().await.remove(0);
    assert_eq!(library["state"], "ACTIVE", "{library}");
    assert_eq!(library["songCount"], 1);
    assert_eq!(library["supportsHardlinks"], true);
    assert_eq!(library.get("problems"), None);
}

#[tokio::test]
async fn a_hidden_grooverr_folder_is_not_in_the_catalog() {
    let server = TestServer::start().await;
    TestSong::new("Hidden").write(&server.packs().join("._grooverr/Temp"));
    server.refresh().await;
    let library = server.libraries().await.remove(0);
    assert_eq!(library["packCount"], 0, "{library}");
    assert_eq!(library["songCount"], 0, "{library}");
    assert_eq!(library.get("problems"), None, "{library}");
    assert_eq!(
        server.list("ListPacks", json!({})).await,
        Vec::<Json>::new()
    );
    assert_eq!(
        server.list("ListSongs", json!({"parent": "packs/-"})).await,
        Vec::<Json>::new()
    );
}

#[tokio::test]
async fn a_song_that_cannot_be_read_says_why() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Good").write(&pack);
    for (folder, file, content) in [
        ("Broken", "song.sm", "this is no simfile"),
        ("Old", "song.dwi", "#TITLE:Old;"),
    ] {
        fs::create_dir_all(pack.join(folder)).unwrap();
        fs::write(pack.join(folder).join(file), content).unwrap();
    }
    server.refresh().await;
    let bad = json!({"parent": "packs/-", "filter": "problems.exists(p, p.reason == \"INVALID_FILE\")", "include_copies": true});
    let bad = server.list("ListSongs", bad).await;
    let folders = bad.iter().map(|song| text(song, "folderName"));
    assert_eq!(
        folders.collect::<BTreeSet<_>>(),
        ["Broken", "Old"].map(ToOwned::to_owned).into()
    );
}

#[tokio::test]
async fn a_library_can_come_and_go() {
    let server = TestServer::start().await;
    let folder = server.packs().with_file_name("more");
    TestSong::new("Song").write(&folder.join("Pack"));
    let create = |folder: &std::path::Path| json!({"library": {"folder": folder}});
    let admin = server.admin();
    let library = admin.call("CreateLibrary", create(&folder)).await.unwrap();
    assert_eq!(library["state"], "CREATING");
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);

    let again = admin.call("CreateLibrary", create(&folder)).await;
    assert_eq!(again.unwrap_err().reason, "ALREADY_EXISTS");
    let inside = admin
        .call("CreateLibrary", create(&folder.join("Pack")))
        .await;
    assert_eq!(inside.unwrap_err().reason, "INVALID_FIELD");
    let missing = admin
        .call("CreateLibrary", create(&folder.join("no")))
        .await;
    assert_eq!(missing.unwrap_err().reason, "INVALID_FIELD");

    let path = json!({"path": library["path"]});
    admin.call("DeleteLibrary", path).await.unwrap();
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs, Vec::<Json>::new());
    assert!(folder.join("Pack/Song/song.sm").exists());
}

fn text(json: &Json, field: &str) -> String {
    json[field].as_str().unwrap_or_default().to_owned()
}

#[tokio::test]
async fn a_library_can_be_read_only() {
    let server = TestServer::start().await;
    let folder = server.folder().join("originals");
    TestSong::new("Song").write(&folder.join("Pack"));
    let folders = [
        folder.join("Pack/Song"),
        folder.join("Pack"),
        folder.clone(),
    ];
    let set_mode = |mode| {
        for folder in &folders {
            fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    set_mode(0o555);
    let library = json!({"library": {"folder": folder}});
    let library = server.admin().call("CreateLibrary", library).await.unwrap();
    server.refresh().await;
    let mut libraries = server.libraries().await.into_iter();
    let library = libraries.find(|other| other["path"] == library["path"]);
    let library = library.unwrap();
    set_mode(0o755);
    assert_eq!(library["state"], "ACTIVE", "{library}");
    assert_eq!(library["writable"], false);
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);
}

#[tokio::test]
async fn a_stop_in_a_refresh_loses_nothing() {
    const SONGS: usize = 1200;
    let server = TestServer::start().await;
    for number in 0..SONGS {
        // Each has other steps, so none is a copy.
        let arrows = (0..6).map(|place| match number >> (2 * place) & 3 {
            0 => "1000\n",
            1 => "0100\n",
            2 => "0010\n",
            _ => "0001\n",
        });
        let arrows = arrows.collect::<String>() + "0000\n0000";
        let song = format!(
            "#TITLE:{number};\n#BPMS:0=120;\n#NOTES:\ndance-single:\n:\nHard:\n7:\n:\n{arrows}\n;\n"
        );
        let folder = server.packs().join("Pack").join(number.to_string());
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("song.sm"), song).unwrap();
    }
    server
        .until(async || {
            !server
                .list("ListSongs", json!({"parent": "packs/-"}))
                .await
                .is_empty()
        })
        .await;
    let member = server.member().clone();
    let (running, _folder) = server.restart().await;
    refresh::run(&running.app).await.unwrap();
    let all = json!({"parent": "packs/-"});
    let songs = member.at(&running).call("ListSongs", all).await.unwrap();
    assert_eq!(songs["totalSize"], SONGS);
    running.stop().await.unwrap();
}

#[tokio::test]
async fn a_simfile_names_no_file_outside_of_the_library() {
    let server = TestServer::start().await;
    let folder = server.packs().join("Pack/Song");
    fs::create_dir_all(&folder).unwrap();
    let secret = server.folder().join("secret.png");
    for image in [&secret, &server.packs().join("Pack/banner.png")] {
        fs::write(image, "").unwrap();
    }
    let simfile = format!(
        "#TITLE:Song;\n#BANNER:../banner.png;\n#BACKGROUND:{};\n#JACKET:../../../secret.png;\n#BPMS:0=120;\n\
         #NOTES:\ndance-single:\n:\nHard:\n7:\n:\n1000\n0000\n0000\n0000\n;\n",
        secret.display()
    );
    fs::write(folder.join("song.sm"), simfile).unwrap();
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let url = format!("/media/{}/banner", text(&songs[0], "path"));
    assert_eq!(songs[0]["bannerUrl"], url);
    assert_eq!(songs[0].get("backgroundUrl"), None);
    assert_eq!(songs[0].get("jacketUrl"), None);
}

/// Nothing reads courses yet, so the rows are written here.
#[tokio::test]
async fn a_course_can_name_a_song_without_its_pack() {
    let server = TestServer::start().await;
    for pack in ["First", "Second"] {
        TestSong::new("Same").write(&server.packs().join(pack));
    }
    server.refresh().await;
    let folder = server.folder().join("courses");
    fs::create_dir_all(&folder).unwrap();
    for (course, song) in [("Any", "same"), ("One", "First/Same")] {
        let text = format!("#COURSE:{course};\n#SONG:{song}:Hard:;\n");
        fs::write(folder.join(format!("{course}.crs")), text).unwrap();
    }
    server.read_small_folders().await;
    let courses = server.list("ListCourses", json!({})).await;
    for (name, expected) in [("Any", 2), ("One", 1)] {
        let course = courses.iter().find(|course| course["displayName"] == name);
        let filter = format!("in_course({})", course.unwrap()["path"]);
        let songs = json!({"parent": "packs/-", "include_copies": true, "filter": filter});
        assert_eq!(server.list("ListSongs", songs).await.len(), expected);
        let charts = json!({"filter": filter});
        assert_eq!(server.list("ListCharts", charts).await.len(), 1);
    }
}

/// Hands tell a chart for a keyboard from one for feet, in charts, in songs and so in projections.
#[tokio::test]
async fn songs_are_found_by_the_numbers_of_a_chart() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    // A jump, four at once, two while one is held, and a single arrow.
    let hands = "1001\n0000\n1111\n0000\n2000\n0110\n3000\n0001";
    TestSong::new("Hands")
        .with_charts(vec![("dance-single", "Hard", 9, hands)])
        .write(&pack);
    TestSong::new("Feet")
        .with_charts(vec![("dance-single", "Hard", 9, "1000\n0100\n0010\n1001")])
        .write(&pack);
    server.refresh().await;

    let charts = server
        .list("ListCharts", json!({"filter": "stats.hand_share > 0.1"}))
        .await;
    assert_eq!(charts.len(), 1);
    let stats = &charts[0]["stats"];
    let counts = ["stepCount", "jumpCount", "handCount"].map(|name| stats[name].clone());
    assert_eq!(counts, [5, 3, 2]);
    assert_eq!(
        (&stats["handShare"], &stats["jumpShare"]),
        (&json!(0.4), &json!(0.6))
    );

    let filter = "steps.exists(s, s.level == 9 && s.stats.hand_share <= 0.1)";
    let songs = server
        .list("ListSongs", json!({"parent": "packs/-", "filter": filter}))
        .await;
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0]["displayName"], "Feet");
}

/// The game takes the pack without them, so this is no problem of the disk or of the whole server.
#[tokio::test]
async fn songs_too_deep_in_a_pack_are_a_problem_of_the_pack() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    TestSong::new("Deep").write(&pack.join("More Songs"));
    server.refresh().await;

    let found = server.list("ListPacks", json!({})).await.remove(0);
    assert_eq!(found["songCount"], 1);
    assert_eq!(found["problems"][0]["reason"], "SONGS_IGNORED", "{found}");
    assert_eq!(found["problems"][0]["folder"], pack.to_str().unwrap());
    let issues = server.list("ListHealthIssues", json!({})).await;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0]["resource"], found["path"]);

    let delete = json!({"path": found["path"], "force": true});
    server.admin().call("DeletePack", delete).await.unwrap();
    assert!(!pack.exists());
}
