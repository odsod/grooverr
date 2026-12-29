//! Hearts, and the files that they are in.

use std::{collections::BTreeSet, fs};

use serde_json::json;

use crate::{
    players::write_later,
    support::{TestServer, songs::TestSong},
};

async fn with_chart() -> (TestServer, String, std::path::PathBuf, String) {
    let server = TestServer::start().await;
    let (player, folder) = server.player("Ann", "users/member").await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    let chart = server.list("ListCharts", json!({})).await;
    let chart = chart[0]["path"].as_str().unwrap().to_owned();
    (server, player, folder, chart)
}

fn hash_of(chart: &str) -> &str {
    chart.strip_prefix("charts/").unwrap()
}

#[tokio::test]
async fn players_ac2_favorite_kept_after_game_write() {
    let (server, player, folder, chart) = with_chart().await;
    let hash = hash_of(&chart);
    let member = server.member();
    let made = member
        .call(
            "CreateFavorite",
            json!({"parent": "players/me", "favorite": {"chart": chart}}),
        )
        .await
        .unwrap();
    assert_eq!(
        made["path"],
        json!(format!("{player}/favorites/chart-{hash}"))
    );
    assert!(made["createTime"].is_string());
    assert_eq!(
        fs::read_to_string(folder.join("favorites.txt")).unwrap(),
        hash
    );
    assert_eq!(
        deadsync_judge::favorites(&folder).charts,
        BTreeSet::from([hash.to_owned()])
    );

    // The game writes its whole list: another heart, and not the one that grooverr set.
    let other = "aaaaaaaaaaaaaaaa";
    write_later(&folder.join("favorites.txt"), &format!("{other}\n"));
    server.read_small_folders().await;

    let mut expected = [hash.to_owned(), other.to_owned()];
    expected.sort();
    assert_eq!(
        fs::read_to_string(folder.join("favorites.txt")).unwrap(),
        expected.join("\n")
    );
    assert_eq!(
        deadsync_judge::favorites(&folder).charts,
        expected.iter().cloned().collect()
    );
    let favorites = server
        .list("ListFavorites", json!({"parent": "players/-"}))
        .await;
    let paths = favorites
        .iter()
        .map(|favorite| favorite["path"].as_str().unwrap().to_owned())
        .collect::<BTreeSet<_>>();
    assert!(paths.contains(&format!("{player}/favorites/chart-{hash}")));
    assert!(paths.contains(&format!("{player}/favorites/chart-{other}")));
}

#[tokio::test]
async fn players_ac3_favorite_removed_in_game() {
    let (server, _player, folder, chart) = with_chart().await;
    let member = server.member();
    let made = member
        .call(
            "CreateFavorite",
            json!({"parent": "players/me", "favorite": {"chart": chart}}),
        )
        .await
        .unwrap();
    // The game writes the empty list, so our edit is the only difference.
    write_later(&folder.join("favorites.txt"), "");
    server.read_small_folders().await;

    let failure = member
        .call("GetFavorite", json!({"path": made["path"]}))
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");
    assert_eq!(
        deadsync_judge::favorites(&folder).charts,
        BTreeSet::<String>::new()
    );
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
    let song = TestSong {
        title: "Song",
        artist: "Tester",
        charts: vec![
            ("dance-single", "Hard", 7, "1000\n0100\n0010\n0001"),
            ("dance-single", "Easy", 3, "1001\n0000\n0000\n0000"),
        ],
    };
    for pack in ["PackA", "PackB"] {
        song.write(&server.packs().join(pack));
    }
    server.refresh().await;
    let charts = server.list("ListCharts", json!({})).await;
    let charts = charts
        .iter()
        .map(|chart| chart["path"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(charts.len(), 2);
    let requests = charts
        .iter()
        .map(|chart| json!({"parent": "players/me", "favorite": {"chart": chart}}))
        .collect::<Vec<_>>();
    let made = server
        .member()
        .call(
            "BatchCreateFavorites",
            json!({"parent": "players/me", "requests": requests}),
        )
        .await
        .unwrap();
    let favorites = made["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|favorite| favorite["path"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(favorites.len(), 2);
    let mut hashes = charts
        .iter()
        .map(|chart| hash_of(chart).to_owned())
        .collect::<Vec<_>>();
    hashes.sort();
    assert_eq!(
        fs::read_to_string(folder.join("favorites.txt")).unwrap(),
        hashes.join("\n")
    );
    let liked = json!({"parent": "packs/-", "include_copies": true, "filter": "favorited_by(\"players/me\")"});
    assert_eq!(
        server.member().call("ListSongs", liked).await.unwrap()["totalSize"],
        2
    );

    server
        .member()
        .call(
            "BatchDeleteFavorites",
            json!({"parent": "players/me", "paths": favorites}),
        )
        .await
        .unwrap();
    assert_eq!(
        fs::read_to_string(folder.join("favorites.txt")).unwrap(),
        ""
    );
    let liked = json!({"parent": "packs/-", "include_copies": true, "filter": "favorited_by(\"players/me\")"});
    assert_eq!(
        server.member().call("ListSongs", liked).await.unwrap()["totalSize"],
        0
    );
    assert_eq!(
        deadsync_judge::favorites(&folder).charts,
        BTreeSet::<String>::new()
    );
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
    let packs = server.list("ListPacks", json!({})).await;
    let pack_path = packs[0]["path"].as_str().unwrap().to_owned();
    let series = server.list("ListSeries", json!({})).await;
    let series_path = series[0]["path"].as_str().unwrap().to_owned();

    let member = server.member();
    for favorite in [json!({"pack": pack_path}), json!({"series": series_path})] {
        member
            .call(
                "CreateFavorite",
                json!({"parent": "players/me", "favorite": favorite}),
            )
            .await
            .unwrap();
    }
    assert_eq!(
        fs::read_to_string(folder.join("favorited_packs.txt")).unwrap(),
        "Pack"
    );
    assert_eq!(
        fs::read_to_string(folder.join("favorited_series.txt")).unwrap(),
        "Stamina"
    );
    let judged = deadsync_judge::favorites(&folder);
    assert_eq!(judged.packs, BTreeSet::from(["Pack".to_owned()]));
    assert_eq!(judged.series, BTreeSet::from(["Stamina".to_owned()]));
    let favorites = server
        .list(
            "ListFavorites",
            json!({"parent": "players/me", "filter": "type == \"SERIES\""}),
        )
        .await;
    assert_eq!(favorites[0]["displayName"], "Stamina");
    assert_eq!(favorites[0]["series"], series_path);
    let packs = server
        .list(
            "ListPacks",
            json!({"filter": "favorited_by(\"players/me\")"}),
        )
        .await;
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0]["path"], json!(pack_path));
}

#[tokio::test]
async fn a_batch_that_fails_changes_nothing() {
    let (server, player, folder, chart) = with_chart().await;
    let member = server.member();
    let gone = "charts/0000000000000000";
    let requests = json!([
        {"parent": "players/me", "favorite": {"chart": chart}},
        {"parent": "players/me", "favorite": {"chart": gone}},
    ]);
    let failure = member
        .call(
            "BatchCreateFavorites",
            json!({"parent": "players/me", "requests": requests}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");
    assert!(!folder.join("favorites.txt").exists());
    assert_eq!(
        server
            .list("ListFavorites", json!({"parent": "players/me"}))
            .await
            .len(),
        0
    );

    let made = member
        .call(
            "CreateFavorite",
            json!({"parent": "players/me", "favorite": {"chart": chart}}),
        )
        .await
        .unwrap();
    let before = fs::read(folder.join("favorites.txt")).unwrap();
    let paths = json!([
        made["path"],
        format!("{player}/favorites/chart-0000000000000000")
    ]);
    let failure = member
        .call(
            "BatchDeleteFavorites",
            json!({"parent": "players/me", "paths": paths}),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.reason, "NOT_FOUND");
    assert_eq!(fs::read(folder.join("favorites.txt")).unwrap(), before);
    assert_eq!(
        server
            .list("ListFavorites", json!({"parent": "players/me"}))
            .await
            .len(),
        1
    );
}

#[tokio::test]
async fn a_favorite_file_that_cannot_be_read_is_a_problem() {
    let (server, _, folder, _) = with_chart().await;
    fs::write(folder.join("favorites.txt"), [0xff, 0xfe]).unwrap();
    server.read_small_folders().await;
    let player = server
        .member()
        .call("GetPlayer", json!({"path": "players/me"}))
        .await
        .unwrap();
    assert_eq!(player["problems"][0]["reason"], json!("INVALID_FILE"));
    assert_eq!(
        player["problems"][0]["file"],
        json!(folder.join("favorites.txt").display().to_string())
    );
    assert_eq!(
        server
            .list("ListFavorites", json!({"parent": "players/me"}))
            .await
            .len(),
        0
    );
}
