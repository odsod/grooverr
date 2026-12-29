//! Hearts, and the files that they are in.

use std::{collections::BTreeSet, fs};

use serde_json::{Value as Json, json};

use crate::{
    players::write_later,
    support::{TestServer, hash_of, songs::TestSong},
};

async fn with_chart() -> (TestServer, String, std::path::PathBuf, String) {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    let (_, chart) = server.song().await;
    (server, player, folder, chart)
}

fn favorite(chart: &str) -> Json {
    json!({"parent": "players/me", "favorite": {"chart": chart}})
}

#[tokio::test]
async fn players_ac2_favorite_kept_after_game_write() {
    let (server, player, folder, chart) = with_chart().await;
    let hash = hash_of(&json!({"path": chart})).to_owned();
    let made = server.call("CreateFavorite", favorite(&chart)).await;
    let path = format!("{player}/favorites/chart-{hash}");
    assert_eq!(made["path"], path);
    let file = folder.join("favorites.txt");
    assert_eq!(fs::read_to_string(&file).unwrap(), hash);
    let other = "aaaaaaaaaaaaaaaa";
    write_later(&file, &format!("{other}\n"));
    server.read_small_folders().await;
    let expected = BTreeSet::from([hash.clone(), other.to_owned()]);
    assert_eq!(deadsync_judge::favorites(&folder).charts, expected);
    let paths = server
        .list("ListFavorites", json!({"parent": "players/-"}))
        .await;
    let paths = paths
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(paths.contains(&path.as_str()));
    assert!(paths.contains(&format!("{player}/favorites/chart-{other}").as_str()));
}

#[tokio::test]
async fn players_ac3_favorite_removed_in_game() {
    let (server, _, folder, chart) = with_chart().await;
    let made = server.call("CreateFavorite", favorite(&chart)).await;
    write_later(&folder.join("favorites.txt"), "");
    server.read_small_folders().await;
    let failure = server
        .call_err("GetFavorite", json!({"path": made["path"]}))
        .await;
    assert_eq!(failure.reason, "NOT_FOUND");
    assert!(deadsync_judge::favorites(&folder).charts.is_empty());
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
        .map(|c| favorite(c["path"].as_str().unwrap()))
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
        .map(|f| f["path"].clone())
        .collect::<Vec<_>>();
    let file = folder.join("favorites.txt");
    let mut hashes = charts.iter().map(hash_of).collect::<Vec<_>>();
    hashes.sort_unstable();
    assert_eq!(fs::read_to_string(&file).unwrap(), hashes.join("\n"));
    let liked = json!({"parent": "packs/-", "include_copies": true, "filter": "favorited_by(\"players/me\")"});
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
async fn a_favorite_file_that_cannot_be_read_is_a_problem() {
    let (server, _, folder, _) = with_chart().await;
    fs::write(folder.join("favorites.txt"), [0xff, 0xfe]).unwrap();
    server.read_small_folders().await;
    let player = server
        .call("GetPlayer", json!({"path": "players/me"}))
        .await;
    assert_eq!(player["problems"][0]["reason"], "INVALID_FILE");
    let file = folder.join("favorites.txt").display().to_string();
    assert_eq!(player["problems"][0]["file"], file);
}
