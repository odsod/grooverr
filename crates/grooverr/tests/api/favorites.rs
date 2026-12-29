//! Hearts, and the files that they are in.

use std::{collections::BTreeSet, fs, path::PathBuf};

use serde_json::{Value as Json, json};

use crate::{
    players::write_later,
    support::{TestServer, hash_of, songs::TestSong},
};

/// A server with a player and a chart.
struct ChartSetup {
    server: TestServer,
    player: String,
    folder: PathBuf,
    chart: String,
}

/// Starts a server with the player Ann and a song with one chart.
async fn with_chart() -> ChartSetup {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    let (_, chart) = server.song().await;
    ChartSetup {
        server,
        player,
        folder,
        chart,
    }
}

/// A call that adds a heart to a chart, as the member.
fn favorite(chart: &str) -> Json {
    json!({"parent": "players/me", "favorite": {"chart": chart}})
}

#[tokio::test]
async fn players_ac2_favorite_kept_after_game_write() {
    let setup = with_chart().await;
    let server = &setup.server;
    let hash = hash_of(&json!({"path": setup.chart})).to_owned();
    let made = server.call("CreateFavorite", favorite(&setup.chart)).await;
    let path = format!("{}/favorites/chart-{hash}", setup.player);
    assert_eq!(made["path"], path);
    let file = setup.folder.join("favorites.txt");
    assert_eq!(fs::read_to_string(&file).unwrap(), hash);
    let other = "aaaaaaaaaaaaaaaa";
    write_later(&file, format!("{other}\n"));
    server.read_small_folders().await;
    let expected = BTreeSet::from([hash.clone(), other.to_owned()]);
    assert_eq!(deadsync_judge::favorites(&setup.folder).charts, expected);
    let paths = server
        .list("ListFavorites", json!({"parent": "players/-"}))
        .await;
    let paths = paths
        .iter()
        .map(|favorite| favorite["path"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(paths.contains(&path.as_str()));
    assert!(paths.contains(&format!("{}/favorites/chart-{other}", setup.player).as_str()));
}

#[tokio::test]
async fn players_ac3_favorite_removed_in_game() {
    let setup = with_chart().await;
    let server = &setup.server;
    let made = server.call("CreateFavorite", favorite(&setup.chart)).await;
    write_later(&setup.folder.join("favorites.txt"), "");
    server.read_small_folders().await;
    let failure = server
        .call_err("GetFavorite", json!({"path": made["path"]}))
        .await;
    assert_eq!(failure.reason, "NOT_FOUND");
    assert!(deadsync_judge::favorites(&setup.folder).charts.is_empty());
    assert_eq!(
        server
            .list("ListFavorites", json!({"parent": "players/me"}))
            .await
            .len(),
        0
    );
}

#[tokio::test]
async fn players_ac7_heart_on_copies() {
    let server = TestServer::start().await;
    let (_, folder) = server.player("Ann", "users/member").await;
    let charts = vec![
        ("dance-single", "Hard", 7, "1000\n0100\n0010\n0001"),
        ("dance-single", "Easy", 3, "1001\n0000\n0000\n0000"),
    ];
    let song = TestSong::new("Song").with_charts(charts);
    for pack in ["PackA", "PackB"] {
        song.write(&server.packs().join(pack));
    }
    server.refresh().await;
    let charts = server.list("ListCharts", json!({})).await;
    assert_eq!(charts.len(), 2);
    let requests = charts
        .iter()
        .map(|chart| favorite(chart["path"].as_str().unwrap()))
        .collect::<Vec<_>>();
    let made = server
        .call(
            "BatchCreateFavorites",
            json!({"parent": "players/me", "requests": requests}),
        )
        .await;
    let ids = made["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|favorite| favorite["path"].clone())
        .collect::<Vec<_>>();
    let file = folder.join("favorites.txt");
    let mut hashes = charts.iter().map(hash_of).collect::<Vec<_>>();
    hashes.sort_unstable();
    assert_eq!(fs::read_to_string(&file).unwrap(), hashes.join("\n"));
    let liked = json!({
        "parent": "packs/-",
        "include_copies": true,
        "filter": "favorited_by(\"players/me\")"
    });
    assert_eq!(
        server.call("ListSongs", liked.clone()).await["totalSize"],
        2
    );
    server
        .call(
            "BatchDeleteFavorites",
            json!({"parent": "players/me", "paths": ids}),
        )
        .await;
    assert_eq!(fs::read_to_string(&file).unwrap(), "");
    assert_eq!(server.call("ListSongs", liked).await["totalSize"], 0);
}

/// An Editor can delete those of others, but only of the player that the call names.
#[tokio::test]
async fn a_batch_deletes_only_hearts_of_its_player() {
    let setup = with_chart().await;
    let server = &setup.server;
    let (editor, folder) = server.player("Eve", "users/editor").await;
    let mut hearts = Vec::new();
    for player in [&editor, &setup.player] {
        let heart = json!({"parent": player, "favorite": {"chart": setup.chart}});
        let made = server.editor().call("CreateFavorite", heart).await.unwrap();
        hearts.push(made["path"].clone());
    }
    for paths in [json!(hearts), json!([hearts[1]])] {
        let delete = json!({"parent": "players/me", "paths": paths});
        let failure = server.editor().call("BatchDeleteFavorites", delete).await;
        let failure = failure.unwrap_err();
        assert_eq!(failure.reason, "INVALID_FIELD", "{failure}");
    }
    for folder in [&folder, &setup.folder] {
        assert_eq!(deadsync_judge::favorites(folder).charts.len(), 1);
    }
    let own = json!({"parent": "players/me", "paths": [hearts[0]]});
    server
        .editor()
        .call("BatchDeleteFavorites", own)
        .await
        .unwrap();
    assert!(deadsync_judge::favorites(&folder).charts.is_empty());
}

#[tokio::test]
async fn pack_and_series_hearts_are_in_their_files() {
    let server = TestServer::start().await;
    let (_, folder) = server.player("Ann", "users/member").await;
    let pack = server.packs().join("Pack");
    TestSong::new("Song").write(&pack);
    fs::write(
        pack.join("Pack.ini"),
        "[Group]\nVersion=1\nSeries=Stamina\n",
    )
    .unwrap();
    server.refresh().await;
    let path = |item: &Json| item["path"].as_str().unwrap().to_owned();
    let pack = path(&server.list("ListPacks", json!({})).await[0]);
    let series = path(&server.list("ListSeries", json!({})).await[0]);
    for target in [json!({"pack": pack}), json!({"series": series})] {
        server
            .call(
                "CreateFavorite",
                json!({"parent": "players/me", "favorite": target}),
            )
            .await;
    }
    assert_eq!(
        fs::read_to_string(folder.join("favorited_packs.txt")).unwrap(),
        "Pack"
    );
    assert_eq!(
        fs::read_to_string(folder.join("favorited_series.txt")).unwrap(),
        "Stamina"
    );
}

#[tokio::test]
async fn a_favorite_file_that_cannot_be_read_keeps_its_hearts() {
    let setup = with_chart().await;
    let server = &setup.server;
    let made = server.call("CreateFavorite", favorite(&setup.chart)).await;
    let path = made["path"].clone();
    let hash = hash_of(&json!({"path": setup.chart})).to_owned();
    let file = setup.folder.join("favorites.txt");
    fs::write(&file, [0xff, 0xfe]).unwrap();
    server.read_small_folders().await;
    let favorites = server
        .list("ListFavorites", json!({"parent": "players/me"}))
        .await;
    assert_eq!(favorites.len(), 1);
    assert_eq!(favorites[0]["path"], path);
    let player_answer = server
        .call("GetPlayer", json!({"path": "players/me"}))
        .await;
    assert_eq!(player_answer["problems"][0]["reason"], "INVALID_FILE");
    let file_name = file.display().to_string();
    assert_eq!(player_answer["problems"][0]["file"], file_name);

    fs::write(&file, hash).unwrap();
    server.read_small_folders().await;
    let favorites = server
        .list("ListFavorites", json!({"parent": setup.player}))
        .await;
    assert_eq!(favorites.len(), 1);
    assert_eq!(favorites[0]["path"], path);
    let player_answer = server
        .call("GetPlayer", json!({"path": "players/me"}))
        .await;
    assert_eq!(player_answer["problems"], Json::Null);
}
