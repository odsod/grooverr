//! What is in the libraries.

use std::collections::BTreeSet;

use grooverr_deadsync::{scan::scan, song::SongReader};

use crate::support::songs::TestSong;

/// Phase 2 asks the API in place of the reader.
#[test]
fn catalog_ac5_same_songs_as_deadsync() {
    let library = tempfile::tempdir().unwrap();
    let pack = library.path().join("Test Pack");
    TestSong::new("Plain").write(&pack);
    let many = TestSong {
        charts: vec![
            ("dance-single", "Beginner", 1, "1000\n0000\n0000\n0000"),
            ("dance-single", "Challenge", 12, "1100\nM000\n0010\n0001"),
            (
                "dance-double",
                "Hard",
                9,
                "10000000\n01000000\n00000010\n00000001",
            ),
        ],
        ..TestSong::new("Many Charts")
    };
    many.write(&pack);

    let found = scan(&[library.path().to_owned()]);
    let mut reader = SongReader::default();
    let mut ours = BTreeSet::new();
    for folder in &found.packs[0].songs {
        let read = reader.read(&folder.simfile).unwrap();
        for chart in read.charts {
            let hash = chart.path.unwrap().replace("charts/", "");
            ours.insert((
                read.song.display_name.clone().unwrap(),
                hash,
                chart.steps[0].level.unwrap(),
            ));
        }
    }

    let cache = tempfile::tempdir().unwrap();
    let judged = deadsync_judge::load(library.path(), cache.path()).unwrap();
    let theirs = judged[0].songs.iter().flat_map(|song| {
        let charts = song.charts.iter();
        charts.map(|chart| {
            (
                song.title.clone(),
                chart.hash.clone(),
                chart.level.cast_signed(),
            )
        })
    });
    assert_eq!(ours, theirs.collect());
    assert_eq!(ours.len(), 4);
}
