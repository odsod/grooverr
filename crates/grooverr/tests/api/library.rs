//! What is in the library.

use std::{collections::BTreeSet, fs, os::unix::fs::PermissionsExt};

use grooverr::{library::refresh, server::work::Progress};
use grooverr_proto::v1::{Library, Pack};
use serde_json::{Value as Json, json};

use crate::support::{TestServer, assert_fits_rules, songs::TestSong};

#[tokio::test]
async fn library_ac5_same_songs_as_deadsync() {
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
async fn library_ac11_copied_pack_shows() {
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
    failed(server.library().await);
    // A disk that is not mounted is an empty directory.
    fs::create_dir(server.packs()).unwrap();
    server.refresh().await;
    failed(server.library().await);
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    assert_eq!(songs.len(), 1);

    fs::remove_dir(server.packs()).unwrap();
    fs::rename(&away, server.packs()).unwrap();
    server.refresh().await;
    let library = server.library().await;
    assert_eq!(library["state"], "ACTIVE", "{library}");
    assert_eq!(library["songCount"], 1);
    assert_eq!(library.get("problems"), None);
}

#[tokio::test]
async fn a_hidden_grooverr_folder_is_not_in_the_library() {
    let server = TestServer::start().await;
    TestSong::new("Hidden").write(&server.packs().join("._grooverr/Temp"));
    server.refresh().await;
    let library = server.library().await;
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

/// DeadSync makes no pack of it. It is there, so a person can convert it.
#[tokio::test]
async fn a_pack_with_only_old_simfiles_is_listed() {
    let server = TestServer::start().await;
    TestSong::new("Good").write(&server.packs().join("Pack"));
    for folder in ["Old Pack", "Series/Old Pack 2"] {
        let folder = server.packs().join(folder);
        fs::create_dir_all(folder.join("Song")).unwrap();
        fs::write(folder.join("Song/song.dwi"), "#TITLE:Old;").unwrap();
    }
    let ini = "[Group]\nVersion=1\nDisplayTitle=Older\nSeries=Mix\nYear=2001\nSyncOffset=itg\n";
    fs::write(server.packs().join("Old Pack/Pack.ini"), ini).unwrap();
    server.refresh().await;
    let packs = server
        .list("ListPacks", json!({"order_by": "display_name"}))
        .await;
    let shown = packs.iter().map(|pack| {
        let text = |field: &str| pack[field].as_str().unwrap_or_default().to_owned();
        [text("displayName"), text("seriesDisplayName"), text("sync")]
    });
    assert_eq!(
        shown.collect::<Vec<_>>(),
        [
            ["Old Pack 2", "Series", "SYNC_UNKNOWN"],
            ["Older", "Mix", "ITG_SYNC"],
            ["Pack", "", "SYNC_UNKNOWN"],
        ]
    );
    assert_eq!(packs[1]["year"], 2001);
    let songs = server
        .list("ListSongs", json!({"parent": packs[0]["path"]}))
        .await;
    let message = text(&songs[0]["problems"][0], "message");
    assert!(message.contains("it has no tempo"), "{message}");
    assert_eq!(
        server.list("ListHealthIssues", json!({})).await,
        Vec::<Json>::new()
    );
}

#[tokio::test]
async fn charts_can_be_sorted_by_notes_and_bpm() {
    let server = TestServer::start().await;
    for (name, bpm) in [("Slow", "90"), ("Fast", "180"), ("Middle", "120")] {
        TestSong::new(name).write(&server.packs().join("Pack"));
        let file = server.packs().join("Pack").join(name).join("song.sm");
        let simfile = fs::read_to_string(&file).unwrap();
        let start = simfile.find("#BPMS:").unwrap();
        let end = start + simfile[start..].find(';').unwrap();
        let changed = format!("{}#BPMS:0.000={bpm}{}", &simfile[..start], &simfile[end..]);
        fs::write(file, changed).unwrap();
    }
    server.refresh().await;
    for (order, field) in [
        ("min_bpm", "minBpm"),
        ("-max_bpm", "maxBpm"),
        ("-stats.peak_notes_per_second", "peakNotesPerSecond"),
        ("-stats.mean_notes_per_second", "meanNotesPerSecond"),
    ] {
        let charts = server.list("ListCharts", json!({"orderBy": order})).await;
        let values = charts.iter().map(|chart| {
            let value = chart.get(field).unwrap_or(&chart["stats"][field]);
            value.as_f64().unwrap()
        });
        let mut values = values.collect::<Vec<_>>();
        assert!(values.first() != values.last(), "{order}: {values:?}");
        if order.starts_with('-') {
            values.reverse();
        }
        assert!(values.is_sorted(), "{order}: {values:?}");
    }
}

fn text(json: &Json, field: &str) -> String {
    json[field].as_str().unwrap_or_default().to_owned()
}

#[tokio::test]
async fn the_library_can_be_read_only() {
    let server = TestServer::start().await;
    let directory = server.packs();
    TestSong::new("Song").write(&directory.join("Pack"));
    let folders = [
        directory.join("Pack/Song"),
        directory.join("Pack"),
        directory.clone(),
    ];
    let set_mode = |mode| {
        for folder in &folders {
            fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    set_mode(0o555);
    server.refresh().await;
    let library = server.library().await;
    set_mode(0o755);
    assert_eq!(library["path"], "library");
    assert_eq!(library["directory"], json!(directory));
    assert_eq!(library["state"], "ACTIVE", "{library}");
    assert_eq!(library["writable"], false);
    assert_eq!(library["songCount"], 1);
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
    refresh::run(&running.app, &Progress::default())
        .await
        .unwrap();
    let all = json!({"parent": "packs/-"});
    let songs = member.at(&running).call("ListSongs", all).await.unwrap();
    assert_eq!(songs["totalSize"], SONGS);
    running.stop().await.unwrap();
}

#[tokio::test]
async fn a_simfile_names_no_file_outside_of_its_folder() {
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

/// Hands tell a chart for a keyboard from one for feet, in charts and in songs.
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
    assert_eq!(found["problems"][0]["directory"], pack.to_str().unwrap());
    assert_fits_rules::<Pack>(&found);
    let issues = server.list("ListHealthIssues", json!({})).await;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0]["resource"], found["path"]);

    // A correction reads only this pack again.
    let update = json!({"path": found["path"], "pack": {"year": 2004}});
    let updated = server.editor().call("UpdatePack", update).await.unwrap();
    assert_eq!(updated["problems"], found["problems"]);

    let delete = json!({"path": found["path"], "force": true});
    server.admin().call("DeletePack", delete).await.unwrap();
    assert!(!pack.exists());
}

#[tokio::test]
async fn a_pack_counts_its_songs_for_each_steps_type() {
    let server = TestServer::start().await;
    let single = ("dance-single", "Hard", 7, "1000\n0100\n0010\n0001");
    let easy = ("dance-single", "Easy", 3, "0001\n0010\n0100\n1000");
    let double = (
        "dance-double",
        "Hard",
        8,
        "10000000\n01000000\n00100000\n00010000",
    );
    let pack = server.packs().join("Both");
    TestSong::new("One")
        .with_charts(vec![single, easy, double])
        .write(&pack);
    TestSong::new("Two").with_charts(vec![easy]).write(&pack);
    server.refresh().await;
    let packs = server.list("ListPacks", json!({"view": "FULL"})).await;
    let counts = json!([
        {"stepsType": "DANCE_SINGLE", "songCount": 2},
        {"stepsType": "DANCE_DOUBLE", "songCount": 1}
    ]);
    assert_eq!(packs[0]["stepsTypeCounts"], counts);
    for (least, found) in [(1, 1), (2, 0)] {
        let filter = format!(
            r#"steps_type_counts.exists(c, c.steps_type == "DANCE_DOUBLE" && c.song_count >= {least})"#
        );
        let packs = server.list("ListPacks", json!({"filter": filter})).await;
        assert_eq!(packs.len(), found, "{filter}");
    }
}

#[tokio::test]
async fn pack_levels_count_its_charts() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Many")
        .with_charts(vec![
            ("dance-single", "Beginner", 1, "1000\n0000\n0000\n0000"),
            ("dance-single", "Hard", 7, "1100\nM000\n0010\n0001"),
            (
                "dance-double",
                "Hard",
                9,
                "10000000\n01000000\n00000010\n00000001",
            ),
        ])
        .write(&pack);
    server.refresh().await;
    let packs = server.list("ListPacks", json!({"view": "FULL"})).await;
    assert_eq!(
        packs[0]["levels"],
        json!([
            {"stepsType": "DANCE_SINGLE", "level": 1, "chartCount": 1},
            {"stepsType": "DANCE_SINGLE", "level": 7, "chartCount": 1},
            {"stepsType": "DANCE_DOUBLE", "level": 9, "chartCount": 1}
        ]),
        "{}",
        packs[0]
    );
    let got = server
        .member()
        .call("GetPack", json!({"path": packs[0]["path"]}))
        .await
        .unwrap();
    assert_eq!(got["levels"], packs[0]["levels"]);
}

/// The problem of the library, which is also the only health issue.
async fn problem_with(places: &[&str]) -> Option<String> {
    let server = TestServer::start().await;
    for (place, title) in places.iter().zip(["One", "Two", "Three"]) {
        TestSong::new(title).write(&server.packs().join(place));
    }
    server.refresh().await;
    let library = server.library().await;
    assert_eq!(library["state"], "ACTIVE", "{library}");
    assert_fits_rules::<Library>(&library);
    let issues = server.list("ListHealthIssues", json!({})).await;
    let Some(problem) = library["problems"].get(0) else {
        assert!(issues.is_empty(), "{issues:?}");
        return None;
    };
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0]["resource"], "library");
    assert_eq!(&issues[0]["problem"], problem);
    assert_eq!(problem["reason"], "WRONG_DIRECTORY");
    assert_eq!(problem["directory"], server.packs().to_str().unwrap());
    let packs = server.packs().display().to_string();
    Some(
        problem["message"]
            .as_str()
            .unwrap()
            .replace(&packs, "PACKS"),
    )
}

#[tokio::test]
async fn existing_library_ac10_a_folder_that_is_too_high_names_the_inner_one() {
    for (places, inner) in [
        (&["Songs/A", "Songs/B"][..], "`PACKS/Songs`"),
        (&["Game/Songs/A", "Game/Songs/B"], "`PACKS/Game/Songs`"),
        (&["Game/A/Early", "Game/B/Late"], "`PACKS/Game`"),
    ] {
        let message = problem_with(places).await.expect("a problem");
        assert!(message.contains("too high"), "{message}");
        assert!(message.contains(inner), "{message}");
    }
}

#[tokio::test]
async fn existing_library_ac10_a_folder_that_is_one_pack_or_song_names_the_one_above() {
    let message = problem_with(&["", ""]).await.expect("a problem");
    assert!(message.contains("too low"), "{message}");
    assert!(message.contains("the folder above it"), "{message}");
    // The folder of the song is the packs folder itself.
    let server = TestServer::start().await;
    TestSong::new("packs").write(server.packs().parent().unwrap());
    server.refresh().await;
    let library = server.library().await;
    let message = library["problems"][0]["message"]
        .as_str()
        .expect("a problem");
    assert!(message.contains("it is one song"), "{message}");
}

#[tokio::test]
async fn existing_library_ac10_a_normal_and_an_empty_library_have_no_problem() {
    for places in [
        &[][..],
        &["A"],
        &["A", "B"],
        // A series, also if it is the only one, and a pack with the name.
        &["ITL/A", "ITL/B"],
        &["Songs"],
        &["Songs/A", "B"],
        // Ours, which the game skips.
        &["._grooverr/A"],
    ] {
        assert_eq!(problem_with(places).await, None, "{places:?}");
    }
}

#[tokio::test]
async fn existing_library_ac10_the_problem_is_gone_when_the_folder_is_right() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs());
    server.refresh().await;
    assert_eq!(
        server.library().await["problems"][0]["reason"],
        "WRONG_DIRECTORY"
    );
    let pack = server.packs().join("Pack");
    fs::create_dir(&pack).unwrap();
    fs::rename(server.packs().join("Song"), pack.join("Song")).unwrap();
    server.refresh().await;
    let library = server.library().await;
    assert_eq!(library.get("problems"), None, "{library}");
    assert_eq!(library["songCount"], 1);
}

#[tokio::test]
async fn library_ac67_a_pack_says_how_much_space_its_files_take() {
    let server = TestServer::start().await;
    for (name, extra) in [("Small", 1_000), ("Large", 50_000)] {
        let pack = server.packs().join(name);
        TestSong::new(name).write(&pack);
        // Also what the game does not use counts, because it goes with the pack.
        fs::create_dir(pack.join("notes")).unwrap();
        fs::write(pack.join("notes/extra.bin"), vec![0; extra]).unwrap();
    }
    server.refresh().await;
    let sizes = async || {
        let packs = json!({"order_by": "-size_bytes"});
        let packs = server.list("ListPacks", packs).await;
        packs
            .iter()
            .map(|pack| (text(pack, "displayName"), size(pack)))
            .collect::<Vec<_>>()
    };
    let on_disk = |name: &str| {
        let files = walkdir(&server.packs().join(name));
        files
            .iter()
            .map(|file| fs::metadata(file).unwrap().len())
            .sum::<u64>()
    };
    let before = sizes().await;
    let expected = ["Large", "Small"].map(|name| (name.to_owned(), on_disk(name)));
    assert_eq!(before, expected);
    let library = server.call("GetLibrary", json!({"path": "library"})).await;
    assert_eq!(size(&library), before[0].1 + before[1].1);
    let large = json!({"filter": "size_bytes > 50000"});
    assert_eq!(server.list("ListPacks", large).await.len(), 1);

    // The original that Grooverr keeps is in it, at once.
    let small = server
        .list("ListPacks", json!({"filter": "display_name == \"Small\""}))
        .await;
    let change = json!({"path": small[0]["path"], "pack": {"year": 2019}});
    server.editor().call("UpdatePack", change).await.unwrap();
    let after = sizes().await;
    assert!(after[1].1 > before[1].1);
    assert_eq!(after[1].1, on_disk("Small"));
}

/// An `int64` is a text in JSON.
fn size(json: &Json) -> u64 {
    json["sizeBytes"].as_str().unwrap().parse().unwrap()
}

/// All files in a folder, at any depth.
fn walkdir(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let entries = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path());
    entries
        .flat_map(|path| {
            if path.is_dir() {
                walkdir(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}
