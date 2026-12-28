//! Tests that read the schema (ADR-0029). They hold for each method, also for one that is added later.

use std::collections::BTreeSet;

use grooverr::server::schema::{Access, Schema};
use grooverr_proto::v1::Role;
use serde_json::{Value as Json, json};

use crate::support::{Client, PASSWORD, TestServer};

/// The methods that write and are not built yet. This list only gets shorter.
const NOT_BUILT: [&str; 33] = [
    "AddPlaylistSong",
    "BatchAddPlaylistSongs",
    "BatchCreateFavorites",
    "BatchDeleteFavorites",
    "BatchRemovePlaylistSongs",
    "CreateCourse",
    "CreateDownload",
    "CreateFavorite",
    "CreateLibrary",
    "CreatePlayer",
    "CreatePlaylist",
    "CreateProjection",
    "DeleteCourse",
    "DeleteDownload",
    "DeleteFavorite",
    "DeleteLibrary",
    "DeletePack",
    "DeletePlaylist",
    "DeleteProjection",
    "DeleteSong",
    "RefreshLibrary",
    "RefreshProjection",
    "RemovePlaylistSong",
    "RenamePlaylist",
    "RetryDownload",
    "TestIndexer",
    "UpdateCourse",
    "UpdateIndexer",
    "UpdatePack",
    "UpdatePlayer",
    "UpdatePlaylist",
    "UpdateProjection",
    "UpdateSong",
];

#[tokio::test]
async fn every_method_refuses_nobody() {
    let server = TestServer::start().await;
    let nobody = server.nobody();
    for method in Schema::load().unwrap().methods().values() {
        if method.access != Access::Public {
            let failure = nobody.call(&method.name, json!({})).await.unwrap_err();
            assert_eq!(
                failure.reason, "NOT_SIGNED_IN",
                "{}: {failure}",
                method.name
            );
        }
    }
}

#[tokio::test]
async fn every_method_refuses_an_unknown_field() {
    let server = TestServer::start().await;
    for method in Schema::load().unwrap().methods().values() {
        let failure = server
            .admin()
            .call(&method.name, json!({"nope": 1}))
            .await
            .unwrap_err();
        assert_eq!(
            failure.reason, "UNKNOWN_FIELD",
            "{}: {failure}",
            method.name
        );
    }
}

#[tokio::test]
async fn every_method_refuses_a_low_role() {
    let server = TestServer::start().await;
    // So that there is a playlist of somebody else.
    server
        .insert(
            "INSERT INTO player (id, path, folder, file_time, display_name, update_time)
                VALUES (1, 'players/other-1', 'other', '', 'Other', '');
            INSERT INTO playlist (path, player, display_name, file, file_time, etag, update_time)
                VALUES ('playlists/other-1', 1, 'Other', 'other', '', '', '');",
        )
        .await;
    let below = |role: Role| -> Option<&Client> {
        match role {
            Role::ADMIN => Some(server.editor()),
            Role::EDITOR => Some(server.member()),
            Role::MEMBER | Role::ROLE_UNSPECIFIED => None,
        }
    };
    for method in Schema::load().unwrap().methods().values() {
        let Access::Role { own, others } = method.access else {
            continue;
        };
        let answers = [
            // The role is checked before the request is read, so an empty one is enough.
            match below(own) {
                Some(client) => Some(client.call(&method.name, json!({})).await),
                None => None,
            },
            match below(others) {
                Some(client) if own != others => Some(
                    client
                        .call(&method.name, of_somebody_else(&method.name))
                        .await,
                ),
                _ => None,
            },
        ];
        for answer in answers.into_iter().flatten() {
            let failure = answer.unwrap_err();
            assert_eq!(failure.reason, "ROLE_TOO_LOW", "{}: {failure}", method.name);
        }
    }
}

/// A request that fits the rules, about what `users/admin` or `players/other-1` has.
fn of_somebody_else(method: &str) -> Json {
    let song = "packs/a-1/songs/b-2";
    let (key, session) = ("users/admin/api-keys/a-1", "users/admin/sessions/1");
    let (playlist, player, favorite) = (
        "playlists/other-1",
        "players/other-1",
        "players/other-1/favorites/a-1",
    );
    match method {
        "GetApiKey" | "DeleteApiKey" => json!({"path": key}),
        "ListApiKeys" => json!({"parent": "users/-"}),
        "CreateApiKey" => json!({"parent": "users/admin", "api_key": {"display_name": "Mine"}}),
        "GetSession" | "DeleteSession" => json!({"path": session}),
        "ListSessions" => json!({"parent": "users/admin"}),
        "UpdateUser" => json!({"path": "users/admin", "user": {"display_name": "Mine"}}),
        "UpdatePlayer" => json!({"path": player, "player": {"display_name": "Mine"}}),
        "CreateFavorite" => {
            json!({"parent": player, "favorite": {"chart": "charts/4084bc61acb512d3"}})
        }
        "BatchCreateFavorites" => {
            json!({"parent": player, "requests": [{"parent": player, "favorite": {"chart": "charts/4084bc61acb512d3"}}]})
        }
        "DeleteFavorite" => json!({"path": favorite}),
        "BatchDeleteFavorites" => json!({"parent": player, "paths": [favorite]}),
        "CreatePlaylist" => json!({"playlist": {"display_name": "Mine", "player": player}}),
        "UpdatePlaylist" => {
            json!({"path": playlist, "playlist": {"display_name": "Mine", "etag": "x"}})
        }
        "RenamePlaylist" => json!({"path": playlist, "display_name": "Mine"}),
        "DeletePlaylist" => json!({"path": playlist}),
        "AddPlaylistSong" | "RemovePlaylistSong" => json!({"path": playlist, "song": song}),
        "BatchAddPlaylistSongs" | "BatchRemovePlaylistSongs" => {
            json!({"path": playlist, "requests": [{"path": playlist, "song": song}]})
        }
        method => {
            panic!("{method} depends on the owner: say here how to call it for somebody else")
        }
    }
}

#[tokio::test]
async fn every_write_makes_an_activity() {
    let server = TestServer::start().await;
    let browser = server.nobody().log_in("users/admin", PASSWORD).await;
    let key = json!({"parent": "users/ann", "api_key": {"display_name": "Agent"}});
    let calls = [
        (
            "CreateSession",
            json!({"parent": "users/admin", "session": {"password": PASSWORD}}),
        ),
        (
            "DeleteSession",
            json!({"path": "users/me/sessions/current"}),
        ),
        ("CreateUser", json!({"id": "ann", "user": {}})),
        (
            "UpdateUser",
            json!({"path": "users/ann", "user": {"display_name": "Ann"}}),
        ),
        // Nothing is different after this one, and it counts too.
        (
            "UpdateUserAccess",
            json!({"path": "users/ann/access", "user_access": {"role": "MEMBER"}}),
        ),
        ("CreateApiKey", key.clone()),
        ("DeleteApiKey", Json::Null),
        ("DeleteUser", json!({"path": "users/ann"})),
    ];
    let mut path = Json::Null;
    for (method, request) in &calls {
        let client = if *method == "DeleteSession" {
            &browser
        } else {
            server.admin()
        };
        let request = if request.is_null() {
            json!({"path": path})
        } else {
            request.clone()
        };
        let before = server.activity().await.len();
        path = client.call(method, request).await.unwrap()["path"].clone();
        assert_eq!(server.activity().await[before..], [*method]);
    }

    let schema = Schema::load().unwrap();
    let methods = schema.methods().into_values();
    let writes = methods
        .filter(|method| method.writes)
        .map(|method| method.name.as_str())
        .collect::<BTreeSet<_>>();
    let known = calls
        .iter()
        .map(|(method, _)| *method)
        .chain(NOT_BUILT)
        .collect();
    assert_eq!(writes, known);
}
