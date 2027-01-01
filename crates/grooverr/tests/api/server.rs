//! What all methods share.

use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

use connectrpc::CodecFormat;
use grooverr::{
    library::refresh,
    server::{config::Config, start::start, work::Progress},
};
use reqwest::header::{AUTHORIZATION, COOKIE, ORIGIN};
use rusqlite::{Connection, types::Value};
use serde_json::{Value as Json, json};

use crate::support::{Client, PASSWORD, TestServer, config, new_server, songs::TestSong};

#[tokio::test]
async fn a_config_folder_that_is_read_only_is_named() {
    let folder = tempfile::tempdir().unwrap();
    let config = config(folder.path());
    let read_only = |yes| {
        let mut permissions = fs::metadata(folder.path()).unwrap().permissions();
        permissions.set_mode(if yes { 0o500 } else { 0o700 });
        fs::set_permissions(folder.path(), permissions).unwrap();
    };
    read_only(true);
    let error = start(Config {
        config_dir: folder.path().to_owned(),
        ..config
    })
    .await
    .unwrap_err();
    read_only(false);
    let expected = format!("cannot write in {} as the user ", folder.path().display());
    assert!(error.to_string().starts_with(&expected), "{error}");
}

#[tokio::test]
async fn ping_says_without_a_login_if_the_database_works() {
    let (running, _folder) = new_server().await;
    let ping = async || {
        let address = format!("http://{}/ping", running.address);
        let answer = reqwest::get(address).await.unwrap();
        (
            answer.status().as_u16(),
            answer.json::<Json>().await.unwrap(),
        )
    };
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(
        ping().await,
        (200, json!({"status": "OK", "version": version}))
    );

    let break_it = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute_batch("ALTER TABLE user RENAME TO broken")?;
        Ok(())
    };
    let nobody = grooverr::server::caller::Caller::server();
    running.app.db.write(&nobody, break_it).await.unwrap();
    assert_eq!(
        ping().await,
        (503, json!({"status": "ERROR", "version": version}))
    );
}

#[tokio::test]
async fn a_new_server_waits_for_its_first_user() {
    let (running, _folder) = new_server().await;
    let nobody = Client::new(&running);
    for (method, request) in [
        ("ListUsers", json!({})),
        (
            "CreateSession",
            json!({"parent": "users/admin", "session": {"password": PASSWORD}}),
        ),
    ] {
        assert_eq!(
            nobody.call(method, request).await.unwrap_err().reason,
            "NO_USER",
            "{method}"
        );
    }
    let failure = nobody
        .call("CreateUser", json!({"id": "admin", "user": {}}))
        .await
        .unwrap_err();
    assert_eq!(
        failure.reason, "INVALID_FIELD",
        "a first user without a password could not log in"
    );
    let user = nobody
        .call(
            "CreateUser",
            json!({"id": "admin", "user": {"password": PASSWORD}}),
        )
        .await
        .unwrap();
    assert_eq!(
        (user["role"].as_str(), user["displayName"].as_str()),
        (Some("ADMIN"), Some("admin"))
    );
    let failure = nobody
        .call(
            "CreateUser",
            json!({"id": "eve", "user": {"password": PASSWORD}}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_SIGNED_IN");
    running.stop().await.unwrap();
}

#[tokio::test]
async fn all_mistakes_are_in_one_error() {
    let server = TestServer::start().await;
    let request = json!({"id": "me", "usr": {}, "user": {"display_name": 5, "password": "short", "role": "ADMIN"}});
    let failure = server
        .admin()
        .call("CreateUser", request)
        .await
        .unwrap_err();
    let violations = failure.json["details"][1]["debug"]["fieldViolations"]
        .as_array()
        .unwrap()
        .iter();
    let fields = violations
        .map(|violation| violation["field"].as_str().unwrap())
        .collect::<Vec<_>>();
    // `role` is output only, so it is left out without a word (AEP-203).
    assert_eq!(
        fields,
        ["user.display_name", "usr", "user.password", "id"],
        "{failure}"
    );
    assert_eq!(failure.reason, "UNKNOWN_FIELD");
    assert_eq!(
        failure.json["details"][0]["debug"]["metadata"]["suggestion"],
        "user"
    );
}

#[tokio::test]
async fn both_forms_of_names_work() {
    let server = TestServer::start().await;
    for request in [
        json!({"path": "users/me", "user": {"display_name": "Ann"}, "update_mask": "display_name"}),
        json!({"path": "users/me", "user": {"displayName": "Bob"}, "updateMask": "displayName"}),
    ] {
        let name = request["user"]
            .as_object()
            .unwrap()
            .values()
            .next()
            .unwrap()
            .clone();
        assert_eq!(
            server.member().call("UpdateUser", request).await.unwrap()["displayName"],
            name
        );
    }
    // To name a field and leave it out empties it.
    let request = json!({"path": "users/me", "user": {}, "update_mask": "display_name"});
    assert_eq!(
        server.member().call("UpdateUser", request).await.unwrap()["displayName"],
        "member"
    );
}

#[tokio::test]
async fn binary_requests_work_too() {
    use buffa::Message;
    use grooverr_proto::v1::{GetUserRequest, User};

    let server = TestServer::start().await;
    let request = GetUserRequest {
        path: Some("users/me".to_owned()),
        ..GetUserRequest::default()
    };
    let answer = server
        .member()
        .send_bytes("GetUser", CodecFormat::Proto, request.encode_to_vec())
        .await;
    assert_eq!(
        User::decode_from_slice(&answer).unwrap().path.as_deref(),
        Some("users/member")
    );
}

#[tokio::test]
async fn lists_have_pages() {
    let server = TestServer::start().await;
    let mut token = String::new();
    let mut paths = Vec::new();
    loop {
        let page = json!({"max_page_size": 2, "page_token": token});
        let page = server.member().call("ListUsers", page).await.unwrap();
        assert_eq!(page["totalSize"], 3);
        paths.extend(
            page["results"]
                .as_array()
                .unwrap()
                .iter()
                .map(|user| user["path"].clone()),
        );
        token = page["nextPageToken"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if token.is_empty() {
            break;
        }
    }
    assert_eq!(paths, ["users/admin", "users/editor", "users/member"]);
    let failure = server
        .member()
        .call("ListUsers", json!({"page_token": "2-1-x"}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "INVALID_PAGE_TOKEN");
}

#[tokio::test]
async fn a_cookie_works_only_from_our_page() {
    let server = TestServer::start().await;
    let browser = server.nobody().log_in("users/admin", PASSWORD).await;
    browser
        .call("GetUser", json!({"path": "users/me"}))
        .await
        .unwrap();
    let other = browser.with(ORIGIN, "http://127.0.0.1:1");
    assert_eq!(
        other
            .call("GetUser", json!({"path": "users/me"}))
            .await
            .unwrap_err()
            .reason,
        "NOT_SIGNED_IN"
    );
}

#[tokio::test]
async fn logout_ends_the_session() {
    let server = TestServer::start().await;
    let browser = server.nobody().log_in("users/admin", PASSWORD).await;
    let current = json!({"path": "users/me/sessions/current"});
    let session = browser.call("GetSession", current.clone()).await.unwrap();
    assert!(
        session["path"]
            .as_str()
            .unwrap()
            .starts_with("users/admin/sessions/"),
        "{session}"
    );
    browser.call("DeleteSession", current).await.unwrap();
    assert_eq!(
        browser
            .call("ListUsers", json!({}))
            .await
            .unwrap_err()
            .reason,
        "NOT_SIGNED_IN"
    );
}

#[tokio::test]
async fn a_wrong_login_does_not_say_why() {
    let server = TestServer::start().await;
    for (user, password) in [
        ("admin", "wrong horse"),
        ("nobody", PASSWORD),
        ("member", PASSWORD),
    ] {
        let request = json!({"parent": format!("users/{user}"), "session": {"password": password}});
        assert_eq!(
            server
                .nobody()
                .call("CreateSession", request)
                .await
                .unwrap_err()
                .reason,
            "WRONG_PASSWORD"
        );
    }
    let wrong_cookie = server
        .nobody()
        .with(COOKIE, "grooverr_session=x")
        .with(ORIGIN, "http://127.0.0.1:1");
    assert_eq!(
        wrong_cookie
            .call("ListUsers", json!({}))
            .await
            .unwrap_err()
            .reason,
        "NOT_SIGNED_IN"
    );
}

fn reset_password(folder: &Path, user: &str) -> Result<String, String> {
    run(folder, &["reset-password", user])
}

/// Runs a command of the program, and gives its output, or else its error.
fn run(folder: &Path, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new(env!("CARGO_BIN_EXE_grooverr"))
        .args(arguments)
        .env("GROOVERR_CONFIG_DIR", folder.join("config"))
        .env("GROOVERR_DATA_DIR", folder)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    if output.status.success() {
        return Ok(text(output.stdout));
    }
    assert!(output.stdout.is_empty(), "a program would read a secret");
    Err(text(output.stderr))
}

#[tokio::test]
async fn players_ac15_an_admin_who_forgot_the_password_gets_back_in_while_the_server_runs() {
    let server = TestServer::start().await;
    let nobody = server.nobody();
    let browser = nobody.log_in("users/admin", PASSWORD).await;

    let error = reset_password(server.folder(), "adnim").unwrap_err();
    assert!(
        error.contains("There are: admin, editor, member"),
        "{error}"
    );
    browser.call("ListUsers", json!({})).await.unwrap();

    let output = reset_password(server.folder(), "admin").unwrap();
    let password = output.strip_suffix('\n').unwrap();
    assert_eq!(password.len(), 20, "only the password is in the output");
    let old = json!({"parent": "users/admin", "session": {"password": PASSWORD}});
    let failure = nobody.call("CreateSession", old).await.unwrap_err();
    assert_eq!(failure.reason, "WRONG_PASSWORD");
    let ended = browser.call("ListUsers", json!({})).await.unwrap_err();
    assert_eq!(ended.reason, "NOT_SIGNED_IN");
    let browser = nobody.log_in("users/admin", password).await;
    // A program goes on with its key, and the server can still write.
    server.call("ListUsers", json!({})).await;
    let own = json!({"path": "users/me", "user": {"password": PASSWORD}});
    browser.call("UpdateUser", own).await.unwrap();
    nobody.log_in("users/admin", PASSWORD).await;
}

#[tokio::test]
async fn first_library_ac2_an_agent_gets_a_key_on_the_server_while_it_runs() {
    let server = TestServer::start().await;
    let create = |user, name| run(server.folder(), &["create-api-key", user, name]);

    let output = create("admin", "Laptop agent").unwrap();
    let key = output.strip_suffix('\n').unwrap();
    assert!(key.starts_with("grv_") && !key.contains(char::is_whitespace));
    let agent = server
        .nobody()
        .with(AUTHORIZATION, &format!("Bearer {key}"));
    agent.call("ListDownloads", json!({})).await.unwrap();
    // It can download, and cannot manage users.
    let missing = json!({"path": "downloads/1"});
    let failure = agent.call("DeleteDownload", missing).await.unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");
    let user = json!({"id": "eve", "user": {}});
    let failure = agent.call("CreateUser", user).await.unwrap_err();
    assert_eq!(failure.reason, "ROLE_TOO_LOW");

    create("member", "Laptop agent").unwrap();
    let keys = server
        .list("ListApiKeys", json!({"parent": "users/member"}))
        .await;
    let made = keys.iter().find(|key| key["displayName"] == "Laptop agent");
    assert_eq!(made.unwrap()["role"], "MEMBER", "no more than its user");

    let error = create("admin", "Laptop agent").unwrap_err();
    assert!(error.contains("choose another name"), "{error}");
    let error = create("adnim", "Other agent").unwrap_err();
    assert!(
        error.contains("There are: admin, editor, member"),
        "{error}"
    );
    let error = create("admin", " ").unwrap_err();
    assert!(error.contains("must be one line"), "{error}");
}

#[tokio::test]
async fn a_new_password_needs_the_database_of_this_version() {
    let folder = tempfile::tempdir().unwrap();
    let error = reset_password(folder.path(), "admin").unwrap_err();
    assert!(error.contains("there is no database in"), "{error}");
    assert!(!folder.path().join("config").exists());

    let folder = TestServer::start().await.stop().await;
    let file = folder.path().join("config/grooverr.db");
    let version = || {
        let conn = Connection::open(&file).unwrap();
        conn.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .unwrap()
    };
    let newer = version() + 1;
    let conn = Connection::open(&file).unwrap();
    conn.pragma_update(None, "user_version", newer).unwrap();
    drop(conn);
    let error = reset_password(folder.path(), "admin").unwrap_err();
    assert!(
        error.contains("Use the program that the server runs"),
        "{error}"
    );
    assert_eq!(version(), newer);
}

#[tokio::test]
async fn all_is_there_after_a_restart() {
    let server = TestServer::start().await;
    let admin = server.admin().clone();
    let before = admin.call("ListUsers", json!({})).await.unwrap();
    let (running, _folder) = server.restart().await;
    let after = admin
        .at(&running)
        .call("ListUsers", json!({}))
        .await
        .unwrap();
    assert_eq!(before, after);
    running.stop().await.unwrap();
}

/// All rows of the tables that no file can give back.
fn lasting_rows(file: &Path) -> Vec<String> {
    let conn = Connection::open(file).unwrap();
    let mut rows = Vec::new();
    for table in [
        "user",
        "api_key",
        "session",
        "player_edit",
        "created",
        "activity",
        "activity_change",
    ] {
        let mut select = conn.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let columns = select.column_count();
        let mut found = select.query([]).unwrap();
        while let Some(row) = found.next().unwrap() {
            let values = (0..columns).map(|column| row.get::<_, Value>(column).unwrap());
            rows.push(format!("{table} {:?}", values.collect::<Vec<_>>()));
        }
    }
    rows
}

#[tokio::test]
async fn a_new_index_has_the_same_and_changes_nothing_lasting() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    let (player, _) = server.player("Ann", "users/member").await;
    let playlist = json!({"playlist": {"display_name": "Mine", "player": player}});
    let member = server.member().clone();
    member.call("CreatePlaylist", playlist).await.unwrap();
    let all = async |member: &Client| {
        let mut found = Vec::new();
        for (method, request) in [
            ("ListSongs", json!({"parent": "packs/-"})),
            ("ListCharts", json!({})),
            ("ListPacks", json!({})),
            ("ListPlayers", json!({})),
            ("ListPlaylists", json!({"view": "FULL"})),
        ] {
            found.push(member.call(method, request).await.unwrap());
        }
        found
    };
    let before = all(&member).await;

    // As after an update with other tables.
    let database = server.folder().join("config/grooverr.db");
    let folder = server.stop().await;
    let lasting = lasting_rows(&database);
    let conn = Connection::open(&database).unwrap();
    conn.execute("UPDATE index_version SET version = 'old'", [])
        .unwrap();
    drop(conn);
    let running = start(config(folder.path())).await.unwrap();
    refresh::run(&running.app, &Progress::default())
        .await
        .unwrap();
    running.app.read_small_folders().await.unwrap();
    assert_eq!(all(&member.at(&running)).await, before);
    running.stop().await.unwrap();
    assert_eq!(lasting_rows(&database), lasting);
}
