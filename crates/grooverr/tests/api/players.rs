//! Users, and what they may do.

use std::{fs, path::Path, time::Duration};

use serde_json::{Value as Json, json};

use crate::support::{PASSWORD, TestServer, hash_of, songs::TestSong};

#[tokio::test]
async fn players_ac9_key_same_as_person() {
    let server = TestServer::start().await;
    let user = json!({"path": "users/editor", "user": {"password": "battery staple"}});
    let admin = server.nobody().log_in("users/admin", PASSWORD).await;
    admin.call("UpdateUser", user).await.unwrap();
    let person = server
        .nobody()
        .log_in("users/editor", "battery staple")
        .await;
    let key = server.editor();
    for (method, request) in [
        ("ListUsers", json!({})),
        ("GetUserAccess", json!({"path": "users/me/access"})),
        ("ListApiKeys", json!({"parent": "users/me"})),
        ("ListApiKeys", json!({"parent": "users/admin"})),
        ("DeleteUser", json!({"path": "users/member"})),
        (
            "UpdateUser",
            json!({"path": "users/admin", "user": {"display_name": "X"}}),
        ),
        ("DeletePack", json!({"path": "packs/a-1"})),
    ] {
        let result = |answer: Result<Json, _>| {
            answer.map_err(|failure: crate::support::Failure| failure.json)
        };
        let by_person = result(person.call(method, request.clone()).await);
        assert_eq!(
            by_person,
            result(key.call(method, request).await),
            "{method}"
        );
    }
}

#[tokio::test]
async fn players_ac10_key_not_above_user() {
    let server = TestServer::start().await;
    let editor = server.editor();
    let key = |role| json!({"parent": "users/me", "api_key": {"display_name": role, "role": role}});
    assert_eq!(
        editor
            .call("CreateApiKey", key("ADMIN"))
            .await
            .unwrap_err()
            .reason,
        "ROLE_TOO_LOW"
    );

    // A key with a low role does not make or delete a higher one.
    let low = editor.with_key("users/me", "MEMBER").await;
    assert_eq!(
        low.call("CreateApiKey", key("EDITOR"))
            .await
            .unwrap_err()
            .reason,
        "ROLE_TOO_LOW"
    );
    let keys = low
        .call("ListApiKeys", json!({"parent": "users/me"}))
        .await
        .unwrap();
    let high = keys["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|key| key["role"] == "EDITOR")
        .unwrap();
    assert_eq!(
        low.call("DeleteApiKey", json!({"path": high["path"]}))
            .await
            .unwrap_err()
            .reason,
        "ROLE_TOO_LOW"
    );

    // The user gets a lower role, and so does the key.
    let retry = json!({"path": "downloads/1"});
    assert_eq!(
        editor
            .call("RetryDownload", retry.clone())
            .await
            .unwrap_err()
            .reason,
        "NOT_FOUND",
        "the role is enough, so only the download is missing"
    );
    let access = json!({"path": "users/editor/access", "user_access": {"role": "MEMBER"}});
    server
        .admin()
        .call("UpdateUserAccess", access)
        .await
        .unwrap();
    assert_eq!(
        editor
            .call("RetryDownload", retry)
            .await
            .unwrap_err()
            .reason,
        "ROLE_TOO_LOW"
    );
}

#[tokio::test]
async fn the_last_admin_stays() {
    let server = TestServer::start().await;
    let browser = server.nobody().log_in("users/admin", PASSWORD).await;
    for (method, request) in [
        ("DeleteUser", json!({"path": "users/me", "force": true})),
        (
            "UpdateUser",
            json!({"path": "users/me", "user": {}, "update_mask": "password"}),
        ),
        (
            "UpdateUserAccess",
            json!({"path": "users/me/access", "user_access": {"role": "EDITOR"}}),
        ),
    ] {
        assert_eq!(
            browser.call(method, request).await.unwrap_err().reason,
            "LAST_ADMIN",
            "{method}"
        );
    }
    assert_eq!(
        browser
            .call("GetUser", json!({"path": "users/me"}))
            .await
            .unwrap()["role"],
        "ADMIN"
    );
}

#[tokio::test]
async fn a_new_password_ends_other_sessions() {
    let server = TestServer::start().await;
    let [phone, laptop] = [
        server.nobody().log_in("users/admin", PASSWORD).await,
        server.nobody().log_in("users/admin", PASSWORD).await,
    ];
    let request = json!({"path": "users/me", "user": {"password": "battery staple"}});
    let by_key = server
        .admin()
        .call("UpdateUser", request.clone())
        .await
        .unwrap_err();
    assert_eq!(
        by_key.reason, "NOT_SIGNED_IN",
        "a key cannot change a password"
    );
    laptop.call("UpdateUser", request).await.unwrap();
    laptop.call("ListUsers", json!({})).await.unwrap();
    assert_eq!(
        phone.call("ListUsers", json!({})).await.unwrap_err().reason,
        "NOT_SIGNED_IN"
    );
    server
        .nobody()
        .log_in("users/admin", "battery staple")
        .await;
}

#[tokio::test]
async fn a_user_with_keys_needs_force() {
    let server = TestServer::start().await;
    let admin = server.admin();
    let failure = admin
        .call("DeleteUser", json!({"path": "users/member"}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "HAS_CHILDREN");
    assert_eq!(
        failure.json["details"][0]["debug"]["metadata"]["children"],
        "1 API keys"
    );
    admin
        .call("DeleteUser", json!({"path": "users/member", "force": true}))
        .await
        .unwrap();
    assert_eq!(
        server
            .member()
            .call("ListUsers", json!({}))
            .await
            .unwrap_err()
            .reason,
        "NOT_SIGNED_IN"
    );
}

#[tokio::test]
async fn a_player_can_be_gone_for_some_time() {
    let server = TestServer::start().await;
    let missing =
        json!({"path": "users/member/access", "user_access": {"player": "players/ann-1"}});
    let failure = server.admin().call("UpdateUserAccess", missing).await;
    assert_eq!(failure.unwrap_err().reason, "NOT_FOUND");
    server.player("Bob", "users/editor").await;
    let (path, folder) = server.player("Ann", "users/member").await;
    let user = async || {
        let me = json!({"path": "users/me"});
        server.member().call("GetUser", me).await.unwrap()
    };
    let there = user().await;
    assert_eq!(
        (&there["player"], &there["problems"]),
        (&json!(path), &Json::Null)
    );

    let away = server.folder().join("away");
    fs::rename(&folder, &away).unwrap();
    server.read_small_folders().await;
    let gone = user().await;
    assert_eq!(
        (&gone["player"], &gone["problems"][0]["reason"]),
        (&Json::Null, &json!("PLAYER_MISSING"))
    );
    let me = json!({"path": "players/me"});
    let failure = server.member().call("GetPlayer", me).await.unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");

    fs::rename(&away, &folder).unwrap();
    server.read_small_folders().await;
    assert_eq!(user().await, there);
}

#[tokio::test]
async fn a_profile_that_cannot_be_read_keeps_the_player() {
    let server = TestServer::start().await;
    let (path, folder) = server.player("Ann", "users/member").await;
    let list = json!({"playlist": {"display_name": "Mine", "player": path}});
    server.member().call("CreatePlaylist", list).await.unwrap();

    let file = folder.join("profile.ini");
    fs::write(&file, [0xff, 0xfe]).unwrap();
    server.read_small_folders().await;

    let me = json!({"path": "players/me"});
    let player = server.member().call("GetPlayer", me).await.unwrap();
    assert_eq!(player["path"], json!(path));
    let problems = server.problems_of(&path).await;
    assert_eq!(problems[0]["reason"], "INVALID_FILE");
    assert_eq!(problems[0]["file"], file.display().to_string());
    let playlists = server.list("ListPlaylists", json!({})).await;
    assert_eq!(playlists.len(), 1);
}

#[tokio::test]
async fn a_file_among_the_players_is_no_health_issue() {
    let server = TestServer::start().await;
    server.player("Ann", "users/member").await;
    let profiles = server.folder().join("save/profiles");
    let issues = async || {
        server.read_small_folders().await;
        server.list("ListHealthIssues", json!({})).await
    };
    fs::write(profiles.join(".stignore"), "stats.bin").unwrap();
    assert_eq!(issues().await, Vec::<Json>::new());

    // A folder that has a player who cannot be read still is one.
    let broken = profiles.join("broken");
    fs::create_dir(&broken).unwrap();
    fs::write(broken.join("profile.ini"), [0xff, 0xfe]).unwrap();
    let found = issues().await;
    assert_eq!(found.len(), 1, "{found:?}");
    let file = broken.join("profile.ini").display().to_string();
    assert_eq!(found[0]["problem"]["file"], json!(file));
    assert_eq!(server.list("ListPlayers", json!({})).await.len(), 1);
}

#[tokio::test]
async fn players_ac8_member_edits_own_lists() {
    let server = TestServer::start().await;
    let (ann, _) = server.player("Ann", "users/member").await;
    let (bob, _) = server.player("Bob", "users/editor").await;
    let list =
        |player: Option<&str>| json!({"playlist": {"display_name": "Mine", "player": player}});
    let member = server.member();
    for player in [None, Some(ann.as_str()), Some("players/me")] {
        let made = member.call("CreatePlaylist", list(player)).await;
        if player == Some("players/me") {
            assert_eq!(made.unwrap_err().reason, "ALREADY_EXISTS");
            continue;
        }
        let path = made.unwrap()["path"].clone();
        let request = json!({"path": path, "display_name": "Other"});
        let renamed = member.call("RenamePlaylist", request).await.unwrap();
        let path = json!({"path": renamed["path"]});
        member.call("DeletePlaylist", path).await.unwrap();
        // So that the last one finds one with its name.
        member.call("CreatePlaylist", list(player)).await.unwrap();
    }
    let of_bob = list(Some(&bob));
    let failure = member.call("CreatePlaylist", of_bob.clone()).await;
    assert_eq!(failure.unwrap_err().reason, "ROLE_TOO_LOW");
    let made = server.admin().call("CreatePlaylist", of_bob).await.unwrap();
    let path = json!({"path": made["path"]});
    let failure = member.call("DeletePlaylist", path).await.unwrap_err();
    assert_eq!(failure.reason, "ROLE_TOO_LOW");
}

#[tokio::test]
async fn a_name_that_the_game_overwrites_comes_back() {
    let server = TestServer::start().await;
    let (path, folder) = server.player("Ann", "users/member").await;
    let file = folder.join("profile.ini");
    // The game adds more, such as options.
    let before = fs::read_to_string(&file).unwrap() + "MaxHeartRate=190\n";
    fs::write(&file, &before).unwrap();
    server.read_small_folders().await;

    let member = server.member();
    let change = json!({"path": path, "player": {"display_name": "Anna", "initials": "A!"}});
    let changed = member.call("UpdatePlayer", change).await.unwrap();
    assert_eq!(
        (&changed["displayName"], &changed["initials"]),
        (&json!("Anna"), &json!("A!"))
    );
    let after = fs::read_to_string(&file).unwrap();
    assert_eq!(
        after,
        before
            .replace("DisplayName=Ann", "DisplayName=Anna")
            .replace("PlayerInitials=ANN", "PlayerInitials=A!")
    );

    let name_and_initials = async || {
        let player = json!({"path": "players/me"});
        let player = member.call("GetPlayer", player).await.unwrap();
        (player["displayName"].clone(), player["initials"].clone())
    };
    // The game still has the old ones, and writes them.
    write_later(&file, &before);
    server.read_small_folders().await;
    assert_eq!(name_and_initials().await, (json!("Anna"), json!("A!")));
    assert_eq!(fs::read_to_string(&file).unwrap(), after);
    // It has read ours now. What the player chooses there from now on stays.
    write_later(&file, &(after.clone() + "\n"));
    server.read_small_folders().await;
    write_later(&file, &before);
    server.read_small_folders().await;
    assert_eq!(name_and_initials().await, (json!("Ann"), json!("ANN")));
}

#[tokio::test]
async fn initials_that_were_not_there_come_back_too() {
    let server = TestServer::start().await;
    let (path, folder) = server.player("Ann", "users/member").await;
    let file = folder.join("profile.ini");
    let before = fs::read_to_string(&file).unwrap();
    let before = before.replace("PlayerInitials=ANN\n", "");
    write_later(&file, &before);
    server.read_small_folders().await;
    let change = json!({"path": path, "player": {"initials": "A!"}});
    server.call("UpdatePlayer", change).await;
    // The game still has none, and writes that.
    write_later(&file, &before);
    server.read_small_folders().await;
    let player = server.call("GetPlayer", json!({"path": path})).await;
    assert_eq!(player["initials"], "A!");
}

/// Writes a file, with a time that is not the one from before.
pub fn write_later(file: &Path, content: impl AsRef<[u8]>) {
    let old = fs::metadata(file).unwrap().modified().unwrap();
    fs::write(file, content).unwrap();
    let file = fs::File::options().write(true).open(file).unwrap();
    file.set_modified(old + Duration::from_secs(1)).unwrap();
}

#[tokio::test]
async fn two_players_do_not_have_one_name() {
    let server = TestServer::start().await;
    let (ann, _) = server.player("Ann", "users/member").await;
    server.player("Bob", "users/editor").await;
    let again = json!({"player": {"display_name": "Ann"}});
    let failure = server.admin().call("CreatePlayer", again).await;
    assert_eq!(failure.unwrap_err().reason, "ALREADY_EXISTS");
    let bob = json!({"path": ann, "player": {"display_name": "Bob"}});
    let failure = server.admin().call("UpdatePlayer", bob).await;
    assert_eq!(failure.unwrap_err().reason, "ALREADY_EXISTS");
    // The same name again is no change, and empty initials are made from the name.
    let same = json!({"path": ann, "player": {"display_name": "Ann"}, "update_mask": "displayName,initials"});
    let same = server.admin().call("UpdatePlayer", same).await.unwrap();
    assert_eq!(same["initials"], "ANN");
}

#[tokio::test]
async fn a_folder_of_players_that_is_gone_keeps_them() {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    let charts = server.list("ListCharts", json!({})).await;
    let chart = charts[0]["path"].as_str().unwrap().to_owned();
    let fav = json!({"parent": player, "favorite": {"chart": chart}});
    server.call("CreateFavorite", fav).await;
    let hash = hash_of(&json!({"path": chart})).to_owned();
    deadsync_judge::write_score(&folder, &hash, &deadsync_judge::ScoreFile::default()).unwrap();
    server.read_small_folders().await;
    for player in [json!("players/me"), Json::Null] {
        let playlist = json!({"playlist": {"display_name": "Mine", "player": player}});
        server.call("CreatePlaylist", playlist).await;
    }
    let all = async || {
        let playlists = server.list("ListPlaylists", json!({})).await;
        let favorites = server
            .list("ListFavorites", json!({"parent": &player}))
            .await;
        let plays = server.list("ListPlays", json!({"parent": &player})).await;
        (
            server.list("ListPlayers", json!({})).await,
            playlists,
            favorites,
            plays,
        )
    };
    let before = all().await;
    assert_eq!(
        (
            before.0.len(),
            before.1.len(),
            before.2.len(),
            before.3.len()
        ),
        (1, 2, 1, 1)
    );
    let (profiles, away) = (
        server.folder().join("save/profiles"),
        server.folder().join("away"),
    );
    server
        .locked(|| fs::rename(&profiles, &away).unwrap())
        .await;
    server.read_small_folders().await;
    assert_eq!(all().await, before);
    // A disk that is not mounted is an empty folder.
    server.locked(|| fs::create_dir(&profiles).unwrap()).await;
    server.read_small_folders().await;
    assert_eq!(all().await, before);
    // The list of a sync tool can stay behind, and is no player.
    let ignored = profiles.join(".stignore");
    server
        .locked(|| fs::write(&ignored, "stats.bin").unwrap())
        .await;
    server.read_small_folders().await;
    assert_eq!(all().await, before);
    let issues = server.list("ListHealthIssues", json!({})).await;
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0]["problem"]["reason"], "STORAGE_FAILED");
    // Those for everybody are somewhere else, and still read.
    let file = server.folder().join("playlists/Mine.txt");
    let other = file.with_file_name("Other.txt");
    server.locked(|| fs::rename(file, other).unwrap()).await;
    server.read_small_folders().await;
    let names = all().await.1;
    let names = names.iter().map(|list| list["displayName"].as_str());
    let mut names = names.collect::<Vec<_>>();
    names.sort_unstable();
    assert_eq!(names, [Some("Mine"), Some("Other")]);

    server
        .locked(|| {
            fs::remove_file(&ignored).unwrap();
            fs::remove_dir(&profiles).unwrap();
            fs::rename(&away, &profiles).unwrap();
        })
        .await;
    server.read_small_folders().await;
    let after = all().await;
    assert_eq!((after.0, after.2, after.3), (before.0, before.2, before.3));
    // Also with the same times.
    let same = after.1.iter().filter(|list| before.1.contains(list));
    assert_eq!(same.count(), 1, "{:?}", after.1);
}
