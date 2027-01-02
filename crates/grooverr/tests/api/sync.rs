//! The sync of songs: how it is measured, and how it is corrected (ADR-0051).

use std::{f64::consts::TAU, fs, path::Path, time::Duration};

use grooverr_core::id;
use grooverr_proto::v1::{Library, Song};
use serde_json::{Value as Json, json};

use crate::support::{Failure, TestServer, assert_fits_rules, files::tree, songs::TestSong};

const JOBS: &str = r#"type == "LIBRARY_SYNC_MEASUREMENT""#;

/// A song at 120 BPM with a click on each beat of its music. Its arrows are this much before the clicks.
fn write_clicks(pack: &Path, title: &'static str, bias_seconds: f64) {
    TestSong::new(title).write(pack);
    let folder = pack.join(title);
    fs::write(folder.join("song.wav"), clicks()).unwrap();
    let simfile = fs::read_to_string(folder.join("song.sm")).unwrap();
    let offset = format!("#OFFSET:{bias_seconds:.3};");
    fs::write(
        folder.join("song.sm"),
        simfile.replace("#OFFSET:0.009;", &offset),
    )
    .unwrap();
}

/// Twenty seconds of WAV with a short sound at each half second, and the first at 0.
fn clicks() -> Vec<u8> {
    const RATE: u32 = 44_100;
    let samples = (0..RATE * 20).map(|place| {
        let seconds = f64::from(place % (RATE / 2)) / f64::from(RATE);
        let sound = (seconds * 2000.0 * TAU).sin() * (-seconds * 60.0).exp();
        #[expect(clippy::cast_possible_truncation, reason = "it is at most 20000")]
        let sample = (sound * 20_000.0) as i16;
        sample
    });
    let size = RATE * 20 * 2;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.extend(samples.flat_map(i16::to_le_bytes));
    wav
}

fn song_path(song: &str) -> String {
    format!("{}/songs/{}", pack_path(), id::from_name(song))
}

fn pack_path() -> String {
    format!("packs/{}", id::from_name("Pack"))
}

/// The song, when it is measured.
async fn measured(server: &TestServer, song: &str) -> Json {
    let get = async || {
        server
            .call("GetSong", json!({"path": song_path(song)}))
            .await
    };
    server
        .until(async || get().await.get("syncMeasurement").is_some())
        .await;
    let song = get().await;
    assert_fits_rules::<Song>(&song);
    song
}

fn bias(song: &Json) -> f64 {
    song["syncMeasurement"]["biasSeconds"].as_f64().unwrap()
}

async fn set_offset(server: &TestServer, song: &str, offset: Option<f64>) -> Result<Json, Failure> {
    let new = json!({"path": song_path(song), "song": {"offset_seconds": offset}, "update_mask": "offsetSeconds"});
    server.editor().call("UpdateSong", new).await
}

async fn enable(server: &TestServer, enabled: bool) -> Json {
    let new = json!({"path": "library", "library": {"sync_measurement_enabled": enabled}});
    let library = server.admin().call("UpdateLibrary", new).await.unwrap();
    assert_fits_rules::<Library>(&library);
    library
}

async fn done_jobs(server: &TestServer) -> Vec<Json> {
    let filter = format!(r#"{JOBS} && state != "RUNNING""#);
    server.list("ListJobs", json!({"filter": filter})).await
}

/// How many songs were measured, and not only found in the table.
async fn in_table(server: &TestServer) -> i64 {
    let count = |conn: &rusqlite::Connection| {
        Ok(
            conn.query_row("SELECT count(*) FROM sync_measurement", [], |row| {
                row.get(0)
            })?,
        )
    };
    server.running.app.db.read(count).await.unwrap()
}

#[tokio::test]
async fn library_ac45_it_measures_what_deadsync_measures() {
    let server = TestServer::start().await;
    write_clicks(&server.packs().join("Pack"), "Song", 0.009);
    server.refresh().await;
    let song = measured(&server, "Song").await;
    // The number of `null-or-die` for this song, at the commit and with the options of DeadSync, with the timing of `rssp`.
    assert!((bias(&song) - 0.006_35).abs() < 0.0001, "{song}");
}

#[tokio::test]
async fn library_ac50_to_measure_changes_no_file() {
    let server = TestServer::start().await;
    write_clicks(&server.packs().join("Pack"), "Song", 0.009);
    let before = tree(&server.packs());
    server.refresh().await;
    measured(&server, "Song").await;
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn library_ac46_offsets_9_ms_apart_measure_9_ms_apart() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    write_clicks(&pack, "Null", 0.0);
    write_clicks(&pack, "Itg", 0.009);
    server.refresh().await;
    let (null, itg) = (
        measured(&server, "Null").await,
        measured(&server, "Itg").await,
    );
    assert!(
        (bias(&itg) - bias(&null) - 0.009).abs() < 0.0005,
        "{null} {itg}"
    );
    assert_eq!(null["syncMeasurement"]["state"], "IN_SYNC", "{null}");
    assert_eq!(itg["syncMeasurement"]["state"], "OUT_OF_SYNC", "{itg}");

    for (filter, songs) in [
        (r#"sync_measurement.state == "OUT_OF_SYNC""#, vec!["Itg"]),
        ("sync_measurement.bias_seconds < 0.005", vec!["Null"]),
        ("sync_measurement.confidence >= 0.8", vec!["Itg", "Null"]),
    ] {
        let request = json!({"parent": "packs/-", "include_copies": true, "filter": filter});
        let found = server.list("ListSongs", request).await;
        let found = found
            .iter()
            .map(|song| song["displayName"].as_str().unwrap());
        assert_eq!(found.collect::<Vec<_>>(), songs, "{filter}");
    }
}

#[tokio::test]
async fn library_ac47_the_suggested_offset_is_written_and_restored_without_the_database() {
    let server = TestServer::start().await;
    write_clicks(&server.packs().join("Pack"), "Song", 0.016);
    let before = tree(&server.packs());
    server.refresh().await;
    let song = measured(&server, "Song").await;
    let suggested = song["syncMeasurement"]["offsetSeconds"].as_f64().unwrap();
    let new = set_offset(&server, "Song", Some(suggested)).await.unwrap();
    assert_eq!(new["offsetSeconds"], suggested);
    assert_eq!(new["corrected"], true);
    // It is another file now, so it is measured again.
    let song = measured(&server, "Song").await;
    assert_eq!(song["syncMeasurement"]["state"], "IN_SYNC", "{song}");

    let folder = server.stop().await;
    fs::remove_dir_all(folder.path().join("config")).unwrap();
    let server = TestServer::start_in(folder).await;
    server.refresh().await;
    let request = json!({"path": song_path("Song")});
    let song = server.editor().call("RestoreSong", request).await.unwrap();
    assert_eq!(
        (&song["offsetSeconds"], &song["corrected"]),
        (&json!(0.016), &json!(false))
    );
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn library_ac48_only_the_last_offset_counts() {
    let trees = async |offsets: &[f64]| {
        let server = TestServer::start().await;
        TestSong::new("Song").write(&server.packs().join("Pack"));
        // With more digits than a correction writes.
        let file = server.packs().join("Pack/Song/song.sm");
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, text.replace("#OFFSET:0.009;", "#OFFSET:0.009400;")).unwrap();
        server.refresh().await;
        let before = tree(&server.packs());
        for offset in offsets {
            set_offset(&server, "Song", Some(*offset)).await.unwrap();
        }
        let after = tree(&server.packs());
        set_offset(&server, "Song", None).await.unwrap();
        let file = Path::new("Pack/Song/song.sm");
        assert_eq!(tree(&server.packs()).get(file), before.get(file));
        after
    };
    assert_eq!(trees(&[0.1, -0.2, 0.002]).await, trees(&[0.002]).await);
}

#[tokio::test]
async fn a_correction_keeps_the_notes_of_a_person() {
    let server = TestServer::start().await;
    TestSong::new("Song").write(&server.packs().join("Pack"));
    server.refresh().await;
    set_offset(&server, "Song", Some(0.0)).await.unwrap();
    let file = server.packs().join("Pack/Song/song.sm");
    let edited = fs::read_to_string(&file)
        .unwrap()
        .replace("1000\n0100", "1111\n0100");
    fs::write(&file, &edited).unwrap();
    server.refresh().await;
    set_offset(&server, "Song", Some(0.003)).await.unwrap();
    let expected = edited.replace("#OFFSET:0.000;", "#OFFSET:0.003;");
    assert_eq!(fs::read_to_string(&file).unwrap(), expected);
    let request = json!({"path": song_path("Song")});
    let failure = server.editor().call("RestoreSong", request).await;
    assert_eq!(failure.unwrap_err().reason, "FILE_CHANGED");
}

#[tokio::test]
async fn library_ac49_each_song_gets_its_own_offset_or_none_does() {
    let server = TestServer::start().await;
    for song in ["A", "B", "C"] {
        TestSong::new(song).write(&server.packs().join("Pack"));
    }
    server.refresh().await;
    let before = tree(&server.packs());
    let request = |offsets: [f64; 3]| {
        let songs = ["A", "B", "C"].into_iter().zip(offsets);
        let requests = songs.map(
            |(song, offset)| json!({"path": song_path(song), "song": {"offset_seconds": offset}}),
        );
        json!({"requests": requests.collect::<Vec<_>>()})
    };
    let file = server.packs().join("Pack/C/song.sm");
    let good = fs::read(&file).unwrap();
    fs::write(&file, "#TITLE:C;\n#OFFSET:x;\n").unwrap();
    let broken = tree(&server.packs());
    let failure = server
        .editor()
        .call("BatchUpdateSongs", request([0.0, 0.001, 0.002]))
        .await;
    assert_eq!(failure.unwrap_err().reason, "BLOCKED_BY_PROBLEM");
    assert_eq!(tree(&server.packs()), broken);
    fs::write(&file, good).unwrap();
    server.refresh().await;

    let done = server
        .editor()
        .call("BatchUpdateSongs", request([0.0, 0.001, 0.002]))
        .await;
    let done = done.unwrap();
    for (song, offset) in done["results"]
        .as_array()
        .unwrap()
        .iter()
        .zip([0.0, 0.001, 0.002])
    {
        assert_eq!(song["offsetSeconds"], offset);
    }
    let sync = json!({"path": pack_path(), "pack": {"sync": "NULL_SYNC"}});
    let pack = server.editor().call("UpdatePack", sync).await.unwrap();
    assert_eq!(pack["sync"], "NULL_SYNC");
    let ini = fs::read_to_string(server.packs().join("Pack/Pack.ini")).unwrap();
    assert!(ini.contains("SyncOffset=NULL"), "{ini}");
    server
        .editor()
        .call("RestorePack", json!({"path": pack_path()}))
        .await
        .unwrap();
    assert_eq!(tree(&server.packs()), before);
}

#[tokio::test]
async fn library_ac51_only_a_new_song_is_measured() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    TestSong::new("Old").write(&pack);
    server.refresh().await;
    measured(&server, "Old").await;
    server
        .until(async || done_jobs(&server).await.len() == 1)
        .await;
    TestSong::new("New").write(&pack);
    server.refresh().await;
    measured(&server, "New").await;
    server
        .until(async || done_jobs(&server).await.len() == 2)
        .await;
    let job = &done_jobs(&server).await[0];
    assert_eq!(
        (
            &job["state"],
            &job["resource"],
            &job["doneCount"],
            &job["totalCount"]
        ),
        (&json!("SUCCEEDED"), &json!("library"), &json!(1), &json!(1))
    );
    // Another name of the pack is no other music.
    assert_eq!(in_table(&server).await, 2);
    fs::rename(&pack, server.packs().join("Renamed")).unwrap();
    server.refresh().await;
    let all = json!({"parent": "packs/-", "include_copies": true});
    server
        .until(async || {
            let songs = server.list("ListSongs", all.clone()).await;
            songs.len() == 2
                && songs
                    .iter()
                    .all(|song| song.get("syncMeasurement").is_some())
        })
        .await;
    assert_eq!(in_table(&server).await, 2);
}

#[tokio::test]
async fn library_ac52_after_a_stop_it_goes_on_with_the_rest() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    write_clicks(&pack, "First", 0.0);
    server.refresh().await;
    measured(&server, "First").await;
    // If it were measured again, this would be written over.
    let mark = |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute("UPDATE sync_measurement SET confidence = 0.123", [])?;
        // As after an upgrade that makes the index again.
        tx.execute("UPDATE song SET sync_measurement = NULL", [])?;
        Ok(())
    };
    let db = &server.running.app.db;
    db.write(&grooverr::server::caller::Caller::server(), mark)
        .await
        .unwrap();
    write_clicks(&pack, "Second", 0.009);
    let server = server.started_again().await;
    server.refresh().await;
    let second = measured(&server, "Second").await;
    assert_ne!(second["syncMeasurement"]["confidence"], 0.123);
    let first = measured(&server, "First").await;
    assert_eq!(first["syncMeasurement"]["confidence"], 0.123);
}

#[tokio::test]
async fn library_ac53_an_admin_turns_it_off_and_on() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    assert_eq!(server.library().await["syncMeasurementEnabled"], true);
    let new = json!({"path": "library", "library": {"sync_measurement_enabled": false}});
    let refused = server.editor().call("UpdateLibrary", new).await;
    assert_eq!(refused.unwrap_err().reason, "ROLE_TOO_LOW");

    TestSong::new("Old").write(&pack);
    server.refresh().await;
    measured(&server, "Old").await;
    let library = enable(&server, false).await;
    assert_eq!(library["syncMeasurementEnabled"], false);
    assert!(library.get("updateTime").is_some(), "{library}");
    let server = server.started_again().await;
    TestSong::new("New").write(&pack);
    server.refresh().await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let new = server
        .call("GetSong", json!({"path": song_path("New")}))
        .await;
    assert!(new.get("syncMeasurement").is_none(), "{new}");
    // What was measured stays.
    measured(&server, "Old").await;

    enable(&server, true).await;
    measured(&server, "New").await;
}

#[tokio::test]
async fn library_ac53_it_stops_after_the_song_that_it_is_at() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    let titles = ["A", "B", "C", "D", "E"];
    for (place, title) in (0_u32..).zip(titles) {
        write_clicks(&pack, title, f64::from(place) / 1000.0);
    }
    server.refresh().await;
    let some = json!({"parent": "packs/-", "include_copies": true, "filter": "sync_measurement.confidence >= 0"});
    server
        .until(async || !server.list("ListSongs", some.clone()).await.is_empty())
        .await;
    enable(&server, false).await;
    server
        .until(async || !done_jobs(&server).await.is_empty())
        .await;
    let job = &done_jobs(&server).await[0];
    assert_eq!(job["state"], "STOPPED", "{job}");
    assert!(job["doneCount"].as_i64().unwrap() < 5, "{job}");
    enable(&server, true).await;
    for title in titles {
        measured(&server, title).await;
    }
}

#[tokio::test]
async fn library_ac54_a_song_without_music_says_why() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    for song in ["Gone", "Outside", "Text", "Fine"] {
        TestSong::new(song).write(&pack);
    }
    fs::remove_file(pack.join("Gone/song.wav")).unwrap();
    fs::write(pack.join("Text/song.wav"), "no music").unwrap();
    // A simfile from the web can name any file of the server.
    write_clicks(server.folder(), "secret", 0.0);
    let simfile = pack.join("Outside/song.sm");
    fs::remove_file(pack.join("Outside/song.wav")).unwrap();
    let text = fs::read_to_string(&simfile).unwrap();
    let text = text.replace("#MUSIC:song.wav", "#MUSIC:../../../secret/song.wav");
    fs::write(&simfile, text).unwrap();
    server.refresh().await;
    for (song, file, why) in [
        ("Gone", "Gone/song.sm", "has no music"),
        ("Outside", "Outside/song.sm", "has no music"),
        ("Text", "Text/song.wav", "cannot be decoded"),
    ] {
        let found = measured(&server, song).await;
        let problem = &found["syncMeasurement"]["problems"][0];
        assert_eq!(problem["reason"], "INVALID_FILE", "{found}");
        assert_eq!(problem["file"], json!(pack.join(file)), "{found}");
        assert!(
            problem["message"].as_str().unwrap().contains(why),
            "{found}"
        );
        // The game can play it.
        assert!(found.get("problems").is_none(), "{found}");
        set_offset(&server, song, Some(0.0)).await.unwrap();
    }
    measured(&server, "Fine").await;
    server
        .until(async || !done_jobs(&server).await.is_empty())
        .await;
    for job in done_jobs(&server).await {
        assert_eq!(job["state"], "SUCCEEDED", "{job}");
    }
}

/// A frame of silence with 128 kbit/s at 44.1 kHz, 40 times.
fn silent_mp3() -> Vec<u8> {
    let mut frame = vec![0xFF, 0xFB, 0x90, 0x00];
    frame.resize(417, 0);
    frame.repeat(40)
}

#[tokio::test]
async fn library_ac58_a_song_says_the_format_of_its_music() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    for (title, name, music) in [
        ("Mp3", "song.mp3", Some(silent_mp3())),
        ("Mp3 as Ogg", "song.ogg", Some(silent_mp3())),
        ("None", "song.wav", None),
        ("Ogg", "song.ogg", Some(b"OggS and \x01vorbis".to_vec())),
        ("Unknown", "song.mp3", Some(b"no music".to_vec())),
        ("Wav", "song.wav", Some(clicks())),
    ] {
        TestSong::new(title).write(&pack);
        let folder = pack.join(title);
        let simfile = folder.join("song.sm");
        let text = fs::read_to_string(&simfile).unwrap();
        fs::write(&simfile, text.replace("song.wav", name)).unwrap();
        // The song of the tests can have music of its own.
        let _ = fs::remove_file(folder.join("song.wav"));
        if let Some(music) = music {
            fs::write(folder.join(name), music).unwrap();
        }
    }
    server.refresh().await;
    let list = async |filter: &str| {
        let request = json!({"parent": "packs/-", "include_copies": true, "filter": filter});
        let songs = server.list("ListSongs", request).await;
        let songs = songs.iter().inspect(|song| assert_fits_rules::<Song>(song));
        let songs = songs.map(|song| json!([song["displayName"], song["audioFormat"]]));
        songs.collect::<Vec<_>>()
    };
    let all = [
        json!(["Mp3", "MP3"]),
        json!(["Mp3 as Ogg", "MP3"]),
        json!(["None", null]),
        json!(["Ogg", "OGG_VORBIS"]),
        json!(["Unknown", "AUDIO_FORMAT_UNKNOWN"]),
        json!(["Wav", "WAV"]),
    ];
    assert_eq!(list("").await, all);
    assert_eq!(list(r#"audio_format == "MP3""#).await, all[..2]);
    assert_eq!(list("audio_format == null").await, all[2..3]);
}

#[tokio::test]
async fn library_ac59_a_song_says_the_bitrate_of_its_music() {
    let server = TestServer::start().await;
    let pack = server.packs().join("Pack");
    // An ID3 tag of 1 MB, whose size has 7 bits in each byte.
    let mut tagged = b"ID3\x03\0\0\0\x40\0\0".to_vec();
    tagged.resize(10 + (0x40 << 14), 0);
    tagged.extend(silent_mp3());
    for (title, name, music) in [
        ("Mp3", "song.mp3", tagged),
        ("No length", "song.ogg", silent_mp3()),
        ("Wav", "song.wav", clicks()),
    ] {
        TestSong::new(title).write(&pack);
        let simfile = pack.join(title).join("song.sm");
        let text = fs::read_to_string(&simfile).unwrap();
        fs::write(&simfile, text.replace("song.wav", name)).unwrap();
        fs::write(pack.join(title).join(name), music).unwrap();
    }
    server.refresh().await;
    let list = async |filter: &str| {
        let request = json!({"parent": "packs/-", "include_copies": true, "filter": filter, "order_by": "-audio_bitrate_kbps"});
        let songs = server.list("ListSongs", request).await;
        let songs = songs.iter().inspect(|song| assert_fits_rules::<Song>(song));
        let songs = songs.map(|song| json!([song["displayName"], song["audioBitrateKbps"]]));
        songs.collect::<Vec<_>>()
    };
    let all = [
        json!(["Wav", 706]),
        json!(["Mp3", 128]),
        json!(["No length", null]),
    ];
    assert_eq!(list("").await, all);
    assert_eq!(list("audio_bitrate_kbps <= 128").await, all[1..2]);
}
