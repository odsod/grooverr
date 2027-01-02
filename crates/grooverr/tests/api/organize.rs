//! Many packs, songs, downloads or sites in one step (ADR-0013), such as a series and the order in it (ADR-0034).

use std::{fs, os::unix::fs::PermissionsExt};

use grooverr_core::id;
use serde_json::{Value as Json, json};

use crate::support::{
    self, TestServer,
    files::{tree, wait_state},
    site::serve,
    songs::{TestSong, song_zip},
};

/// A server with three packs that have no series, and one pack of a series that has a place.
async fn with_packs() -> TestServer {
    let server = TestServer::start().await;
    for pack in ["Dance 2", "Dance 10", "Mix"] {
        TestSong::new("Song").write(&server.packs().join(pack));
    }
    let placed = server.packs().join("Placed");
    TestSong::new("Song").write(&placed);
    let ini = "[Group]\nVersion=1\nSeries=01 First\nYear=1999\n";
    fs::write(placed.join("Pack.ini"), ini).unwrap();
    server.refresh().await;
    server
}

fn path(name: &str) -> String {
    support::pack_path(name)
}

/// Two packs get a series and an order in it, one joins a series with a place, and one loses its year and series.
fn requests() -> Json {
    json!([
        {"path": path("Dance 10"), "pack": {"series_display_name": "Dance", "sort_title": "Dance 10"}},
        {"path": path("Dance 2"), "pack": {"series_display_name": "Dance", "sort_title": "Dance 02"}},
        {"path": path("Mix"), "pack": {"series_display_name": "First", "display_name": "Mixed"}},
        {"path": path("Placed"), "pack": {}, "update_mask": "year,series_display_name"},
    ])
}

/// Without what is only known after the files are written.
fn without_time_and_size(mut answer: Json) -> Json {
    for pack in answer["results"].as_array_mut().unwrap() {
        let pack = pack.as_object_mut().unwrap();
        pack.remove("updateTime");
        pack.remove("sizeBytes");
    }
    answer
}

#[tokio::test]
async fn library_ac17_many_packs_change_in_one_call() {
    let server = with_packs().await;
    let editor = server.editor();
    let files = tree(&server.packs());
    let packs = server.list("ListPacks", json!({"view": "FULL"})).await;

    let ask = json!({"requests": requests(), "validate_only": true});
    let asked = editor.call("BatchUpdatePacks", ask).await.unwrap();
    assert_eq!(tree(&server.packs()), files);
    let still = server.list("ListPacks", json!({"view": "FULL"})).await;
    assert_eq!(still, packs);
    let previews = json!({"filter": r#"method == "BatchUpdatePacks""#});
    let previews = server.list("ListActivities", previews).await;
    assert_eq!(previews, Vec::<Json>::new());

    let request = json!({"requests": requests()});
    let done = editor.call("BatchUpdatePacks", request.clone()).await;
    let done = done.unwrap();
    assert_eq!(
        without_time_and_size(done.clone()),
        without_time_and_size(asked)
    );
    let results = done["results"].as_array().unwrap();
    let names = results.iter().map(|pack| &pack["seriesDisplayName"]);
    let names = names.map(|name| name.as_str().unwrap_or_default());
    assert_eq!(
        names.collect::<Vec<_>>(),
        ["Dance", "Dance", "First", ""],
        "{done}"
    );
    assert_eq!(results[1]["sortTitle"], "Dance 02");
    assert_eq!(results[2]["displayName"], "Mixed");
    assert!(results[3].get("year").is_none(), "{done}");
    for pack in results {
        assert_eq!(pack["view"], "BASIC");
        assert_eq!(pack["corrected"], true);
        assert!(pack.get("levels").is_none(), "{pack}");
    }
    let ini = fs::read_to_string(server.packs().join("Mix/Pack.ini")).unwrap();
    assert!(ini.contains("Series=01 First"), "{ini}");

    // The same call again changes nothing.
    let changed = tree(&server.packs());
    let again = editor.call("BatchUpdatePacks", request).await.unwrap();
    assert_eq!(again, done);
    assert_eq!(tree(&server.packs()), changed);

    for pack in &packs {
        let request = json!({"path": pack["path"]});
        editor.call("RestorePack", request).await.unwrap();
    }
    assert_eq!(tree(&server.packs()), files);
}

/// As the game reads it: by the sort title, as text.
#[tokio::test]
async fn sort_titles_give_the_order_in_the_game() {
    let server = with_packs().await;
    let request = json!({"requests": requests()});
    let editor = server.editor();
    editor.call("BatchUpdatePacks", request).await.unwrap();
    let cache = tempfile::tempdir().unwrap();
    let mut packs = deadsync_judge::load(&server.packs(), cache.path()).unwrap();
    packs.retain(|pack| pack.series == "Dance");
    packs.sort_by_key(|pack| pack.sort_title.to_ascii_lowercase());
    let names = packs.iter().map(|pack| pack.folder_name.as_str());
    assert_eq!(names.collect::<Vec<_>>(), ["Dance 2", "Dance 10"]);
    let request = json!({"filter": "series != null", "order_by": "sort_title"});
    let packs = server.list("ListPacks", request).await;
    let names = packs
        .iter()
        .map(|pack| pack["folderName"].as_str().unwrap());
    assert_eq!(names.collect::<Vec<_>>(), ["Dance 2", "Dance 10", "Mix"]);
}

#[tokio::test]
async fn library_ac18_a_wrong_request_changes_no_pack() {
    let server = with_packs().await;
    let editor = server.editor();
    let files = tree(&server.packs());
    let mut wrong = requests();
    wrong[1]["path"] = json!("packs/not-there-000000");
    wrong[2]["pack"]["series_display_name"] = json!("02 First");
    for validate_only in [true, false] {
        let request = json!({"requests": wrong, "validate_only": validate_only});
        let failure = editor.call("BatchUpdatePacks", request).await.unwrap_err();
        assert_eq!(failure.reason, "INVALID_FIELD");
        let text = failure.json.to_string();
        for field in ["requests[1].path", "requests[2].pack.series_display_name"] {
            assert!(text.contains(field), "{text}");
        }
    }

    let mut twice = requests();
    twice[1]["path"] = twice[0]["path"].clone();
    let request = json!({"requests": twice});
    let failure = editor.call("BatchUpdatePacks", request).await.unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD");

    let folder = server.packs().join("Mix");
    let mode = fs::metadata(&folder).unwrap().permissions();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    for validate_only in [true, false] {
        let request = json!({"requests": requests(), "validate_only": validate_only});
        let failure = editor.call("BatchUpdatePacks", request).await.unwrap_err();
        assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM");
        assert!(failure.json.to_string().contains("Mix"));
    }
    fs::set_permissions(&folder, mode).unwrap();
    assert_eq!(tree(&server.packs()), files);
}

#[tokio::test]
async fn a_list_leaves_out_what_is_long() {
    let server = with_packs().await;
    let basic = server.list("ListPacks", json!({})).await.remove(0);
    let full = server.list("ListPacks", json!({"view": "FULL"})).await;
    let got = server
        .member()
        .call("GetPack", json!({"path": basic["path"]}));
    assert_eq!(got.await.unwrap(), full[0]);
    assert_eq!(basic["view"], "BASIC");
    for field in ["levels", "stepsTypeCounts"] {
        assert!(basic.get(field).is_none(), "{basic}");
        assert!(full[0].get(field).is_some(), "{}", full[0]);
    }
}

/// Two packs with two songs each, that have no sync.
async fn with_songs() -> TestServer {
    let server = TestServer::start().await;
    for pack in ["One", "Two"] {
        for song in ["First", "Second"] {
            TestSong::new(song).write(&server.packs().join(pack));
        }
    }
    server.refresh().await;
    server
}

fn song_path(pack: &str, song: &str) -> String {
    format!("{}/songs/{}", path(pack), id::from_name(song))
}

fn all_with(answer: &Json, field: &str, value: &Json) -> bool {
    let results = answer["results"].as_array().unwrap();
    results.len() == 2 && results.iter().all(|one| &one[field] == value)
}

#[tokio::test]
async fn many_packs_are_corrected_and_restored() {
    let server = with_songs().await;
    let editor = server.editor();
    let files = tree(&server.packs());
    let requests = json!({"requests": [{"path": path("Two")}, {"path": path("One")}]});
    for pack in ["Two", "One"] {
        server.fix_pack(&path(pack)).await.unwrap();
    }
    let sync = ["Two", "One"]
        .map(|pack| json!({"path": path(pack), "pack": {"sync": "NULL_SYNC", "year": 2020}}));
    let done = editor
        .call("BatchUpdatePacks", json!({"requests": sync}))
        .await;
    let done = done.unwrap();
    assert!(all_with(&done, "sync", &json!("NULL_SYNC")), "{done}");
    assert_eq!(done["results"][0]["folderName"], "Two");
    let corrected = tree(&server.packs());
    assert_ne!(corrected, files);

    // The second pack fails in the middle, so the first one is as before too.
    let folder = server.packs().join("One/Second");
    let mode = fs::metadata(&folder).unwrap().permissions();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let failure = editor.call("BatchRestorePacks", requests.clone()).await;
    assert_eq!(failure.unwrap_err().reason, "BLOCKED_BY_PROBLEM");
    fs::set_permissions(&folder, mode).unwrap();
    assert_eq!(tree(&server.packs()), corrected);
    let packs = server
        .list("ListPacks", json!({"filter": "corrected"}))
        .await;
    assert_eq!(packs.len(), 2);

    let done = editor.call("BatchRestorePacks", requests).await.unwrap();
    assert!(all_with(&done, "corrected", &json!(false)), "{done}");
    assert_eq!(tree(&server.packs()), files);
}

#[tokio::test]
async fn many_songs_are_corrected_and_restored() {
    let server = with_songs().await;
    let editor = server.editor();
    let files = tree(&server.packs());
    let songs = [song_path("Two", "Second"), song_path("One", "First")];
    let requests = json!({"requests": [{"path": songs[0]}, {"path": songs[1]}]});
    let offsets = json!({"offset_seconds": 0.0});
    let offsets = songs
        .each_ref()
        .map(|song| json!({"path": song, "song": offsets}));
    let done = editor
        .call("BatchUpdateSongs", json!({"requests": offsets}))
        .await;
    let done = done.unwrap();
    assert!(all_with(&done, "corrected", &json!(true)), "{done}");
    assert_eq!(done["results"][0]["path"], json!(songs[0]));
    let corrected = json!({"parent": "packs/-", "filter": "corrected", "include_copies": true});
    assert_eq!(server.list("ListSongs", corrected).await.len(), 2);
    let done = editor.call("BatchRestoreSongs", requests).await.unwrap();
    assert!(all_with(&done, "corrected", &json!(false)), "{done}");
    assert_eq!(tree(&server.packs()), files);
}

#[tokio::test]
async fn many_downloads_start_together() {
    let server = TestServer::start().await;
    let editor = server.editor();
    let first = serve(song_zip("A", &["One"])).await;
    let second = serve(song_zip("B", &["Two"])).await;
    let good = json!({"download": {"url": first, "song_folder": support::song_folder()}});
    let wrong = json!({"requests": [good, {"download": {"release": "sites/nope/releases/1", "song_folder": support::song_folder()}}]});
    let failure = editor
        .call("BatchCreateDownloads", wrong)
        .await
        .unwrap_err();
    assert!(
        failure
            .json
            .to_string()
            .contains("requests[1].download.release")
    );
    let twice = json!({"requests": [good, good]});
    let failure = editor.call("BatchCreateDownloads", twice).await;
    assert_eq!(failure.unwrap_err().reason, "INVALID_FIELD");
    assert_eq!(server.list("ListDownloads", json!({})).await.len(), 0);

    let requests = json!({"requests": [good, {"download": {"url": second, "song_folder": support::song_folder()}}]});
    let made = editor.call("BatchCreateDownloads", requests).await.unwrap();
    let made = made["results"].as_array().unwrap();
    assert_eq!(made[0]["url"], json!(first));
    assert_eq!(made.len(), 2);
    for download in made {
        wait_state(&server, download["path"].as_str().unwrap(), "SUCCEEDED").await;
    }
    assert_eq!(server.list("ListPacks", json!({})).await.len(), 2);
}

#[tokio::test]
async fn many_sites_change_together() {
    let server = TestServer::start().await;
    let admin = server.admin();
    let before = server.list("ListSites", json!({})).await;
    let mut reversed = before
        .iter()
        .map(|one| one["path"].clone())
        .collect::<Vec<_>>();
    reversed.reverse();
    let requests = reversed.iter().zip(1..);
    let requests =
        requests.map(|(path, priority)| json!({"path": path, "site": {"priority": priority}}));
    let mut requests = requests.collect::<Vec<_>>();
    requests.push(json!({"path": "sites/nope", "site": {"priority": 1}}));
    let wrong = json!({"requests": requests});
    let failure = admin.call("BatchUpdateSites", wrong).await.unwrap_err();
    let field = format!("requests[{}].path", requests.len() - 1);
    assert!(failure.json.to_string().contains(&field));
    assert_eq!(server.list("ListSites", json!({})).await, before);

    requests.pop();
    let request = json!({"requests": requests});
    let done = admin.call("BatchUpdateSites", request).await.unwrap();
    let after = server.list("ListSites", json!({})).await;
    assert_eq!(done["results"], json!(after));
    let paths = after.iter().map(|one| one["path"].clone());
    assert_eq!(paths.collect::<Vec<_>>(), reversed);
}
