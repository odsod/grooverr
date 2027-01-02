//! Previews and the files of songs.

use std::fs;

use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, ETAG, LAST_MODIFIED, RANGE};
use serde_json::json;

use crate::support::{TestServer, songs::TestSong};

#[tokio::test]
async fn preview_ac1_notes_match_hand_times() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Preview").write(&pack);
    let folder = pack.join("Preview");
    fs::remove_file(folder.join("song.sm")).unwrap();
    let ssc = "\
#VERSION:0.83;\n#TITLE:Preview;\n#ARTIST:Tester;\n#MUSIC:song.wav;\n#OFFSET:0;\n\
#SAMPLESTART:0.5;\n#SAMPLELENGTH:0.25;\n#BPMS:0=120,4=240;\n#STOPS:2=1;\n#WARPS:5=2;\n\
#NOTEDATA:;\n#STEPSTYPE:dance-single;\n#DIFFICULTY:Hard;\n#METER:7;\n\
#NOTES:\n2000\n0000\n0000\n3001\n,\nF000\n0100\n0010\n0001\n,\nM000\n0000\n0000\n0000\n;\n\
#NOTEDATA:;\n#STEPSTYPE:dance-single;\n#DIFFICULTY:Easy;\n#METER:2;\n\
#NOTES:\n1000\n0000\n0000\n0000\n;\n";
    fs::write(folder.join("song.ssc"), ssc).unwrap();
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
    assert_eq!(preview["skippedSilenceSeconds"], 0.0);
    let steps = preview["steps"].as_array().unwrap();
    let levels = steps
        .iter()
        .map(|steps| steps["level"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(levels, [2, 7]);

    let easy = &steps[0]["notes"][0];
    assert_eq!(easy["type"], "TAP");
    assert_eq!(easy["column"], 0);
    assert_eq!(easy["quantization"], 4);
    near(easy["startOffsetSeconds"].as_f64().unwrap(), 0.0);

    // Beats: 0 at 0 s; stop of 1 s at beat 2; beat 4 at 3 s; 240 BPM after;
    // beat 5 at 3.25 s and the warp to beat 7 takes no time; beat 8 at 3.5 s.
    let beats = steps[1]["beatOffsetsSeconds"].as_array().unwrap();
    let expected = [0.0, 0.5, 1.0, 2.5, 3.0, 3.25, 3.25, 3.25, 3.5, 3.75];
    assert_eq!(beats.len(), expected.len(), "{beats:?}");
    for (beat, expected) in beats.iter().zip(expected) {
        near(beat.as_f64().unwrap(), expected);
    }
    let hard = steps[1]["notes"].as_array().unwrap();
    let found = hard
        .iter()
        .map(|note| {
            (
                note["type"].as_str().unwrap(),
                note["column"].as_i64().unwrap(),
                note["startOffsetSeconds"].as_f64().unwrap(),
                note["endOffsetSeconds"].as_f64(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(found.len(), 5, "{found:?}");
    assert_eq!(found[0].0, "HOLD");
    assert_eq!(found[0].1, 0);
    near(found[0].2, 0.0);
    near(found[0].3.unwrap(), 2.5);
    assert_eq!((found[1].0, found[1].1), ("TAP", 3));
    near(found[1].2, 2.5);
    assert_eq!((found[2].0, found[2].1), ("TAP", 0));
    assert_eq!(
        (&hard[1]["fake"], &hard[2]["fake"]),
        (&json!(false), &json!(true))
    );
    near(found[2].2, 3.0);
    assert_eq!((found[3].0, found[3].1), ("TAP", 3));
    near(found[3].2, 3.25);
    assert_eq!((found[4].0, found[4].1), ("MINE", 0));
    near(found[4].2, 3.5);

    // It plays what the file says, as DeadSync does, also if the pack says ITG.
    fs::write(
        pack.join("Pack.ini"),
        "[Group]\nVersion=1\nSyncOffset=ITG\n",
    )
    .unwrap();
    server.refresh().await;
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
    near(hold["endOffsetSeconds"].as_f64().unwrap(), 2.5);
    near(
        hard.iter().find(|note| note["fake"] == true).unwrap()["startOffsetSeconds"]
            .as_f64()
            .unwrap(),
        3.0,
    );
}

/// And the first is before the music.
#[tokio::test]
async fn preview_ac1_notes_in_a_fake_part_are_fake() {
    let server = TestServer::start().await;
    let folder = server.packs().join("Pack/Fakes");
    fs::create_dir_all(&folder).unwrap();
    let ssc = "\
#VERSION:0.83;\n#TITLE:Fakes;\n#OFFSET:2;\n#BPMS:0=120;\n#FAKES:1=2;\n\
#NOTEDATA:;\n#STEPSTYPE:dance-single;\n#DIFFICULTY:Hard;\n#METER:7;\n\
#NOTES:\n1000\n1000\nM000\n1000\n;\n";
    fs::write(folder.join("song.ssc"), ssc).unwrap();
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let path = format!("{}/preview", songs[0]["path"].as_str().unwrap());
    let preview = server.call("GetSongPreview", json!({"path": path})).await;
    let notes = preview["steps"][0]["notes"].as_array().unwrap();
    let notes = notes
        .iter()
        .map(|note| (&note["type"], &note["fake"], &note["startOffsetSeconds"]));
    let notes = notes.map(|note| json!(note)).collect::<Vec<_>>();
    let expected = [
        json!(["TAP", false, -2.0]),
        json!(["TAP", true, -1.5]),
        json!(["MINE", true, -1.0]),
        json!(["TAP", false, -0.5]),
    ];
    assert_eq!(notes, expected);
}

/// The header of an MP3 says how much silence a browser leaves out.
#[tokio::test]
async fn preview_ac2_says_what_silence_a_browser_skips() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Silence").write(&pack);
    let folder = pack.join("Silence");
    let simfile = folder.join("song.sm");
    let text = fs::read_to_string(&simfile).unwrap();
    fs::write(&simfile, text.replace("song.wav", "song.mp3")).unwrap();
    // One frame of 128 kbit/s at 44.1 kHz with a header of LAME, which has 576 samples of delay. Then one of silence.
    let mut music = vec![0; 2 * 417];
    for start in [0, 417] {
        music[start..start + 4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
    }
    music[36..40].copy_from_slice(b"Info");
    music[44..53].copy_from_slice(b"LAME3.100");
    music[65..68].copy_from_slice(&[0x24, 0x00, 0x00]);
    fs::write(folder.join("song.mp3"), music).unwrap();
    server.refresh().await;
    let songs = server.list("ListSongs", json!({"parent": "packs/-"})).await;
    let request = json!({"path": format!("{}/preview", songs[0]["path"].as_str().unwrap())});
    let preview = server.call("GetSongPreview", request.clone()).await;
    let skipped = preview["skippedSilenceSeconds"].as_f64().unwrap();
    near(skipped, f64::from(1152 + 576 + 529) / 44100.0);

    fs::write(folder.join("song.mp3"), "no music").unwrap();
    let preview = server.call("GetSongPreview", request).await;
    assert!(preview["skippedSilenceSeconds"].is_null());
    assert_eq!(preview["steps"].as_array().unwrap().len(), 1);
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
