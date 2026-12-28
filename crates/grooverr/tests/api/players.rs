//! Users, and what they may do.

use serde_json::{Value as Json, json};

use crate::support::{PASSWORD, TestServer};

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
        "",
        "not built yet"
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
    let access = json!({"path": "users/member/access", "user_access": {"player": "players/ann-1"}});
    assert_eq!(
        server
            .admin()
            .call("UpdateUserAccess", access.clone())
            .await
            .unwrap_err()
            .reason,
        "NOT_FOUND"
    );
    server
        .insert(
            "INSERT INTO player (path, folder, file_time, display_name, update_time)
                VALUES ('players/ann-1', 'ann', '', 'Ann', '')",
        )
        .await;
    server
        .admin()
        .call("UpdateUserAccess", access)
        .await
        .unwrap();
    let me = json!({"path": "users/me"});
    let user = server.member().call("GetUser", me.clone()).await.unwrap();
    assert_eq!(
        (&user["player"], &user["problems"]),
        (&json!("players/ann-1"), &Json::Null)
    );

    server.insert("DELETE FROM player").await;
    let user = server.member().call("GetUser", me).await.unwrap();
    assert_eq!(
        (&user["player"], &user["problems"][0]["reason"]),
        (&Json::Null, &json!("PLAYER_MISSING"))
    );
    let failure = server
        .member()
        .call("GetPlayer", json!({"path": "players/me"}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");
}
