//! Reads a real library with a complete server and compares it with DeadSync (ADR-0029).
//!
//! `mise run validate <folder>`. It only reads the folder. The report has names of songs, so it stays outside the repo.
//!
//! The files of the server are in a new folder in `TMPDIR`.
#![expect(clippy::unwrap_used, reason = "it uses the server of the tests")]
#![expect(dead_code, reason = "the tests use more of it")]

#[path = "validate/previews.rs"]
mod previews;
#[path = "../tests/api/support/mod.rs"]
mod support;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, bail};
use deadsync_judge::{JudgedPack, JudgedSong};
use grooverr_deadsync::correct::is_any_simfile;
use grooverr_proto::v1::{Chart, Difficulty, Folder, Pack, Song, StepsType, folder::State};
use previews::Place;
use protovalidate_buffa::Validate;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use support::{Failure, TestServer};

/// The report shows no more of these. The number is always complete.
const SHOWN_DIFFERENCES: usize = 40;

/// How far the length that the game counts can be from ours.
const LENGTH_SLACK: f64 = 1.0;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let folder = arguments
        .next()
        .context("name the directory of the folder")?;
    if let Some(other) = arguments.next().map(PathBuf::from) {
        bail!("name only one directory: {}", other.display());
    }
    let folder = PathBuf::from(folder).canonicalize()?;
    let mut differences = Vec::new();

    let start = Instant::now();
    let before = files_of(&folder)?;
    println!("Files: {} in {:.1?}", before.len(), start.elapsed());

    let server = TestServer::start().await;
    let folder_info = read(&server, &folder, &mut differences).await?;
    let library = Library::load(&server, &mut differences).await?;
    println!(
        "API: {} packs, {} songs, {} charts",
        library.packs.len(),
        library.songs.len(),
        library.charts
    );
    if folder_info.song_count.map(i32::cast_unsigned) != u32::try_from(library.songs.len()).ok() {
        differences.push(format!(
            "The folder says {:?} songs",
            folder_info.song_count
        ));
    }
    time_lists(&server).await?;
    println!("Memory: at most {}", memory()?);
    let config = &server.running.app.config.config_dir;
    println!("Database: {} MB", size_of(config)? / 1_000_000);

    let cache = tempfile::tempdir()?;
    let start = Instant::now();
    let judged = deadsync_judge::load(&folder, cache.path())?;
    println!("Judge: {} packs in {:.1?}", judged.len(), start.elapsed());
    library.compare(&judged, &mut differences);
    let places = library.places(&judged);
    let slowest =
        previews::preview_ac1_notes_as_in_the_game(server.member(), places, &mut differences)
            .await?;
    previews::preview_ac3_starts_in_a_second(server.member(), &slowest, &mut differences).await?;

    validate_corrections(&folder, &mut differences).await?;

    let start = Instant::now();
    if files_of(&folder)? != before {
        differences.push("A file of the folder has changed".to_owned());
    }
    println!("Files again: {:.1?}", start.elapsed());

    for difference in differences.iter().take(SHOWN_DIFFERENCES) {
        println!("{difference}");
    }
    if !differences.is_empty() {
        bail!("{} differences", differences.len());
    }
    println!("No differences");
    Ok(())
}

#[derive(Debug, Clone)]
struct Chosen {
    name: String,
    series: String,
    year: i32,
}

/// Steps 4 and 5 of ADR-0029: correct copies of packs, stop the server in the middle, and restore them.
async fn validate_corrections(folder: &Path, differences: &mut Vec<String>) -> anyhow::Result<()> {
    let copy = tempfile::tempdir()?;
    let copy_packs = copy.path().join("packs");
    let start = Instant::now();
    copy_for_correction(folder, &copy_packs)?;
    println!("Correction copy: {:.1?}", start.elapsed());
    let before_tree = tree_hashes(&copy_packs)?;
    let judge_cache = tempfile::tempdir()?;
    let before_judge = {
        let packs = copy_packs.clone();
        let cache = judge_cache.path().to_owned();
        tokio::task::spawn_blocking(move || deadsync_judge::load(&packs, &cache))
    };
    let server = TestServer::start_in(copy).await;
    let judged_before = before_judge.await??;
    wait_folders(&server, differences).await;
    let mut packs = all::<Pack>(&server, "ListPacks", json!({}), differences).await?;
    packs.sort_by_key(|pack| pack.folder_name.clone().unwrap_or_default());
    let choices = update_packs(&server, &packs, differences).await?;
    let (server, corrected) = correct_packs(server, &packs).await?;
    let judged_after = {
        let packs = server.packs();
        let cache = judge_cache.path().to_owned();
        tokio::task::spawn_blocking(move || deadsync_judge::load(&packs, &cache)).await??
    };
    compare_judged_corrections(
        &judged_before,
        &judged_after,
        &choices,
        &corrected,
        differences,
    );

    let before_api = api_snapshot(&server, differences).await?;
    let folder = server.stop().await;
    fs::remove_dir_all(folder.path().join("config"))?;
    let server = TestServer::start_in(folder).await;
    wait_folders(&server, differences).await;
    let after_api = api_snapshot(&server, differences).await?;
    if before_api != after_api {
        differences.push("The API after the database was deleted says something else".to_owned());
    }
    restore_all(&server, &packs, differences).await;
    if tree_hashes(&server.packs())? != before_tree {
        differences.push("After RestorePack the files are not as before".to_owned());
    }
    println!(
        "Corrections: {} packs, {} corrected, {} not corrected",
        packs.len(),
        corrected.len(),
        packs.len() - corrected.len()
    );
    Ok(())
}

async fn wait_folders(server: &TestServer, differences: &mut Vec<String>) {
    for folder in server.folders().await {
        if folder["state"] == "FAILED" {
            let directory = folder["directory"].as_str().unwrap_or_default();
            differences.push(format!("The folder is FAILED: {directory}"));
        }
    }
}

/// Copies only `Pack.ini` and the simfiles of the library, with no music or images.
fn copy_for_correction(source: &Path, target: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(target)?;
    let mut folders = vec![source.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.as_encoded_bytes().starts_with(b"._") {
                continue;
            }
            let path = entry.path();
            let about = entry.metadata()?;
            if about.is_dir() {
                folders.push(path);
                continue;
            }
            if !about.is_file() {
                continue;
            }
            let name = name.to_string_lossy();
            let is_ini = name.eq_ignore_ascii_case("Pack.ini");
            if !is_ini && !is_any_simfile(&path) {
                continue;
            }
            let relative = path.strip_prefix(source)?;
            let out = target.join(relative);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&path, &out)?;
        }
    }
    Ok(())
}

fn tree_hashes(folder: &Path) -> anyhow::Result<BTreeMap<PathBuf, Option<[u8; 32]>>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(dir) = folders.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let relative = path.strip_prefix(folder)?.to_owned();
            let about = entry.metadata()?;
            if about.is_dir() {
                found.insert(relative, None);
                folders.push(path);
            } else if about.is_file() {
                let mut hash = Sha256::new();
                io::copy(&mut File::open(&path)?, &mut hash)?;
                found.insert(relative, Some(hash.finalize().into()));
            }
        }
    }
    Ok(found)
}

async fn update_packs(
    server: &TestServer,
    packs: &[Pack],
    differences: &mut Vec<String>,
) -> anyhow::Result<BTreeMap<String, Chosen>> {
    let mut choices = BTreeMap::new();
    for (index, pack) in packs.iter().enumerate() {
        let folder_name = pack.folder_name.clone().unwrap_or_default();
        let path = pack.path.clone().unwrap_or_default();
        let chosen = Chosen {
            name: format!("Grooverr validation {}", index + 1),
            series: "Grooverr validation".to_owned(),
            year: 2000 + i32::try_from(index % 100)?,
        };
        let request = json!({
            "path": path,
            "pack": {
                "display_name": chosen.name,
                "series_display_name": chosen.series,
                "year": chosen.year,
            }
        });
        choices.insert(folder_name.clone(), chosen);
        if let Err(failure) = server.editor().call("UpdatePack", request).await {
            differences.push(format!("Cannot set the values of {folder_name}: {failure}"));
        }
    }
    Ok(choices)
}

fn is_stopped(failure: &Failure) -> bool {
    failure
        .json
        .to_string()
        .contains("a test stopped the server here")
}

async fn correct_packs(
    mut server: TestServer,
    packs: &[Pack],
) -> anyhow::Result<(TestServer, BTreeSet<String>)> {
    let stop_at = packs.len() / 2;
    let mut armed = false;
    let mut stopped = false;
    let mut corrected = BTreeSet::new();
    for (index, pack) in packs.iter().enumerate() {
        let folder_name = pack.folder_name.clone().unwrap_or_default();
        let path = pack.path.clone().unwrap_or_default();
        if !stopped && index == stop_at && !packs.is_empty() {
            server.running.app.files.stop_after(1);
            armed = true;
        }
        let mut result = server
            .editor()
            .call("CorrectPackSync", json!({"path": path}))
            .await;
        if armed && !stopped && result.as_ref().is_err_and(is_stopped) {
            println!("Stopped the server on purpose while correcting {folder_name}");
            server = server.started_again().await;
            stopped = true;
            armed = false;
            result = server
                .editor()
                .call("CorrectPackSync", json!({"path": path}))
                .await;
        }
        match result {
            Ok(_) => {
                corrected.insert(folder_name);
            }
            Err(failure) => {
                let message = failure.json["message"].as_str().unwrap_or_default();
                println!(
                    "Not corrected: {folder_name}: {}: {message}",
                    failure.reason
                );
            }
        }
    }
    Ok((server, corrected))
}

fn compare_judged_corrections(
    before: &[JudgedPack],
    after: &[JudgedPack],
    choices: &BTreeMap<String, Chosen>,
    corrected: &BTreeSet<String>,
    differences: &mut Vec<String>,
) {
    let after_by = after
        .iter()
        .map(|pack| (pack.folder_name.as_str(), pack))
        .collect::<BTreeMap<_, _>>();
    for old in before {
        let name = &old.folder_name;
        let Some(new) = after_by.get(name.as_str()) else {
            differences.push(format!("The judge lost the pack {name} after correction"));
            continue;
        };
        if let Some(chosen) = choices.get(name) {
            if new.display_name != chosen.name {
                let why = format!(
                    "The judge reads another name for {name}: {}",
                    new.display_name
                );
                differences.push(why);
            }
            if new.series != chosen.series {
                let why = format!("The judge reads another series for {name}: {}", new.series);
                differences.push(why);
            }
            if new.year != chosen.year {
                let why = format!("The judge reads another year for {name}: {}", new.year);
                differences.push(why);
            }
        }
        if !corrected.contains(name) {
            continue;
        }
        if new.sync != Some("NULL") {
            differences.push(format!(
                "The judge reads another sync for {name}: {:?}",
                new.sync
            ));
        }
        compare_judged_songs(old, new, differences);
    }
    let before_names = before
        .iter()
        .map(|pack| pack.folder_name.as_str())
        .collect::<BTreeSet<_>>();
    for new in after {
        if !before_names.contains(new.folder_name.as_str()) {
            differences.push(format!(
                "The judge has a new pack after correction: {}",
                new.folder_name
            ));
        }
    }
}

fn compare_judged_songs(old: &JudgedPack, new: &JudgedPack, differences: &mut Vec<String>) {
    if old.songs.len() != new.songs.len() {
        differences.push(format!(
            "The judge reads {} songs in {} instead of {}",
            new.songs.len(),
            new.folder_name,
            old.songs.len()
        ));
    }
    let mut after_songs = new
        .songs
        .iter()
        .map(|song| (song.simfile.as_path(), song))
        .collect::<BTreeMap<_, _>>();
    for song in &old.songs {
        let file = song.simfile.display();
        let Some(now) = after_songs.remove(song.simfile.as_path()) else {
            differences.push(format!("The judge lost the song {file} after correction"));
            continue;
        };
        let mut old_hashes = song
            .charts
            .iter()
            .map(|chart| chart.hash.clone())
            .collect::<Vec<_>>();
        let mut new_hashes = now
            .charts
            .iter()
            .map(|chart| chart.hash.clone())
            .collect::<Vec<_>>();
        old_hashes.sort();
        new_hashes.sort();
        if old_hashes != new_hashes {
            differences.push(format!("Correction changed the chart hashes of {file}"));
        }
        if !lowered_by_9ms(song.offset, now.offset) {
            differences.push(format!(
                "The offset of {file} is {}, not 9 ms lower than {}",
                now.offset, song.offset
            ));
        }
    }
    for extra in after_songs.keys() {
        differences.push(format!(
            "The judge has a new song after correction: {}",
            extra.display()
        ));
    }
}

fn lowered_by_9ms(before: f32, after: f32) -> bool {
    (f64::from(after) - (f64::from(before) - 0.009)).abs() <= 0.001 + 1e-6
}

async fn api_snapshot(
    server: &TestServer,
    differences: &mut Vec<String>,
) -> anyhow::Result<(BTreeMap<String, Json>, BTreeMap<String, Json>)> {
    let packs = all::<Pack>(server, "ListPacks", json!({}), differences).await?;
    let songs = all::<Song>(
        server,
        "ListSongs",
        json!({"parent": "packs/-", "include_copies": true}),
        differences,
    )
    .await?;
    let pack_keys = [
        "path",
        "folderName",
        "displayName",
        "series",
        "seriesDisplayName",
        "seriesFolderName",
        "year",
        "sync",
        "corrected",
        "songCount",
    ];
    let song_keys = [
        "path",
        "pack",
        "folderName",
        "displayName",
        "artist",
        "sync",
        "corrected",
    ];
    let packs = packs
        .iter()
        .map(|pack| {
            let value = serde_json::to_value(pack)?;
            let path = value["path"].as_str().unwrap_or_default().to_owned();
            Ok((path, pick(&value, &pack_keys)))
        })
        .collect::<anyhow::Result<BTreeMap<_, _>>>()?;
    let songs = songs
        .iter()
        .map(|song| {
            let value = serde_json::to_value(song)?;
            let path = value["path"].as_str().unwrap_or_default().to_owned();
            Ok((path, pick(&value, &song_keys)))
        })
        .collect::<anyhow::Result<BTreeMap<_, _>>>()?;
    Ok((packs, songs))
}

fn pick(value: &Json, keys: &[&str]) -> Json {
    let map = keys
        .iter()
        .filter_map(|key| {
            value
                .get(*key)
                .map(|value| ((*key).to_owned(), value.clone()))
        })
        .collect::<serde_json::Map<_, _>>();
    Json::Object(map)
}

async fn restore_all(server: &TestServer, packs: &[Pack], differences: &mut Vec<String>) {
    for pack in packs {
        let path = pack.path.clone().unwrap_or_default();
        if let Err(failure) = server
            .editor()
            .call("RestorePack", json!({"path": path}))
            .await
        {
            let name = pack.folder_name.clone().unwrap_or_default();
            differences.push(format!("Cannot restore {name}: {failure}"));
        }
    }
}

/// Size, time and content of all files.
type Files = BTreeMap<PathBuf, (u64, SystemTime, [u8; 32])>;

fn files_of(folder: &Path) -> anyhow::Result<Files> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let about = entry.metadata()?;
            if about.is_dir() {
                folders.push(entry.path());
            }
            found.push((entry.path(), about));
        }
    }
    let next = AtomicUsize::new(0);
    let files = Mutex::new(Files::new());
    let threads = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        let hash = || -> io::Result<()> {
            while let Some((path, about)) = found.get(next.fetch_add(1, Ordering::Relaxed)) {
                let mut hash = Sha256::new();
                if about.is_file() {
                    io::copy(&mut File::open(path)?, &mut hash)?;
                }
                let file = (about.len(), about.modified()?, hash.finalize().into());
                files.lock().unwrap().insert(path.clone(), file);
            }
            Ok(())
        };
        let workers = (0..threads).map(|_| scope.spawn(hash)).collect::<Vec<_>>();
        workers
            .into_iter()
            .try_for_each(|worker| worker.join().unwrap())
    })?;
    Ok(files.into_inner()?)
}

/// Adds the folder to the library, waits until it is read, and reads it once more without a change.
async fn read(
    server: &TestServer,
    folder: &Path,
    differences: &mut Vec<String>,
) -> anyhow::Result<Folder> {
    let start = Instant::now();
    let create = json!({"folder": {"directory": folder}});
    let created = server.admin().call("CreateFolder", create).await;
    let created = created.map_err(|error| anyhow::anyhow!("{error}"))?;
    existing_library_ac4_first_songs_in_time(server, start, differences).await?;
    let path = json!({"path": created["path"]});
    let folder = loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let folder = get(server, "GetFolder", &path).await?;
        let folder = serde_json::from_value::<Folder>(folder)?;
        // The watcher can start a second refresh.
        let done = [State::ACTIVE, State::FAILED].map(|state| Some(state.into()));
        if done.contains(&folder.state) {
            break folder;
        }
    };
    library_ac6_ready_in_time(start.elapsed(), differences);
    println!("The folder is {:?}", folder.state);
    let problems = folder.problems.iter();
    problems.for_each(|problem| println!("Problem: {:?}", problem.message));
    let start = Instant::now();
    server.refresh().await;
    println!("Read again without a change: {:.1?}", start.elapsed());
    Ok(folder)
}

/// The files are in the memory of the system already, because all of them were read before.
async fn existing_library_ac4_first_songs_in_time(
    server: &TestServer,
    start: Instant,
    differences: &mut Vec<String>,
) -> anyhow::Result<()> {
    let request = json!({"parent": "packs/-"});
    while get(server, "ListSongs", &request).await?["totalSize"]
        .as_i64()
        .unwrap_or(0)
        == 0
    {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    within(
        "First songs",
        start.elapsed(),
        Duration::from_secs(10),
        differences,
    );
    Ok(())
}

fn library_ac6_ready_in_time(took: Duration, differences: &mut Vec<String>) {
    within("Read", took, Duration::from_mins(1), differences);
}

/// Prints a time. It is a difference if it is longer than the target of a PRD.
fn within(what: &str, took: Duration, target: Duration, differences: &mut Vec<String>) {
    println!("{what}: {took:.2?}, target {target:?}");
    if took > target {
        differences.push(format!("Too slow: {what}: {took:.2?}"));
    }
}

async fn get(server: &TestServer, method: &str, request: &Json) -> anyhow::Result<Json> {
    let answer = server.member().call(method, request.clone()).await;
    answer.map_err(|error| anyhow::anyhow!("{method}: {error}"))
}

/// All that the API has.
struct Library {
    /// By the name of the folder.
    packs: BTreeMap<String, Pack>,
    /// By the names of the two folders, with their charts.
    songs: BTreeMap<(String, String), (Song, Vec<Chart>)>,
    charts: usize,
}

impl Library {
    async fn load(server: &TestServer, differences: &mut Vec<String>) -> anyhow::Result<Self> {
        let start = Instant::now();
        let packs = all::<Pack>(server, "ListPacks", json!({}), differences).await?;
        let request = json!({"parent": "packs/-", "include_copies": true});
        let songs = all::<Song>(server, "ListSongs", request, differences).await?;
        let charts = all::<Chart>(server, "ListCharts", json!({}), differences).await?;
        println!("All pages: {:.1?}", start.elapsed());

        let count = charts.len();
        let mut charts_of = BTreeMap::<String, Vec<Chart>>::new();
        for chart in charts {
            for steps in &chart.steps {
                let one = Chart {
                    steps: vec![steps.clone()],
                    ..chart.clone()
                };
                let song = steps.song.clone().unwrap_or_default();
                charts_of.entry(song).or_default().push(one);
            }
        }
        let folders = packs.iter().map(|pack| {
            let folder = pack.folder_name.clone().unwrap_or_default();
            (pack.path.clone(), folder)
        });
        let folders = folders.collect::<BTreeMap<_, _>>();
        let songs = songs.into_iter().map(|song| {
            for problem in &song.problems {
                println!("Not read: {}", problem.message.as_deref().unwrap_or("?"));
            }
            let charts = charts_of.remove(song.path.as_deref().unwrap_or_default());
            let folder = song.folder_name.clone().unwrap_or_default();
            let folders = (folders[&song.pack].clone(), folder);
            (folders, (song, charts.unwrap_or_default()))
        });
        Ok(Self {
            songs: songs.collect(),
            packs: packs
                .into_iter()
                .map(|pack| (pack.folder_name.clone().unwrap_or_default(), pack))
                .collect(),
            charts: count,
        })
    }

    /// The songs that both have.
    fn places(&self, judged: &[JudgedPack]) -> Vec<Place> {
        let mut places = Vec::new();
        for (pack, theirs) in judged.iter().enumerate() {
            for (song, judged) in theirs.songs.iter().enumerate() {
                let folder = (theirs.folder_name.clone(), folder_of(judged));
                if let Some((ours, _)) = self.songs.get(&folder) {
                    places.push(Place {
                        path: ours.path.clone().unwrap_or_default(),
                        pack,
                        song,
                        simfile: judged.simfile.display().to_string(),
                    });
                }
            }
        }
        places
    }

    /// The game does not show a simfile that it cannot read, so a song with a problem is no difference.
    fn compare(&self, judged: &[JudgedPack], differences: &mut Vec<String>) {
        let mut only_ours = self.songs.iter();
        let only_ours = only_ours
            .by_ref()
            .filter(|(_, (song, _))| song.problems.is_empty());
        let mut only_ours = only_ours
            .map(|(folders, _)| folders)
            .collect::<BTreeSet<_>>();
        for theirs in judged.iter().filter(|pack| !pack.songs.is_empty()) {
            let name = &theirs.folder_name;
            let Some(pack) = self.packs.get(name) else {
                differences.push(format!("Only DeadSync has the pack {name}"));
                continue;
            };
            if pack.display_name.as_ref() != Some(&theirs.display_name) {
                differences.push(format!("Another name: {name}: {}", theirs.display_name));
            }
            for song in &theirs.songs {
                let folders = (name.clone(), folder_of(song));
                only_ours.remove(&folders);
                match self.songs.get(&folders) {
                    Some((ours, charts)) => compare_song(ours, charts, song, differences),
                    None => {
                        differences.push(format!("Only DeadSync has {}", song.simfile.display()));
                    }
                }
            }
        }
        let only_ours = only_ours.into_iter();
        differences
            .extend(only_ours.map(|(pack, song)| format!("Only Grooverr has {pack}/{song}")));
    }
}

/// The name of the folder of a song.
fn folder_of(song: &JudgedSong) -> String {
    let folder = song.simfile.parent().and_then(Path::file_name);
    folder.unwrap_or_default().to_string_lossy().into_owned()
}

/// All pages of a list. Each message must fit the rules of the schema.
async fn all<T: DeserializeOwned + Validate>(
    server: &TestServer,
    method: &str,
    mut request: Json,
    differences: &mut Vec<String>,
) -> anyhow::Result<Vec<T>> {
    let mut found = Vec::new();
    request["max_page_size"] = json!(1000);
    loop {
        let answer = get(server, method, &request).await?;
        for result in answer["results"].as_array().into_iter().flatten() {
            let message = serde_json::from_value::<T>(result.clone())?;
            for broken in message
                .validate()
                .err()
                .into_iter()
                .flat_map(|error| error.violations)
            {
                let (rule, why) = (broken.rule_id, broken.message);
                differences.push(format!("Rule: {}: {rule}: {why}", result["path"]));
            }
            found.push(message);
        }
        match answer["nextPageToken"].as_str() {
            Some(token) if !token.is_empty() => request["page_token"] = json!(token),
            _ => break,
        }
    }
    let total = i32::try_from(found.len())?;
    request["page_token"] = json!("");
    if get(server, method, &request).await?["totalSize"].as_i64() != Some(total.into()) {
        differences.push(format!("{method} has another total size than results"));
    }
    Ok(found)
}

fn compare_song(ours: &Song, charts: &[Chart], theirs: &JudgedSong, differences: &mut Vec<String>) {
    let file = theirs.simfile.display();
    let text = |text: &Option<String>| text.clone().unwrap_or_default();
    for (what, ours, theirs) in [
        ("title", &ours.display_name, &theirs.title),
        ("subtitle", &ours.subtitle, &theirs.subtitle),
        ("artist", &ours.artist, &theirs.artist),
    ] {
        if text(ours) != theirs.trim() {
            differences.push(format!("Another {what}: {file}: {ours:?}, {theirs:?}"));
        }
    }
    let length = f64::from(theirs.music_length_seconds);
    if let Some(ours) = ours.length_seconds
        && length > 0.0
        && (f64::from(ours) - length).abs() > LENGTH_SLACK
    {
        differences.push(format!("Another length: {file}: {ours}, {length}"));
    }
    let mut ours = charts
        .iter()
        .filter(|chart| chart.stats.is_set())
        .map(|chart| {
            (
                chart.path.clone().unwrap_or_default(),
                chart.steps_type.and_then(|value| value.as_known()),
                chart.steps[0].difficulty.and_then(|value| value.as_known()),
                chart.steps[0].level,
            )
        })
        .collect::<Vec<_>>();
    let mut theirs = theirs
        .charts
        .iter()
        .map(|chart| {
            (
                format!("charts/{}", chart.hash),
                by_name::<StepsType>(&chart.steps_type),
                by_name::<Difficulty>(&chart.difficulty),
                Some(chart.level.cast_signed()),
            )
        })
        .collect::<Vec<_>>();
    ours.sort_by_key(|chart| format!("{chart:?}"));
    theirs.sort_by_key(|chart| format!("{chart:?}"));
    if ours != theirs {
        differences.push(format!("Other charts: {file}: {ours:?}, {theirs:?}"));
    }
}

/// Such as `DANCE_SINGLE` for `dance-single`.
fn by_name<E: buffa::Enumeration>(name: &str) -> Option<E> {
    E::from_proto_name(&name.to_uppercase().replace('-', "_"))
}

/// The questions of the website that ask the most of the index.
async fn time_lists(server: &TestServer) -> anyhow::Result<()> {
    let steps =
        "steps.exists(s, s.steps_type == \"DANCE_SINGLE\" && s.level >= 9 && s.level <= 11)";
    for (what, method, request) in [
        ("First page", "ListSongs", json!({"parent": "packs/-"})),
        (
            "Search",
            "ListSongs",
            json!({"parent": "packs/-", "filter": "search(\"love\")"}),
        ),
        (
            "By level",
            "ListSongs",
            json!({"parent": "packs/-", "filter": steps}),
        ),
        (
            "Random",
            "ListSongs",
            json!({"parent": "packs/-", "order_by": "random"}),
        ),
        (
            "Charts by level",
            "ListCharts",
            json!({"filter": "stats.crossover_count == 0 && steps.exists(s, s.level == 9)"}),
        ),
        ("Packs", "ListPacks", json!({"order_by": "-song_count"})),
        ("Series", "ListSeries", json!({})),
    ] {
        let start = Instant::now();
        let answer = get(server, method, &request).await?;
        println!(
            "{what}: {} of them in {:.0?}",
            answer["totalSize"],
            start.elapsed()
        );
    }
    Ok(())
}

/// The most memory that this process had so far.
fn memory() -> anyhow::Result<String> {
    let status = fs::read_to_string("/proc/self/status")?;
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    Ok(line
        .context("the system does not say it")?
        .trim()
        .to_owned())
}

fn size_of(folder: &Path) -> anyhow::Result<u64> {
    let mut size = 0;
    for entry in fs::read_dir(folder)? {
        size += entry?.metadata()?.len();
    }
    Ok(size)
}
