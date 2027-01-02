//! The order of the series, in the files of the packs and of the hearts (ADR-0034).

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value as Json, json};

use crate::{
    players::write_later,
    support::{
        Failure, TestServer,
        files::{create_link, wait_state},
        site::serve,
        songs::{TestSong, zip_tree},
    },
};

/// Writes a pack with one song in a series.
fn pack_in(server: &TestServer, pack: &str, series: &str) {
    let folder = server.packs().join(pack);
    TestSong::new("Song").write(&folder);
    let ini = format!("[Group]\nVersion=1\nSeries={series}\n");
    fs::write(folder.join("Pack.ini"), ini).unwrap();
}

/// A server with the series Alpha, with two packs, Beta, Gamma and Delta, and a player with hearts on Beta and on a series that
/// is not there.
async fn with_series() -> (TestServer, PathBuf) {
    let server = TestServer::start().await;
    let (_, profile) = server.player("Ann", "users/member").await;
    for (pack, series) in [
        ("A1", "Alpha"),
        ("A2", "Alpha"),
        ("B", "Beta"),
        ("C", "Gamma"),
        ("D", "Delta"),
    ] {
        pack_in(&server, pack, series);
    }
    server.refresh().await;
    fs::write(profile.join("favorited_series.txt"), "Beta\n07 Gone\n").unwrap();
    server.read_small_folders().await;
    (server, profile)
}

/// The path of a series, which its order does not change.
async fn path(server: &TestServer, name: &str) -> String {
    let all = server.list("ListSeries", json!({})).await;
    let series = all.iter().find(|series| series["displayName"] == name);
    series.unwrap()["path"].as_str().unwrap().to_owned()
}

async fn paths(server: &TestServer, names: &[&str]) -> Vec<String> {
    let mut paths = Vec::new();
    for name in names {
        paths.push(path(server, name).await);
    }
    paths
}

async fn order(server: &TestServer, names: &[&str]) -> Json {
    let request = json!({"series": paths(server, names).await});
    let editor = server.editor();
    editor.call("OrderSeries", request).await.unwrap()
}

/// The names of the series in a list, with their places.
fn places(series: &Json) -> Vec<(String, Option<i64>)> {
    let series = series.as_array().unwrap().iter();
    let series = series.map(|one| {
        let name = one["displayName"].as_str().unwrap().to_owned();
        (name, one["position"].as_i64())
    });
    series.collect()
}

fn message(failure: &Failure) -> &str {
    failure.json["message"].as_str().unwrap()
}

fn numbered(names: &[&str]) -> Vec<(String, Option<i64>)> {
    let names = names.iter().zip(1..);
    let names = names.map(|(name, place)| ((*name).to_owned(), Some(place)));
    names.collect()
}

/// What the game reads: the series of each pack.
fn in_game(server: &TestServer) -> Vec<String> {
    let cache = tempfile::tempdir().unwrap();
    let mut packs = deadsync_judge::load(&server.packs(), cache.path()).unwrap();
    packs.sort_by(|a, b| a.folder_name.cmp(&b.folder_name));
    packs.into_iter().map(|pack| pack.series).collect()
}

fn hearts(profile: &Path) -> BTreeSet<String> {
    deadsync_judge::favorites(profile).series
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[tokio::test]
async fn library_ac13_order_is_in_all_packs_and_hearts() {
    let (server, profile) = with_series().await;
    let before = server
        .list("ListFavorites", json!({"parent": "players/me"}))
        .await;
    let answer = order(&server, &["Gamma", "Beta"]).await;
    assert_eq!(places(&answer["series"]), numbered(&["Gamma", "Beta"]));
    assert_eq!(answer["changedPackCount"], 2);
    let expected = ["Alpha", "Alpha", "02 Beta", "01 Gamma", "Delta"];
    assert_eq!(in_game(&server), expected);
    assert_eq!(hearts(&profile), set(&["02 Beta", "07 Gone"]));

    // One alone goes to the top, and the others keep their order.
    let answer = order(&server, &["Alpha"]).await;
    assert_eq!(
        places(&answer["series"]),
        numbered(&["Alpha", "Gamma", "Beta"])
    );
    let expected = ["01 Alpha", "01 Alpha", "03 Beta", "02 Gamma", "Delta"];
    assert_eq!(in_game(&server), expected);
    assert_eq!(hearts(&profile), set(&["03 Beta", "07 Gone"]));

    // The same again changes nothing.
    let answer = order(&server, &["Alpha"]).await;
    assert_eq!(answer["changedPackCount"], 0);
    server.refresh().await;
    let listed = Json::from(server.list("ListSeries", json!({})).await);
    let mut places_now = numbered(&["Alpha", "Gamma", "Beta"]);
    places_now.push(("Delta".to_owned(), None));
    assert_eq!(places(&listed), places_now);
    let after = server
        .list("ListFavorites", json!({"parent": "players/me"}))
        .await;
    assert_eq!(after, before);

    // A pack that a person copied is in its series here, and in the game after a call that names nothing.
    pack_in(&server, "A3", "Alpha");
    server.refresh().await;
    let editor = server.editor();
    let answer = editor.call("OrderSeries", json!({})).await.unwrap();
    assert_eq!(answer["changedPackCount"], 1);
    assert_eq!(answer["series"][0]["packCount"], 3);
    assert_eq!(in_game(&server)[2], "01 Alpha");
    fs::remove_dir_all(server.packs().join("A3")).unwrap();
    server.refresh().await;

    // Without a place, the files are as the maker wrote them.
    let all = paths(&server, &["Alpha", "Gamma", "Beta"]).await;
    let request = json!({"unordered_series": all});
    let answer = editor.call("OrderSeries", request).await.unwrap();
    assert_eq!(answer["changedPackCount"], 4);
    let expected = ["Alpha", "Alpha", "Beta", "Gamma", "Delta"];
    assert_eq!(in_game(&server), expected);
    assert_eq!(hearts(&profile), set(&["Beta", "07 Gone"]));
}

#[tokio::test]
async fn library_ac13_stop_after_each_change() {
    // Zeta before Alpha: the names must not decide their order after a stop.
    for changes in 0.. {
        let (server, profile) = with_series().await;
        pack_in(&server, "Z", "Zeta");
        server.refresh().await;
        order(&server, &["Zeta", "Alpha", "Beta", "Gamma"]).await;
        let request = json!({"series": paths(&server, &["Gamma"]).await});
        server.running.app.files.stop_after(changes);
        let result = server.editor().call("OrderSeries", request.clone()).await;
        // Only the hearts can be late, and the answer does not wait for them.
        let is_done = result.is_ok();
        let server = server.started_again().await;
        server.refresh().await;
        server.editor().call("OrderSeries", request).await.unwrap();
        // If all packs were done, only the reader of the hearts has something to do.
        server.read_small_folders().await;
        let expected = [
            "03 Alpha", "03 Alpha", "04 Beta", "01 Gamma", "Delta", "02 Zeta",
        ];
        assert_eq!(in_game(&server), expected, "{changes}");
        assert_eq!(hearts(&profile_of(&server)), set(&["04 Beta", "07 Gone"]));
        drop(profile);
        if is_done {
            assert!(changes > 3, "it did not stop anywhere");
            break;
        }
    }
}

fn profile_of(server: &TestServer) -> PathBuf {
    server.folder().join("save/profiles/Ann")
}

#[tokio::test]
async fn library_ac13_old_list_of_the_game() {
    let (server, profile) = with_series().await;
    order(&server, &["Gamma", "Beta"]).await;
    // The game still has the old names, and a player adds another heart.
    write_later(
        &profile.join("favorited_series.txt"),
        "Beta\n07 Gone\nGamma\n",
    );
    server.read_small_folders().await;
    assert_eq!(hearts(&profile), set(&["02 Beta", "01 Gamma", "07 Gone"]));
    // To take one away works with any number in the file.
    let beta = server
        .list("ListFavorites", json!({"parent": "players/me"}))
        .await
        .into_iter()
        .find(|heart| heart["displayName"] == "Beta")
        .unwrap();
    server
        .call("DeleteFavorite", json!({"path": beta["path"]}))
        .await;
    assert_eq!(hearts(&profile), set(&["01 Gamma", "07 Gone"]));
}

#[tokio::test]
async fn library_ac14_a_file_that_cannot_be_written_changes_nothing() {
    let (server, profile) = with_series().await;
    let files = in_game(&server);
    let request = json!({"series": paths(&server, &["Gamma", "Beta", "Alpha"]).await});
    // The first look finds no fault, and the write of the last pack fails.
    let half = server.packs().join("C/Pack.ini.grooverr-part");
    fs::create_dir(&half).unwrap();
    let failure = server.editor().call("OrderSeries", request.clone()).await;
    assert_eq!(failure.unwrap_err().reason, "BLOCKED_BY_PROBLEM");
    assert_eq!(in_game(&server), files);
    assert!(!server.packs().join("A1/._grooverr").exists());
    fs::remove_dir(half).unwrap();

    let list = profile.join("favorited_series.txt");
    fs::write(&list, [0xff, 0xfe]).unwrap();
    let failure = server.editor().call("OrderSeries", request.clone()).await;
    let failure = failure.unwrap_err();
    assert_eq!(failure.reason, "BLOCKED_BY_PROBLEM");
    assert!(message(&failure).contains("favorited_series.txt"));
    assert_eq!(in_game(&server), files);

    fs::write(&list, "Beta\n").unwrap();
    server.editor().call("OrderSeries", request).await.unwrap();
    assert_eq!(hearts(&profile), set(&["02 Beta"]));
}

#[tokio::test]
async fn library_ac15_a_new_pack_joins_its_series() {
    let (server, _) = with_series().await;
    order(&server, &["Gamma", "Beta"]).await;
    let ini = "[Group]\nVersion=1\nSeries=Beta\n";
    let made = tempfile::tempdir().unwrap();
    TestSong::new("One").write(&made.path().join("New"));
    fs::write(made.path().join("New/Pack.ini"), ini).unwrap();
    let url = serve(zip_tree(made.path())).await;
    let made = create_link(&server, &url).await;
    wait_state(&server, made["path"].as_str().unwrap(), "SUCCEEDED").await;
    let file = server.packs().join("New/Pack.ini");
    let numbered = fs::read_to_string(&file).unwrap();
    assert_eq!(numbered, "[Group]\nVersion=1\nSeries=02 Beta\n");
    let packs = server.list("ListPacks", json!({})).await;
    let pack = packs.iter().find(|pack| pack["folderName"] == "New");
    let pack = pack.unwrap();
    assert_eq!(pack["seriesDisplayName"], "Beta");
    let editor = server.editor();
    let request = json!({"path": pack["path"]});
    editor.call("RestorePack", request.clone()).await.unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), ini);

    // The name is enough to bring it back.
    let request = json!({"path": pack["path"], "pack": {"series_display_name": "Gamma"}});
    let changed = editor.call("UpdatePack", request).await.unwrap();
    assert_eq!(changed["seriesDisplayName"], "Gamma");
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("Series=01 Gamma")
    );
    let request = json!({"path": pack["path"], "pack": {"series_display_name": "03 Gamma"}});
    let failure = editor.call("UpdatePack", request).await.unwrap_err();
    assert!(message(&failure).contains("OrderSeries"));
}

#[tokio::test]
async fn library_ac16_an_agent_asks_first() {
    let (server, _) = with_series().await;
    let named = paths(&server, &["Gamma", "Alpha"]).await;
    let files = in_game(&server);
    let mut request = json!({"series": named, "validate_only": true});
    let editor = server.editor();
    let asked = editor.call("OrderSeries", request.clone()).await.unwrap();
    assert_eq!(asked["changedPackCount"], 3);
    assert_eq!(in_game(&server), files);
    request["validate_only"] = json!(false);
    let done = editor.call("OrderSeries", request.clone()).await.unwrap();
    assert_eq!(done, asked);
    assert_eq!(paths(&server, &["Gamma", "Alpha"]).await, named);

    // One entry says who did it. The same again does nothing, and has none.
    editor.call("OrderSeries", request.clone()).await.unwrap();
    let filter = json!({"filter": "method == \"OrderSeries\"", "view": "FULL"});
    let activities = editor.call("ListActivities", filter).await.unwrap();
    assert_eq!(activities["totalSize"], 1);
    let changes = activities["results"][0]["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0]["fields"], json!(["position"]));

    let wrong =
        json!({"series": ["series/no", named[0]], "unordered_series": [named[0], "series/nope"]});
    let failure = editor.call("OrderSeries", wrong).await.unwrap_err();
    assert_eq!(failure.reason, "INVALID_FIELD");
    for field in ["series[0]", "unordered_series[0]", "unordered_series[1]"] {
        assert!(message(&failure).contains(field), "{}", message(&failure));
    }
    let failure = server.call_err("OrderSeries", request).await;
    assert_eq!(failure.reason, "ROLE_TOO_LOW");
}
