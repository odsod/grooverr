//! Activity: what calls changed, and who sees which (ADR-0012, ADR-0021).

use reqwest::header::AUTHORIZATION;
use serde_json::{Value as Json, json};

use crate::support::{Client, PASSWORD, TestServer};

async fn list(client: &Client, request: Json) -> Vec<Json> {
    let answer = client.call("ListActivities", request).await.unwrap();
    answer["results"].as_array().cloned().unwrap_or_default()
}

async fn filtered(client: &Client, filter: &str) -> Vec<Json> {
    list(client, json!({"filter": filter, "max_page_size": 1000})).await
}

async fn newest(server: &TestServer) -> Json {
    let request = json!({"max_page_size": 1, "view": "FULL"});
    let mut found = list(server.admin(), request).await;
    found.remove(0)
}

async fn create_playlist(client: &Client, name: &str) -> String {
    let request = json!({"playlist": {"display_name": name}});
    let answer = client.call("CreatePlaylist", request).await.unwrap();
    answer["path"].as_str().unwrap().to_owned()
}

/// A user with their own login and key, and the activity paths of that login and key.
async fn ann_with_key(server: &TestServer) -> (Client, String, String) {
    let user = json!({"id": "ann", "user": {"password": PASSWORD}});
    server.admin().call("CreateUser", user).await.unwrap();
    let ann = server.nobody().log_in("users/ann", PASSWORD).await;
    let key = json!({"parent": "users/ann", "api_key": {"display_name": "Agent"}});
    ann.call("CreateApiKey", key).await.unwrap();
    let activities = filtered(server.admin(), "user == \"users/ann\"").await;
    let path = |method: &str| -> String {
        let found = activities.iter().find(|a| a["method"] == method).unwrap();
        found["path"].as_str().unwrap().to_owned()
    };
    (ann, path("CreateSession"), path("CreateApiKey"))
}

#[tokio::test]
async fn activity_visibility_own_keys_and_logins() {
    let server = TestServer::start().await;
    let (member, editor, admin) = (server.member(), server.editor(), server.admin());

    let playlist_path = create_playlist(member, "Public").await;
    let library = server.list("ListLibraries", json!({})).await[0]["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let refresh = json!({"path": library});
    member.call("RefreshLibrary", refresh).await.unwrap();
    let (ann, session, key) = ann_with_key(&server).await;

    for client in [member, editor] {
        let filter = format!("changes.exists(c, c.resource == \"{playlist_path}\")");
        assert_eq!(filtered(client, &filter).await.len(), 1);
        let refreshed = filtered(client, "method == \"RefreshLibrary\"").await;
        assert_eq!(refreshed[0]["changeCount"], 0);
        assert!(refreshed[0].get("changes").is_none());
    }

    for path in [&session, &key] {
        let request = json!({"path": path});
        let got = ann.call("GetActivity", request.clone()).await.unwrap();
        assert_eq!(got["view"], "FULL");
        for client in [member, editor] {
            let call = client.call("GetActivity", request.clone()).await;
            assert_eq!(call.unwrap_err().reason, "NOT_FOUND");
        }
    }
    assert!(filtered(&ann, "user == \"users/ann\"").await.len() >= 2);
    for client in [member, editor] {
        assert_eq!(filtered(client, "user == \"users/ann\"").await.len(), 0);
    }
    assert!(filtered(admin, "user == \"users/ann\"").await.len() >= 2);
    let filter = "changes.exists(c, c.resource.startsWith(\"users/member/api-keys/\"))";
    assert_eq!(filtered(member, filter).await.len(), 1);
    assert_eq!(filtered(editor, filter).await.len(), 0);
}

#[tokio::test]
async fn activity_shows_views_and_keeps_history() {
    let server = TestServer::start().await;
    let (member, admin) = (server.member(), server.admin());

    let old_path = create_playlist(member, "View One").await;
    let created = newest(&server).await;
    let created_path = created["path"].as_str().unwrap().to_owned();

    let rename = json!({"path": old_path, "display_name": "View Two"});
    let renamed = member.call("RenamePlaylist", rename).await.unwrap();
    let new_path = renamed["path"].as_str().unwrap().to_owned();
    let update = newest(&server).await;
    assert_eq!(
        update["changes"],
        json!([{
            "displayName": "View Two",
            "type": "UPDATE",
            "resource": new_path,
            "fields": ["display_name"],
        }])
    );

    let filter = format!("changes.exists(c, c.resource == \"{new_path}\")");
    let request = json!({"filter": filter});
    let basic = member
        .call("ListActivities", request.clone())
        .await
        .unwrap();
    let activity = &basic["results"][0];
    assert_eq!(activity["view"], "BASIC");
    assert_eq!(activity["changeCount"], 1);
    assert!(activity.get("changes").is_none());
    let path = activity["path"].as_str().unwrap().to_owned();
    let full_request = json!({"filter": filter, "view": "FULL"});
    let full = member.call("ListActivities", full_request).await.unwrap();
    assert_eq!(full["results"][0]["changes"], update["changes"]);
    let request = json!({"path": path});
    let got = member.call("GetActivity", request).await.unwrap();
    assert_eq!(got["view"], "FULL");
    assert_eq!(got["changes"], update["changes"]);

    let delete = json!({"path": new_path});
    member.call("DeletePlaylist", delete).await.unwrap();
    let deleted = newest(&server).await;
    assert_eq!(
        deleted["changes"],
        json!([{
            "displayName": "View Two",
            "type": "DELETE",
            "resource": new_path,
        }])
    );
    let request = json!({"path": created_path});
    let old = admin.call("GetActivity", request).await.unwrap();
    assert_eq!(old["changes"][0]["resource"], old_path);
    assert_eq!(old["changes"][0]["displayName"], "View One");

    let mine = filtered(member, "user == \"users/me\" && change_count > 0").await;
    let named = filtered(member, "user == \"users/member\" && change_count > 0").await;
    assert_eq!(mine, named);
    assert!(mine.len() >= 3);

    let key = json!({"parent": "users/member", "api_key": {"display_name": "Agent"}});
    let key = member.call("CreateApiKey", key).await.unwrap();
    let key_path = key["path"].as_str().unwrap().to_owned();
    let key_id = key_path.rsplit('/').next().unwrap().to_owned();
    let secret = format!("Bearer {}", key["secretValue"].as_str().unwrap());
    let agent = Client::new(&server.running).with(AUTHORIZATION, &secret);
    create_playlist(&agent, "Agent List").await;
    let me = format!("api_key == \"users/me/api-keys/{key_id}\"");
    let real = format!("api_key == \"{key_path}\"");
    let via_me = filtered(member, &me).await;
    assert_eq!(via_me, filtered(member, &real).await);
    assert_eq!(via_me.len(), 1);

    server.nobody().log_in("users/admin", PASSWORD).await;
    let programs = filtered(admin, "api_key != null").await;
    assert!(!programs.is_empty() && programs.iter().all(|a| a.get("apiKey").is_some()));
    let browsers = filtered(admin, "api_key == null").await;
    assert!(!browsers.is_empty() && browsers.iter().all(|a| a.get("apiKey").is_none()));
}

#[tokio::test]
async fn activity_list_newest_first_and_pages() {
    let server = TestServer::start().await;
    let member = server.member();
    let mut made = Vec::new();
    for index in 1..=5 {
        made.push(create_playlist(member, &format!("Page {index}")).await);
    }
    let filter = "user == \"users/me\" && changes.exists(c, c.resource.startsWith(\"playlists/\")) \
                  && change_count > 0";
    let mut token = String::new();
    let mut seen = Vec::new();
    let mut pages = 0;
    loop {
        let request = json!({
            "filter": filter,
            "max_page_size": 2,
            "page_token": token,
            "view": "FULL",
        });
        let page = member.call("ListActivities", request).await.unwrap();
        assert_eq!(page["totalSize"], 5);
        for activity in page["results"].as_array().unwrap() {
            let change = &activity["changes"][0];
            assert_eq!(change["type"], "CREATE");
            seen.push(change["resource"].as_str().unwrap().to_owned());
        }
        pages += 1;
        token = page["nextPageToken"].as_str().unwrap_or("").to_owned();
        if token.is_empty() {
            break;
        }
    }
    assert_eq!(pages, 3);
    made.reverse();
    assert_eq!(seen, made);
}
