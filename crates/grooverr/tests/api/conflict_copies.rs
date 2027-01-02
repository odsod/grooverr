//! The copies that a file sync tool makes when the game and Grooverr changed the same file.

use std::fs;

use grooverr_proto::v1::GameProfile;
use serde_json::{Value as Json, json};

use crate::support::{TestServer, assert_fits_rules, game, hash_of, profile_path};

const TAG: &str = "sync-conflict-20270101-094500-ABCDEF2";

/// The health issues of conflict copies.
async fn issues(server: &TestServer) -> Vec<Json> {
    server.read_small_folders().await;
    let filter = json!({"filter": "problem.reason == \"CONFLICT_COPY\""});
    server.list("ListHealthIssues", filter).await
}

fn message(issue: &Json) -> &str {
    issue["problem"]["message"].as_str().unwrap()
}

#[tokio::test]
async fn players_ac14_hearts_only_in_a_conflict_copy_are_named() {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    let (_, chart) = server.song().await;
    let hash = hash_of(&json!({"path": chart})).to_owned();
    fs::write(folder.join("favorites.txt"), "aaaaaaaaaaaaaaaa").unwrap();
    let copy = folder.join(format!("favorites.{TAG}.txt"));
    let in_copy = format!("aaaaaaaaaaaaaaaa\n{hash}\nbbbbbbbbbbbbbbbb");
    fs::write(&copy, &in_copy).unwrap();

    let found = issues(&server).await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["resource"], profile_path(&player));
    assert_eq!(found[0]["problem"]["file"], copy.to_str().unwrap());
    let named = message(&found[0]);
    assert!(
        named.contains("Only the copy has a heart on: `Song` ("),
        "{named}"
    );
    assert!(named.ends_with("), 1 chart not in the library."), "{named}");
    let profile = json!({"path": profile_path(&player)});
    let answer = server.call("GetGameProfile", profile).await;
    assert_eq!(answer["problems"], json!([found[0]["problem"]]));
    assert_fits_rules::<GameProfile>(&answer);

    // The copy changes nothing by itself.
    let hearts = json!({"parent": "players/me"});
    assert_eq!(server.list("ListFavorites", hearts).await.len(), 1);
    assert_eq!(fs::read_to_string(&copy).unwrap(), in_copy);

    fs::write(folder.join("favorites.txt"), &in_copy).unwrap();
    let same = issues(&server).await;
    assert_eq!(same[0]["path"], found[0]["path"]);
    assert!(message(&same[0]).contains("can be deleted"), "{same:?}");

    fs::remove_file(&copy).unwrap();
    assert_eq!(issues(&server).await, Vec::<Json>::new());
    let path = json!({"path": found[0]["path"]});
    let gone = server.call_err("GetHealthIssue", path).await;
    assert_eq!(gone.reason, "NOT_FOUND");
}

#[tokio::test]
async fn hearts_on_packs_and_series_in_a_copy_are_named() {
    let server = TestServer::start().await;
    let (_, folder) = server.player("Ann", "users/member").await;
    fs::write(folder.join("favorited_series.txt"), "01 - Stamina").unwrap();
    // The number of a series is only its place, so another one is no other heart.
    for (file, text) in [
        ("favorited_packs", "My Pack"),
        ("favorited_series", "02 - Stamina"),
    ] {
        fs::write(folder.join(format!("{file}.{TAG}.txt")), text).unwrap();
    }
    let found = issues(&server).await;
    assert_eq!(found.len(), 2, "{found:?}");
    let messages = found.iter().map(message).collect::<String>();
    assert!(messages.contains("a heart on: `My Pack`."), "{messages}");
    assert!(messages.contains("can be deleted"), "{messages}");
}

#[tokio::test]
async fn players_ac14_a_conflict_copy_is_no_playlist() {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    let everybody = server.folder().join("playlists");
    for folder in [&folder.join("playlists"), &everybody] {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("Warm-up.txt"), "Pack/Song\n").unwrap();
        fs::write(folder.join(format!("Warm-up.{TAG}.txt")), "Pack/Other\n").unwrap();
    }
    fs::write(everybody.join("My.sync-conflict-songs.txt"), "").unwrap();

    let found = issues(&server).await;
    let resources = found.iter().map(|issue| &issue["resource"]);
    assert_eq!(
        resources.collect::<Vec<_>>(),
        [&json!(game()), &json!(profile_path(&player))]
    );
    assert!(
        found
            .iter()
            .all(|issue| message(issue).contains("`Warm-up.txt`"))
    );
    let playlists = server.list("ListPlaylists", json!({})).await;
    let mut names = playlists
        .iter()
        .map(|playlist| playlist["displayName"].as_str().unwrap())
        .collect::<Vec<_>>();
    names.sort_unstable();
    assert_eq!(names, ["My.sync-conflict-songs", "Warm-up", "Warm-up"]);
}

#[tokio::test]
async fn the_other_name_in_a_copy_of_a_profile_is_named() {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    let ini = fs::read_to_string(folder.join("profile.ini")).unwrap();
    let copy = folder.join(format!("profile.{TAG}.ini"));
    fs::write(&copy, ini.replace("DisplayName=Ann", "DisplayName=Anna")).unwrap();
    // This one has login keys, so nobody reads or names it.
    fs::write(folder.join(format!("groovestats.{TAG}.ini")), "").unwrap();

    let found = issues(&server).await;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["resource"], profile_path(&player));
    let named = message(&found[0]);
    assert!(
        named.ends_with("Only the copy has the name `Anna`."),
        "{named}"
    );
    let answer = server
        .call("GetPlayer", json!({"path": "players/me"}))
        .await;
    assert_eq!(answer["displayName"], "Ann");

    fs::write(&copy, [0xff]).unwrap();
    let found = issues(&server).await;
    assert!(
        message(&found[0]).contains("It cannot be read"),
        "{found:?}"
    );
}
