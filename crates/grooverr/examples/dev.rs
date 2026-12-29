//! `mise run dev`: a server with test data in a temporary folder, to see it work.
#![expect(clippy::unwrap_used, reason = "it uses the server of the tests")]
#![expect(dead_code, reason = "the tests use more of it")]

#[path = "../tests/api/support/mod.rs"]
mod support;

use reqwest::header::AUTHORIZATION;
use serde_json::json;
use support::{Client, PASSWORD, TestServer, songs::TestSong};

#[tokio::main]
async fn main() {
    let server = TestServer::start().await;
    let packs = &server.running.app.config.packs_dir;
    for title in ["First Song", "Second Song"] {
        TestSong::new(title).write(&packs.join("Test Pack"));
    }
    server.refresh().await;
    server.player("Ann", "users/member").await;
    let songs = server.list(
        "ListSongs",
        json!({"parent": "packs/-", "include_copies": true}),
    );
    let entries = songs
        .await
        .into_iter()
        .map(|song| json!({"song": song["path"]}));
    let sections = json!([{"display_name": "Warm up", "entries": entries.collect::<Vec<_>>()}]);
    let playlist = json!({"playlist": {"display_name": "First Steps", "player": "players/me", "sections": sections}});
    server
        .member()
        .call("CreatePlaylist", playlist)
        .await
        .unwrap();
    let address = server.running.address;
    println!("Server:  http://{address}");
    println!("Folder:  {}", packs.parent().unwrap().display());
    println!("Login:   admin, {PASSWORD}");
    for (role, client) in [
        ("Admin", server.admin()),
        ("Editor", server.editor()),
        ("Member", server.member()),
    ] {
        println!("{role}: {}", key_of(client));
    }
    println!(
        "Try:     curl http://{address}/grooverr.v1.SongService/ListSongs -H 'Content-Type: application/json' \
         -H 'Authorization: {}' -d '{{\"parent\": \"packs/-\"}}'",
        key_of(server.member())
    );
    println!("Ctrl-C stops it and deletes the folder.");
    tokio::signal::ctrl_c().await.unwrap();
}

/// Such as `Bearer grv_...`.
fn key_of(client: &Client) -> &str {
    client.headers[AUTHORIZATION].to_str().unwrap()
}
