//! Previews and the files of songs.

use std::fs;

use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, ETAG, LAST_MODIFIED, RANGE};
use serde_json::json;

use crate::support::{TestServer, songs::TestSong};

#[tokio::test]
async fn preview_ac1_notes_match_deadsync() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong {
        charts: vec![
            ("dance-single", "Easy", 2, "1000\n0000\n0000\n0000"),
            ("dance-single", "Hard", 7, "2000\n0000\n3000\nM00F"),
            (
                "dance-double",
                "Challenge",
                12,
                "10000000\n01000000\n00100000\n00010000",
            ),
        ],
        ..TestSong::new("Preview")
    }
    .write(&pack);
    let simfile = pack.join("Preview/song.sm");
    let text = fs::read_to_string(&simfile).unwrap().replace(
        "#BPMS:0=120;",
        "#SAMPLESTART:0.5;\n#SAMPLELENGTH:0.25;\n#BPMS:0=120;",
    );
    fs::write(&simfile, text).unwrap();
    server.refresh().await;
    let song = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let song_path = song[0]["path"].as_str().unwrap().to_owned();

    let preview = server
        .member()
        .call(
            "GetSongPreview",
            json!({"path": format!("{song_path}/preview")}),
        )
        .await
        .unwrap();
    assert_eq!(preview["path"], format!("{song_path}/preview"));
    assert_eq!(preview["audioUrl"], format!("/media/{song_path}/audio"));
    assert_eq!(preview["sampleOffsetSeconds"], 0.5);
    assert_eq!(preview["sampleLengthSeconds"], 0.25);
    let steps = preview["steps"].as_array().unwrap();
    let levels = steps
        .iter()
        .map(|steps| steps["level"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(levels, [2, 7, 12]);

    let cache = tempfile::tempdir().unwrap();
    let judged = deadsync_judge::load(&server.packs(), cache.path()).unwrap();
    let charts = &judged[0].songs[0].charts;
    for steps in steps {
        let hash = steps["chart"]
            .as_str()
            .unwrap()
            .strip_prefix("charts/")
            .unwrap();
        let chart = charts.iter().find(|chart| chart.hash == hash).unwrap();
        assert_eq!(steps["level"].as_u64().unwrap(), u64::from(chart.level));
    }

    let easy = &steps[0]["notes"][0];
    assert_eq!(easy["type"], "TAP");
    assert_eq!(easy["column"], 0);
    assert_eq!(easy["quantization"], 4);
    near(easy["startOffsetSeconds"].as_f64().unwrap(), 0.0);

    let hard = steps[1]["notes"].as_array().unwrap();
    let hold = hard.iter().find(|note| note["type"] == "HOLD").unwrap();
    near(hold["startOffsetSeconds"].as_f64().unwrap(), 0.0);
    near(hold["endOffsetSeconds"].as_f64().unwrap(), 0.991);
    assert!(hard.iter().any(|note| note["type"] == "MINE"));
    assert!(hard.iter().any(|note| note["type"] == "FAKE"));
    near(
        hard.iter().find(|note| note["type"] == "MINE").unwrap()["startOffsetSeconds"]
            .as_f64()
            .unwrap(),
        1.491,
    );

    // ITG files have 9 ms more in OFFSET. The preview shows their true sync.
    server
        .editor()
        .call(
            "UpdateSong",
            json!({"path": song_path, "song": {"sync_choice": "ITG_SYNC"}}),
        )
        .await
        .unwrap();
    let preview = server
        .member()
        .call(
            "GetSongPreview",
            json!({"path": format!("{song_path}/preview")}),
        )
        .await
        .unwrap();
    let hard = preview["steps"][1]["notes"].as_array().unwrap();
    let hold = hard.iter().find(|note| note["type"] == "HOLD").unwrap();
    near(hold["endOffsetSeconds"].as_f64().unwrap(), 1.0);
    near(
        hard.iter().find(|note| note["type"] == "FAKE").unwrap()["startOffsetSeconds"]
            .as_f64()
            .unwrap(),
        1.5,
    );
}

#[tokio::test]
async fn media_range_serves_audio_and_images() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Media").write(&pack);
    let simfile = pack.join("Media/song.sm");
    let text = fs::read_to_string(&simfile)
        .unwrap()
        .replace("#BPMS:", "#BANNER:banner.png;\n#BPMS:");
    fs::write(&simfile, text).unwrap();
    let image = (0_u8..20).collect::<Vec<_>>();
    fs::write(pack.join("Media/banner.png"), &image).unwrap();
    server.refresh().await;
    let song = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let banner = song[0]["bannerUrl"].as_str().unwrap().to_owned();
    assert_eq!(
        banner,
        format!("/media/{}/banner", song[0]["path"].as_str().unwrap())
    );

    assert_eq!(server.nobody().get(&banner).await.status(), 401);
    let full = server.member().get(&banner).await;
    assert_eq!(full.status(), 200);
    assert_eq!(full.headers()["content-type"], "image/png");
    assert_eq!(full.headers()["accept-ranges"], "bytes");
    assert!(full.headers().contains_key(ETAG));
    assert!(full.headers().contains_key(LAST_MODIFIED));
    assert_eq!(full.bytes().await.unwrap().as_ref(), image);

    for (range, expected, content_range) in [
        ("bytes=2-5", &image[2..=5], "bytes 2-5/20"),
        ("bytes=-2", &image[18..], "bytes 18-19/20"),
        ("bytes=4-", &image[4..], "bytes 4-19/20"),
    ] {
        let response = server.member().with(RANGE, range).get(&banner).await;
        assert_eq!(response.status(), 206, "{range}");
        assert_eq!(response.headers()[CONTENT_RANGE], content_range);
        assert_eq!(response.bytes().await.unwrap().as_ref(), expected);
    }
    let missing = server.member().with(RANGE, "bytes=99-").get(&banner).await;
    assert_eq!(missing.status(), 416);

    let head = server.member().head(&banner).await;
    assert_eq!(head.status(), 200);
    assert_eq!(head.headers()[CONTENT_LENGTH], "20");
    assert!(head.bytes().await.unwrap().is_empty());

    let preview = server
        .member()
        .call(
            "GetSongPreview",
            json!({"path": format!("{}/preview", song[0]["path"].as_str().unwrap())}),
        )
        .await
        .unwrap();
    let audio = preview["audioUrl"].as_str().unwrap();
    let response = server.member().with(RANGE, "bytes=0-3").get(audio).await;
    assert_eq!(response.status(), 206);
    assert_eq!(response.headers()[CONTENT_RANGE], "bytes 0-3/16044");
    assert_eq!(response.bytes().await.unwrap().as_ref(), b"RIFF");
    assert_eq!(
        server
            .member()
            .get(&format!(
                "/media/{}/nope",
                song[0]["path"].as_str().unwrap()
            ))
            .await
            .status(),
        404
    );
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}
