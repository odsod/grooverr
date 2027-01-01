//! What a chart plays like (ADR-0043).

use grooverr::{
    library::refresh,
    server::{start::start, work::Progress},
};
use rusqlite::Connection;
use serde_json::{Value as Json, json};

use crate::support::{TestServer, config, songs::TestSong};

/// 60 seconds of these rows, with so many in a measure of two seconds.
fn steps(rows: &[&str], in_measure: usize) -> &'static str {
    let rows = rows.iter().copied().cycle().take(in_measure * 30);
    let rows = rows.collect::<Vec<_>>();
    let measures = rows.chunks(in_measure).map(|measure| measure.join("\n"));
    measures.collect::<Vec<_>>().join("\n,\n").leak()
}

const STREAM: &[&str] = &["1000", "0100", "0010", "0001"];

/// "Stream" plays like 10.9, "Brackets" like 13.3, "Calm" like 8.0, and the others have no rating.
async fn server_with_charts() -> TestServer {
    let server = TestServer::start().await;
    let doubles = &["10000000", "01000000", "00100000", "00010000"];
    for (title, steps_type, arrows) in [
        ("Stream", "dance-single", steps(STREAM, 16)),
        ("Brackets", "dance-single", steps(&["1100", "0011"], 16)),
        (
            "Calm",
            "dance-single",
            steps(&["1000", "0100", "0100", "0001"], 8),
        ),
        ("Slow", "dance-single", steps(STREAM, 4)),
        ("Doubles", "dance-double", steps(doubles, 16)),
        ("Keyboard", "dance-single", steps(&["1110", "0001"], 16)),
    ] {
        TestSong::new(title)
            .with_charts(vec![(steps_type, "Hard", 12, arrows)])
            .write(&server.packs().join("Pack"));
    }
    server.refresh().await;
    server
}

fn titles(found: &[Json]) -> Vec<&str> {
    let titles = found.iter().map(|each| each["displayName"].as_str());
    titles.map(Option::unwrap).collect()
}

#[tokio::test]
async fn library_ac22_ac23_a_chart_has_the_rating_of_its_movement_or_none() {
    let server = server_with_charts().await;
    let charts = server.list("ListCharts", json!({})).await;
    assert_eq!(charts.len(), 6);
    for chart in &charts {
        let rating = &chart["stats"]["movementRating"];
        let expected = match chart["displayName"].as_str().unwrap() {
            "Stream" => 10.9,
            "Brackets" => 13.3,
            "Calm" => 8.0,
            _ => {
                assert_eq!(*rating, Json::Null, "{chart}");
                continue;
            }
        };
        let rating = rating.as_f64().unwrap();
        assert!((rating - expected).abs() < 0.1, "{chart}");
        // That of the step artist stays.
        assert_eq!(chart["steps"][0]["level"], 12);
    }
}

#[tokio::test]
async fn library_ac24_charts_and_songs_are_found_by_what_they_play_like() {
    let server = server_with_charts().await;
    let highest = json!({"orderBy": "-stats.movement_rating"});
    let charts = server.list("ListCharts", highest).await;
    assert_eq!(titles(&charts)[..3], ["Brackets", "Stream", "Calm"]);
    let lowest = json!({"orderBy": "stats.movement_rating"});
    let charts = server.list("ListCharts", lowest).await;
    assert_eq!(titles(&charts)[..3], ["Calm", "Stream", "Brackets"]);

    // The lower border belongs to the range, and the upper does not.
    let stream = charts[1]["stats"]["movementRating"].as_f64().unwrap();
    let (stream, brackets) = (
        stream.to_string(),
        charts[2]["stats"]["movementRating"].to_string(),
    );
    for (lowest, below, expected) in [
        (&*stream, &*brackets, &["Stream"][..]),
        ("10.0", "11.0", &["Stream"]),
        ("11.0", "13.0", &[]),
        ("13.0", "14.0", &["Brackets"]),
        ("7.0", "9.0", &["Calm"]),
    ] {
        let filter =
            format!("stats.movement_rating >= {lowest} && stats.movement_rating < {below}");
        let charts = server.list("ListCharts", json!({"filter": filter})).await;
        assert_eq!(titles(&charts), expected, "{filter}");
        let filter = format!(
            "steps.exists(s, s.stats.movement_rating >= {lowest} && s.stats.movement_rating < {below})"
        );
        let songs = json!({"parent": "packs/-", "filter": filter});
        let songs = server.list("ListSongs", songs).await;
        assert_eq!(titles(&songs), expected, "{filter}");
    }
    let unknown = json!({"filter": "stats.movement_rating == null"});
    assert_eq!(server.list("ListCharts", unknown).await.len(), 3);
}

#[tokio::test]
async fn library_ac26_an_update_brings_the_ratings_and_keeps_all_else() {
    let server = server_with_charts().await;
    let (player, _) = server.player("Ann", "users/member").await;
    let member = server.member().clone();
    let playlist = json!({"playlist": {"display_name": "Mine", "player": player}});
    member.call("CreatePlaylist", playlist).await.unwrap();
    let sorted = json!({"orderBy": "-stats.movement_rating"});
    let charts = member.call("ListCharts", sorted).await.unwrap();
    let chart = &charts["results"][0]["path"];
    let heart = json!({"parent": player, "favorite": {"chart": chart}});
    member.call("CreateFavorite", heart).await.unwrap();
    let kept = async |member: &crate::support::Client| {
        let playlists = member.call("ListPlaylists", json!({})).await.unwrap();
        let hearts = json!({"filter": "favorited_by(\"players/me\")"});
        (
            playlists["results"].clone(),
            member.call("ListCharts", hearts).await.unwrap(),
        )
    };
    let before = kept(&member).await;
    assert_eq!(before.0.as_array().unwrap().len(), 1);
    assert_eq!(before.1["results"].as_array().unwrap().len(), 1);

    // As version 2 of the reader left it, which had no ratings.
    let database = server.folder().join("config/grooverr.db");
    let folder = server.stop().await;
    let conn = Connection::open(&database).unwrap();
    conn.execute_batch(
        "UPDATE chart SET stats = json_remove(stats, '$.movementRating');
        UPDATE index_version SET version = '2' || substr(version, instr(version, '-'));",
    )
    .unwrap();
    drop(conn);
    let running = start(config(folder.path())).await.unwrap();
    refresh::run(&running.app, &Progress::default())
        .await
        .unwrap();
    running.app.read_small_folders().await.unwrap();
    let member = member.at(&running);
    assert_eq!(kept(&member).await, before);
    let rated = json!({"filter": "stats.movement_rating != null"});
    let rated = member.call("ListCharts", rated).await.unwrap();
    assert_eq!(rated["results"].as_array().unwrap().len(), 3);
    running.stop().await.unwrap();
}
