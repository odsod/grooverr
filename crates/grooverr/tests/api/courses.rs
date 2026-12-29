//! Courses, and their files.

use std::{fs, path::PathBuf};

use serde_json::json;

use crate::{
    players::write_later,
    support::{TestServer, songs::TestSong},
};

fn courses(server: &TestServer) -> PathBuf {
    let folder = server.folder().join("courses");
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[tokio::test]
async fn course_reads_deadsync_file() {
    let server = TestServer::start().await;
    TestSong::new("First").write(&server.packs().join("Pack"));
    server.refresh().await;
    let song = server
        .list("ListSongs", json!({"parent": "packs/-"}))
        .await
        .remove(0)["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let folder = courses(&server).join("Nested");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("cover.png"), b"png").unwrap();
    fs::write(folder.join("bg.png"), b"png").unwrap();
    fs::write(
        folder.join("Weekend.crs"),
        "#COURSE:Weekend;\r\n#COURSETRANSLIT:Weekend Latin;\r\n#SCRIPTER:Someone;\r\n\
         #DESCRIPTION:A course;\r\n#LIVES:4;\r\n#REPEAT:YES;\r\n\
         #METER:Hard:8;\r\n#METER:Challenge:10;\r\n#BANNER:cover.png;\r\n#BACKGROUND:bg.png;\r\n\
         #SONG:Pack/First:Hard:1.5x,showcourse;\r\n#SONG:Gone/Song:Medium:nodifficult;\r\n\
         #SONG:*:8..10:showcourse,award2;\r\n\
         #SONGSELECT:GROUP=Pack:METER=7-9:MODS=2x,reverse:GAINLIVES=2:GAINSECONDS=15;\r\n",
    )
    .unwrap();
    let outside = server.folder().join("outside.png");
    fs::write(&outside, b"png").unwrap();
    fs::write(
        folder.join("Out.crs"),
        format!(
            "#COURSE:Out;\n#BANNER:../../outside.png;\n#BACKGROUND:{};\n#SONG:Pack/First:Hard:;\n",
            outside.display()
        ),
    )
    .unwrap();
    server.read_small_folders().await;

    let listed = server.list("ListCourses", json!({})).await;
    assert_eq!(listed.len(), 2);
    let out = listed.iter().find(|c| c["displayName"] == "Out").unwrap();
    assert_eq!(out.get("bannerUrl"), None, "{out}");
    assert_eq!(out.get("backgroundUrl"), None, "{out}");
    let course = listed
        .iter()
        .find(|c| c["displayName"] == "Weekend")
        .unwrap();
    let path = course["path"].as_str().unwrap();
    assert!(path.starts_with("courses/weekend-"), "{path}");
    assert_eq!(course["displayName"], "Weekend");
    assert_eq!(course["translitTitle"], "Weekend Latin");
    assert_eq!(course["scripter"], "Someone");
    assert_eq!(course["description"], "A course");
    assert_eq!(course["lifeCount"], 4);
    assert_eq!(course["endless"], true);
    assert_eq!(course["etag"].as_str().unwrap().len(), 16);
    assert_eq!(
        course["levels"],
        json!([
            {"difficulty": "HARD", "level": 8},
            {"difficulty": "CHALLENGE", "level": 10}
        ])
    );
    assert_eq!(course["bannerUrl"], format!("/media/{path}/banner"));
    assert_eq!(course["backgroundUrl"], format!("/media/{path}/background"));
    let entries = course["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[0]["song"], song);
    assert_eq!(entries[0]["displayName"], "First");
    assert_eq!(entries[0]["difficulty"], "HARD");
    assert_eq!(entries[0]["modifiers"], "1.5x,showcourse");
    assert_eq!(entries[1]["unresolvedSong"], "Gone/Song");
    assert_eq!(entries[1]["difficulty"], "MEDIUM");
    assert_eq!(entries[1]["modifiers"], "nodifficult");
    assert_eq!(entries[2]["rule"], "*");
    assert_eq!(entries[2]["minLevel"], 8);
    assert_eq!(entries[2]["maxLevel"], 10);
    assert_eq!(entries[2]["modifiers"], "showcourse,award2");
    assert_eq!(entries[3]["rule"], "GROUP=Pack:METER=7-9");
    assert_eq!(entries[3]["modifiers"], "2x,reverse");
    assert_eq!(entries[3]["gainLifeCount"], 2);
    assert_eq!(entries[3]["gainSeconds"].as_f64(), Some(15.0));

    let got = server
        .member()
        .call("GetCourse", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(&got, course);
}

#[tokio::test]
async fn course_invalid_file_has_problem() {
    let server = TestServer::start().await;
    let folder = courses(&server);
    fs::write(folder.join("Broken.crs"), "#SONG:Pack/First:Hard:;\n").unwrap();
    let many = format!(
        "#COURSE:Too Many;\n{}",
        "#SONG:Pack/First:Hard:;\n".repeat(2001)
    );
    fs::write(folder.join("TooMany.crs"), many).unwrap();
    server.read_small_folders().await;

    let listed = server.list("ListCourses", json!({})).await;
    assert_eq!(listed.len(), 2);
    for course in &listed {
        assert_eq!(course.get("displayName"), None, "{course}");
        let problem = &course["problems"][0];
        assert_eq!(problem["reason"], "INVALID_FILE", "{course}");
        let file = problem["file"].as_str().unwrap();
        assert!(file.starts_with(folder.to_str().unwrap()), "{file}");
    }
    let find = |name: &str| {
        listed
            .iter()
            .find(|course| {
                course["problems"][0]["file"]
                    .as_str()
                    .unwrap()
                    .ends_with(name)
            })
            .unwrap()
    };
    let broken = find("Broken.crs");
    let message = broken["problems"][0]["message"].as_str().unwrap();
    assert!(message.contains("Missing #COURSE tag"), "{message}");
    let too_many = find("TooMany.crs");
    let message = too_many["problems"][0]["message"].as_str().unwrap();
    assert!(message.contains("more than 2000 entries"), "{message}");
    let got = server
        .member()
        .call("GetCourse", json!({"path": broken["path"]}))
        .await
        .unwrap();
    assert_eq!(&got, broken);
    let before = fs::read(courses(&server).join("Broken.crs")).unwrap();
    let failure = server
        .editor()
        .call(
            "UpdateCourse",
            json!({
                "path": broken["path"],
                "course": {"etag": broken["etag"], "display_name": "Fixed"},
                "update_mask": "display_name"
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM");
    assert_eq!(
        fs::read(courses(&server).join("Broken.crs")).unwrap(),
        before
    );
}

#[tokio::test]
async fn course_missing_song_resolves_later() {
    let server = TestServer::start().await;
    let folder = courses(&server);
    fs::write(
        folder.join("Coming.crs"),
        "#COURSE:Coming;\n#SONG:Pack/Later:Hard:;\n#SONG:Later:Hard:;\n",
    )
    .unwrap();
    server.read_small_folders().await;

    let course = server.list("ListCourses", json!({})).await.remove(0);
    let path = course["path"].clone();
    assert_eq!(course["entries"][0]["unresolvedSong"], "Pack/Later");
    assert_eq!(course["entries"][1]["unresolvedSong"], "Later");
    assert_eq!(course["etag"].as_str().unwrap().len(), 16);
    let etag = course["etag"].clone();
    let on_course = json!({
        "parent": "packs/-",
        "include_copies": true,
        "filter": format!("in_course(\"{}\")", path.as_str().unwrap())
    });
    assert_eq!(server.list("ListSongs", on_course.clone()).await.len(), 0);

    TestSong::new("Later").write(&server.packs().join("Pack"));
    server.refresh().await;
    let song = server
        .list("ListSongs", json!({"parent": "packs/-"}))
        .await
        .remove(0)["path"]
        .clone();
    let got = server
        .member()
        .call("GetCourse", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(got["etag"], etag);
    for entry in &got["entries"].as_array().unwrap()[..2] {
        assert_eq!(entry["song"], song);
        assert_eq!(entry["displayName"], "Later");
    }
    assert_eq!(server.list("ListSongs", on_course).await.len(), 1);

    // A folder that is gone keeps its rows.
    let before = server
        .member()
        .call("GetCourse", json!({"path": path}))
        .await
        .unwrap();
    let away = server.folder().join("courses-away");
    fs::rename(&folder, &away).unwrap();
    server.read_small_folders().await;
    assert_eq!(
        server.list("ListCourses", json!({})).await,
        vec![before.clone()]
    );
    assert_eq!(
        server
            .member()
            .call("GetCourse", json!({"path": path}))
            .await
            .unwrap(),
        before
    );
    fs::rename(&away, &folder).unwrap();
    server.read_small_folders().await;
    assert_eq!(
        server
            .member()
            .call("GetCourse", json!({"path": path}))
            .await
            .unwrap(),
        before
    );
}

#[tokio::test]
async fn course_change_and_delete_reindex() {
    let server = TestServer::start().await;
    let file = courses(&server).join("Weekend.crs");
    fs::write(&file, "#COURSE:One;\n#SONG:Pack/First:Hard:;\n").unwrap();
    server.read_small_folders().await;

    let before = server.list("ListCourses", json!({})).await.remove(0);
    let path = before["path"].clone();
    assert_eq!(before["displayName"], "One");
    write_later(&file, "#COURSE:Two;\n#LIVES:3;\n#SONG:Pack/First:Hard:;\n");
    server.read_small_folders().await;
    let changed = server
        .member()
        .call("GetCourse", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(changed["path"], path);
    assert_eq!(changed["displayName"], "Two");
    assert_eq!(changed["lifeCount"], 3);
    assert_ne!(changed["etag"], before["etag"]);
    assert_ne!(changed["updateTime"], before["updateTime"]);

    fs::remove_file(&file).unwrap();
    server.read_small_folders().await;
    assert_eq!(server.list("ListCourses", json!({})).await.len(), 0);
    let failure = server
        .member()
        .call("GetCourse", json!({"path": path}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");
}

/// A server with the songs `First` and `Second` in the pack `Pack`, and their paths in that order.
async fn with_songs() -> (TestServer, Vec<String>) {
    let server = TestServer::start().await;
    for title in ["First", "Second"] {
        TestSong::new(title).write(&server.packs().join("Pack"));
    }
    server.refresh().await;
    let all = json!({"parent": "packs/-", "include_copies": true});
    let mut songs = server
        .list("ListSongs", all)
        .await
        .into_iter()
        .map(|song| {
            (
                song["displayName"].as_str().unwrap().to_owned(),
                song["path"].as_str().unwrap().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    songs.sort();
    (server, songs.into_iter().map(|(_, path)| path).collect())
}

fn find_bytes(haystack: &[u8], needle: &str) -> usize {
    haystack
        .windows(needle.len())
        .position(|window| window == needle.as_bytes())
        .unwrap_or_else(|| panic!("missing {needle}"))
}

fn assert_in_order(bytes: &[u8], parts: &[&str]) {
    let positions = parts
        .iter()
        .map(|part| find_bytes(bytes, part))
        .collect::<Vec<_>>();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{positions:?}"
    );
}

fn field_names(failure: &crate::support::Failure) -> Vec<String> {
    failure.json["details"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|detail| {
            let violations = detail["debug"]["fieldViolations"].as_array()?;
            Some(
                violations
                    .iter()
                    .map(|violation| violation["field"].as_str().unwrap().to_owned())
                    .collect(),
            )
        })
        .unwrap_or_default()
}

fn replace_bytes(bytes: &mut Vec<u8>, from: &str, to: &str) {
    let at = find_bytes(bytes, from);
    bytes.splice(at..at + from.len(), to.bytes());
}

fn write_later_bytes(file: &std::path::Path, mut bytes: Vec<u8>, from: &str, to: &str) {
    replace_bytes(&mut bytes, from, to);
    let time = fs::metadata(file).unwrap().modified().unwrap();
    fs::write(file, bytes).unwrap();
    let handle = fs::File::options().write(true).open(file).unwrap();
    handle
        .set_modified(time + std::time::Duration::from_secs(1))
        .unwrap();
}

fn weekend_course(songs: &[String]) -> serde_json::Value {
    json!({"course": {
        "display_name": "Weekend",
        "translit_title": "Weekend Latin",
        "scripter": "Someone",
        "description": "A course",
        "levels": [{"difficulty": "HARD", "level": 8}, {"difficulty": "CHALLENGE", "level": 10}],
        "life_count": 4,
        "endless": true,
        "entries": [
            {"song": songs[0], "difficulty": "HARD", "modifiers": "1.5x,showcourse"},
            {"rule": "*", "min_level": 8, "max_level": 10, "modifiers": "showcourse,award2"},
            {"rule": "GROUP=Pack:METER=7-9:SORT=FewestPlays,2", "modifiers": "2x", "gain_life_count": 2, "gain_seconds": 15}
        ]
    }})
}

#[tokio::test]
async fn course_create_update_delete_use_deadsync() {
    let (server, songs) = with_songs().await;
    let editor = server.editor();
    let made = editor
        .call("CreateCourse", weekend_course(&songs))
        .await
        .unwrap();
    assert_eq!(made["displayName"], "Weekend");
    assert_eq!(made["etag"].as_str().unwrap().len(), 16);
    assert!(
        made["path"]
            .as_str()
            .unwrap()
            .starts_with("courses/weekend-")
    );
    assert_eq!(made["entries"][0]["song"], json!(songs[0]));
    assert_eq!(made["entries"][0]["displayName"], "First");
    assert_eq!(made["entries"][1]["rule"], "*");
    assert_eq!(made["entries"][2]["gainSeconds"].as_f64(), Some(15.0));
    let file = server.folder().join("courses/Weekend.crs");
    let judged = deadsync_judge::course(&file).unwrap();
    assert_eq!(judged.name, "Weekend");
    assert_eq!(judged.lives, 4);
    assert!(judged.repeat);
    assert_eq!(judged.meters, [None, None, None, Some(8), Some(10), None]);
    assert_eq!(judged.entries.len(), 3);
    assert_eq!(judged.entries[0].modifiers, "1.5x");
    assert_eq!(judged.entries[1].gain_lives, 2);
    assert_eq!(judged.entries[2].modifiers, "2x");
    assert_eq!(judged.entries[2].gain_lives, 2);
    assert_eq!(judged.entries[2].gain_seconds, 15.0);

    let updated = editor
        .call(
            "UpdateCourse",
            json!({
                "path": made["path"],
                "course": {
                    "etag": made["etag"],
                    "display_name": "Weekend Two",
                    "life_count": 3,
                    "entries": [
                        {"song": songs[1], "difficulty": "HARD"},
                        {"song": songs[0], "difficulty": "HARD", "modifiers": "1.5x,showcourse"},
                        {"rule": "GROUP=Pack:METER=7-9", "modifiers": "2x", "gain_life_count": 1, "gain_seconds": 10}
                    ]
                },
                "update_mask": "display_name,life_count,entries"
            }),
        )
        .await
        .unwrap();
    assert_eq!(updated["path"], made["path"]);
    assert_eq!(updated["displayName"], "Weekend Two");
    assert_eq!(updated["lifeCount"], 3);
    assert_eq!(updated["entries"][0]["displayName"], "Second");
    let judged = deadsync_judge::course(&file).unwrap();
    assert_eq!(judged.name, "Weekend Two");
    assert_eq!(judged.lives, 3);
    assert_eq!(judged.entries.len(), 3);
    assert!(format!("{:?}", judged.entries[0].song).contains("Second"));

    editor
        .call("DeleteCourse", json!({"path": made["path"]}))
        .await
        .unwrap();
    assert!(!file.exists());
    let gone = server
        .member()
        .call("GetCourse", json!({"path": made["path"]}))
        .await
        .unwrap_err();
    assert_eq!(gone.reason, "NOT_FOUND");
    assert_eq!(
        server
            .list(
                "ListSongs",
                json!({"parent": "packs/-", "include_copies": true})
            )
            .await
            .len(),
        2
    );
    server
        .member()
        .call("GetSong", json!({"path": songs[0]}))
        .await
        .unwrap();
}

#[tokio::test]
async fn course_update_keeps_what_it_does_not_change() {
    let (server, _) = with_songs().await;
    let file = courses(&server).join("Keep.crs");
    let before =
        b"#COURSE:Old;\r\n// keep this comment\r\n#UNKNOWN:\xff;\r\n#BANNER:cover.png;\r\n\
        #DESCRIPTION:escaped \\; text \\, here;\r\n\
        #MODS:TIME=0:MODS=2x;\r\n#SONG:Pack/First:Hard:1.5x,showcourse;\r\n\
        #MODS:TIME=5:MODS=reverse;\r\n#SONG:Pack/Second:Easy:nodifficult;\r\n\
        #SONGSELECT:LEVEL=9;\r\n";
    fs::write(&file, before).unwrap();
    server.read_small_folders().await;
    let course = server.list("ListCourses", json!({})).await.remove(0);
    let path = course["path"].clone();
    assert_eq!(course["description"], "escaped \\; text \\, here");
    assert_eq!(course["entries"].as_array().unwrap().len(), 3);

    let editor = server.editor();
    let updated = editor
        .call(
            "UpdateCourse",
            json!({
                "path": path,
                "course": {"etag": course["etag"], "display_name": "New"},
                "update_mask": "display_name"
            }),
        )
        .await
        .unwrap();
    assert_eq!(updated["displayName"], "New");
    let mut expected = before.to_vec();
    replace_bytes(&mut expected, "#COURSE:Old;", "#COURSE:New;");
    assert_eq!(fs::read(&file).unwrap(), expected);

    // A person changes the file, and grooverr has not seen it yet.
    write_later_bytes(
        &file,
        fs::read(&file).unwrap(),
        "#COURSE:New;",
        "#COURSE:Outside;",
    );
    let failure = editor
        .call(
            "UpdateCourse",
            json!({
                "path": path,
                "course": {"etag": updated["etag"], "display_name": "Mine"},
                "update_mask": "display_name"
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "ETAG_MISMATCH");
    let now = server
        .member()
        .call("GetCourse", json!({"path": path}))
        .await
        .unwrap();
    assert_eq!(now["displayName"], "Outside");
    assert_ne!(now["etag"], updated["etag"]);

    // The entries go in another order, and each keeps its `#MODS`.
    let mut entries = now["entries"].as_array().unwrap().clone();
    assert_eq!(entries.len(), 3);
    entries.reverse();
    let entries = entries
        .into_iter()
        .map(|mut entry| {
            entry.as_object_mut().unwrap().remove("displayName");
            entry
        })
        .collect::<Vec<_>>();
    editor
        .call(
            "UpdateCourse",
            json!({
                "path": path,
                "course": {"etag": now["etag"], "entries": entries},
                "update_mask": "entries"
            }),
        )
        .await
        .unwrap();
    let bytes = fs::read(&file).unwrap();
    assert!(
        bytes
            .windows(b"// keep this comment".len())
            .any(|w| w == b"// keep this comment")
    );
    assert!(
        bytes
            .windows(b"#UNKNOWN:\xff;".len())
            .any(|w| w == b"#UNKNOWN:\xff;")
    );
    assert_in_order(
        &bytes,
        &[
            "#SONGSELECT:LEVEL=9;",
            "#MODS:TIME=5:MODS=reverse;",
            "#SONG:Pack/Second:Easy:nodifficult;",
            "#MODS:TIME=0:MODS=2x;",
            "#SONG:Pack/First:Hard:1.5x,showcourse;",
        ],
    );
}

#[tokio::test]
async fn course_new_rules_and_entries_are_checked() {
    let (server, songs) = with_songs().await;
    let editor = server.editor();
    let failure = editor
        .call(
            "CreateCourse",
            json!({"course": {
                "display_name": "Bad",
                "levels": [{"difficulty": "HARD", "level": 8}, {"difficulty": "HARD", "level": 9}],
                "entries": [
                    {"rule": "GROUP=Pack:LEVEL=9", "difficulty": "HARD"},
                    {"song": songs[0]},
                    {"song": songs[0], "difficulty": "HARD", "gain_life_count": 2},
                    {"unresolved_song": "Gone/Song", "difficulty": "HARD"},
                    {"rule": "GROUP=Pack", "gain_seconds": 1.5}
                ]
            }}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD");
    let fields = field_names(&failure);
    for expected in [
        "levels[1].difficulty",
        "entries[0].rule",
        "entries[0].difficulty",
        "entries[1].difficulty",
        "entries[2].gain_life_count",
        "entries[3].unresolved_song",
        "entries[4].gain_seconds",
    ] {
        assert!(
            fields.iter().any(|field| field == expected),
            "{expected}: {fields:?}"
        );
    }
    assert_eq!(
        fs::read_dir(server.folder().join("courses")).map_or(0, std::iter::Iterator::count),
        0
    );

    let made = editor
        .call(
            "CreateCourse",
            json!({"course": {
                "display_name": "Good",
                "entries": [{"song": songs[0], "difficulty": "HARD"}]
            }}),
        )
        .await
        .unwrap();
    let file = server.folder().join("courses/Good.crs");
    let before = fs::read(&file).unwrap();
    let failure = editor
        .call(
            "UpdateCourse",
            json!({
                "path": made["path"],
                "course": {"etag": made["etag"], "entries": [{"rule": "LEVEL=9"}]},
                "update_mask": "entries"
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD");
    assert!(field_names(&failure).contains(&"entries[0].rule".to_owned()));
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[tokio::test]
async fn course_levels_lives_and_endless_replace_or_clear() {
    let (server, songs) = with_songs().await;
    let editor = server.editor();
    let file = server.folder().join("courses/Controls.crs");
    let made = editor
        .call(
            "CreateCourse",
            json!({"course": {
                "display_name": "Controls",
                "levels": [{"difficulty": "CHALLENGE", "level": 10}, {"difficulty": "HARD", "level": 8}],
                "life_count": 4,
                "endless": true,
                "entries": [{"song": songs[0], "difficulty": "HARD"}]
            }}),
        )
        .await
        .unwrap();
    let clear = editor
        .call(
            "UpdateCourse",
            json!({
                "path": made["path"],
                "course": {
                    "etag": made["etag"],
                    "levels": [{"difficulty": "HARD", "level": 9}, {"difficulty": "EASY", "level": 2}],
                    "endless": false
                },
                "update_mask": "levels,life_count,endless"
            }),
        )
        .await
        .unwrap();
    assert_eq!(clear.get("lifeCount"), None);
    assert_eq!(clear["endless"], false);
    assert_eq!(
        clear["levels"],
        json!([{"difficulty": "EASY", "level": 2}, {"difficulty": "HARD", "level": 9}])
    );
    let judged = deadsync_judge::course(&file).unwrap();
    assert_eq!(judged.meters, [None, Some(2), None, Some(9), None, None]);
    assert!(judged.lives <= 0);
    assert!(!judged.repeat);
    let text = fs::read_to_string(&file).unwrap();
    assert!(!text.contains("#LIVES"));
    assert!(!text.contains("#REPEAT"));
    assert!(text.find("#METER:Easy:2;").unwrap() < text.find("#METER:Hard:9;").unwrap());

    let set = editor
        .call(
            "UpdateCourse",
            json!({
                "path": made["path"],
                "course": {"etag": clear["etag"], "life_count": 3, "endless": true},
                "update_mask": "life_count,endless"
            }),
        )
        .await
        .unwrap();
    assert_eq!(set["lifeCount"], 3);
    assert_eq!(set["endless"], true);
    let judged = deadsync_judge::course(&file).unwrap();
    assert_eq!(judged.lives, 3);
    assert!(judged.repeat);

    let bar = editor
        .call(
            "UpdateCourse",
            json!({
                "path": made["path"],
                "course": {"etag": set["etag"]},
                "update_mask": "life_count"
            }),
        )
        .await
        .unwrap();
    assert_eq!(bar.get("lifeCount"), None);
    let judged = deadsync_judge::course(&file).unwrap();
    assert!(judged.lives <= 0);
    assert!(!fs::read_to_string(&file).unwrap().contains("#LIVES"));

    let no_levels = editor
        .call(
            "UpdateCourse",
            json!({
                "path": made["path"],
                "course": {"etag": bar["etag"], "levels": []},
                "update_mask": "levels"
            }),
        )
        .await
        .unwrap();
    assert_eq!(no_levels.get("levels"), None);
    let judged = deadsync_judge::course(&file).unwrap();
    assert_eq!(judged.meters, [None, None, None, None, None, None]);
    assert!(!fs::read_to_string(&file).unwrap().contains("#METER"));
}

#[tokio::test]
async fn course_name_is_file_and_path_stays() {
    let (server, songs) = with_songs().await;
    let editor = server.editor();
    for bad in ["A/B", "A\\B", "   "] {
        let failure = editor
            .call(
                "CreateCourse",
                json!({"course": {
                    "display_name": bad,
                    "entries": [{"song": songs[0], "difficulty": "HARD"}]
                }}),
            )
            .await
            .unwrap_err();
        assert_eq!(failure.reason, "INVALID_FIELD", "{bad}");
    }
    let course = |name: &str| {
        json!({"course": {
            "display_name": name,
            "entries": [{"song": songs[0], "difficulty": "HARD"}]
        }})
    };
    let made = editor
        .call("CreateCourse", course(" Weekend "))
        .await
        .unwrap();
    assert_eq!(made["displayName"], "Weekend");
    let expected = format!(
        "courses/{}",
        grooverr_core::id::from_name_and("Weekend", "Weekend.crs")
    );
    assert_eq!(made["path"], expected);
    let file = server.folder().join("courses/Weekend.crs");
    assert!(file.exists());
    let failure = editor
        .call("CreateCourse", course("Weekend"))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "ALREADY_EXISTS");

    // The file can be there before the index has it.
    let taken = server.folder().join("courses/Taken.crs");
    fs::write(&taken, "#COURSE:Taken;\n").unwrap();
    let failure = editor
        .call("CreateCourse", course("Taken"))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "ALREADY_EXISTS");

    let renamed = editor
        .call(
            "UpdateCourse",
            json!({
                "path": made["path"],
                "course": {"etag": made["etag"], "display_name": "Somewhere Else"},
                "update_mask": "display_name"
            }),
        )
        .await
        .unwrap();
    assert_eq!(renamed["path"], made["path"]);
    assert_eq!(renamed["displayName"], "Somewhere Else");
    assert!(file.exists());
    assert!(!server.folder().join("courses/Somewhere Else.crs").exists());

    let banner = server.folder().join("courses/Weekend.png");
    fs::write(&banner, b"png").unwrap();
    editor
        .call("DeleteCourse", json!({"path": made["path"]}))
        .await
        .unwrap();
    assert!(!file.exists());
    assert!(banner.exists());
    let gone = editor
        .call("DeleteCourse", json!({"path": made["path"]}))
        .await
        .unwrap_err();
    assert_eq!(gone.reason, "NOT_FOUND");
    server
        .member()
        .call("GetSong", json!({"path": songs[0]}))
        .await
        .unwrap();
}
