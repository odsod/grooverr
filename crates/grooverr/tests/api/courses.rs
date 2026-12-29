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
