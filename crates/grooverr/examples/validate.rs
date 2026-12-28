//! Reads a real library and compares it with DeadSync (ADR-0029).
//!
//! `mise run validate <folder>`. It only reads the folder. The report has names of songs, so it stays outside the repo.
//!
//! So far it reads the simfiles, checks all messages with the rules of the schema, compares the charts with the judge, and
//! checks that no file of the folder has changed.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Instant, SystemTime},
};

use anyhow::{Context, bail};
use grooverr_deadsync::{
    scan::{PackFolder, scan},
    song::{ReadSong, SongReader},
};
use protovalidate_buffa::Validate;

/// The report shows no more of these. The number is always complete.
const SHOWN_DIFFERENCES: usize = 40;

fn main() -> anyhow::Result<()> {
    let library = std::env::args_os()
        .nth(1)
        .context("name the folder of the library")?;
    let library = PathBuf::from(library).canonicalize()?;
    let mut differences = Vec::new();

    let start = Instant::now();
    let before = files_of(&library)?;
    println!("Files: {} in {:?}", before.len(), start.elapsed());

    let start = Instant::now();
    let found = scan(std::slice::from_ref(&library));
    println!("Scan: {} packs in {:?}", found.packs.len(), start.elapsed());
    for refused in &found.refused {
        println!("Refused: {}: {}", refused.folder.display(), refused.reason);
    }

    let start = Instant::now();
    let songs = read_all(&found.packs);
    let charts = songs.values().map(|song| song.charts.len()).sum::<usize>();
    println!(
        "Read: {} songs and {charts} charts in {:?}",
        songs.len(),
        start.elapsed()
    );

    for pack in &found.packs {
        check(&pack.folder, &pack.pack, &mut differences);
    }
    for (simfile, song) in &songs {
        check(simfile, &song.song, &mut differences);
        for chart in &song.charts {
            check(simfile, chart, &mut differences);
        }
    }

    let cache = tempfile::tempdir()?;
    let start = Instant::now();
    let judged = deadsync_judge::load(&library, cache.path())?;
    println!("Judge: {} packs in {:?}", judged.len(), start.elapsed());
    compare(&found.packs, &songs, &judged, &mut differences);

    if files_of(&library)? != before {
        differences.push("A file of the folder has changed".to_owned());
    }

    for difference in differences.iter().take(SHOWN_DIFFERENCES) {
        println!("{difference}");
    }
    if !differences.is_empty() {
        bail!("{} differences", differences.len());
    }
    println!("No differences");
    Ok(())
}

/// All files and folders, with their size and time. A write that keeps both is not something that we do by mistake.
fn files_of(folder: &Path) -> anyhow::Result<BTreeMap<PathBuf, (u64, SystemTime)>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let about = entry.metadata()?;
            if about.is_dir() {
                folders.push(entry.path());
            }
            files.insert(entry.path(), (about.len(), about.modified()?));
        }
    }
    Ok(files)
}

/// Reads with one thread for each core. The game does not show a simfile that it cannot read, so that is no difference.
fn read_all(packs: &[PackFolder]) -> BTreeMap<PathBuf, ReadSong> {
    let folders = packs
        .iter()
        .flat_map(|pack| &pack.songs)
        .collect::<Vec<_>>();
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    let threads = thread::available_parallelism().map_or(1, Into::into);
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut reader = SongReader::default();
                while let Some(folder) = folders.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let read = reader.read(&folder.simfile);
                    results
                        .lock()
                        .expect("no reader panics")
                        .push((&folder.simfile, read));
                }
            });
        }
    });
    let mut songs = BTreeMap::new();
    for (simfile, read) in results.into_inner().expect("no reader panics") {
        match read {
            Ok(song) => {
                songs.insert(simfile.clone(), song);
            }
            Err(error) => println!("Not read: {error}"),
        }
    }
    songs
}

fn check(file: &Path, message: &impl Validate, differences: &mut Vec<String>) {
    let Err(error) = message.validate() else {
        return;
    };
    for broken in error.violations {
        differences.push(format!(
            "Rule: {}: {}: {}",
            file.display(),
            broken.rule_id,
            broken.message
        ));
    }
}

fn compare(
    packs: &[PackFolder],
    songs: &BTreeMap<PathBuf, ReadSong>,
    judged: &[deadsync_judge::JudgedPack],
    differences: &mut Vec<String>,
) {
    let ours = packs
        .iter()
        .map(|pack| (pack.pack.folder_name.as_deref().unwrap_or_default(), pack));
    let mut ours = ours.collect::<BTreeMap<_, _>>();
    let mut not_judged = songs.keys().collect::<std::collections::BTreeSet<_>>();
    for theirs in judged {
        let Some(pack) = ours.remove(theirs.folder_name.as_str()) else {
            differences.push(format!("Only DeadSync has the pack {}", theirs.folder_name));
            continue;
        };
        if pack.pack.display_name.as_ref() != Some(&theirs.display_name) {
            differences.push(format!(
                "Another name for {}: {}",
                theirs.folder_name, theirs.display_name
            ));
        }
        for song in &theirs.songs {
            let Some(read) = songs.get(&song.simfile) else {
                differences.push(format!("Only DeadSync has {}", song.simfile.display()));
                continue;
            };
            not_judged.remove(&song.simfile);
            compare_song(read, song, differences);
        }
    }
    differences.extend(
        ours.keys()
            .map(|name| format!("Only grooverr has the pack {name}")),
    );
    differences.extend(
        not_judged
            .iter()
            .map(|song| format!("Only grooverr has {}", song.display())),
    );
}

fn compare_song(
    ours: &ReadSong,
    theirs: &deadsync_judge::JudgedSong,
    differences: &mut Vec<String>,
) {
    let file = theirs.simfile.display();
    let (title, artist) = (
        ours.song.display_name.as_deref(),
        ours.song.artist.as_deref(),
    );
    if title.unwrap_or_default() != theirs.title.trim()
        || artist.unwrap_or_default() != theirs.artist.trim()
    {
        differences.push(format!("Another title or artist: {file}"));
    }
    let ours = ours.charts.iter().filter(|chart| chart.stats.is_set());
    let ours = ours.map(|chart| (chart.path.clone(), chart.steps[0].level));
    let theirs = theirs.charts.iter();
    let theirs = theirs.map(|chart| {
        (
            Some(format!("charts/{}", chart.hash)),
            Some(chart.level.cast_signed()),
        )
    });
    if !ours.eq(theirs) {
        differences.push(format!("Other charts: {file}"));
    }
}
