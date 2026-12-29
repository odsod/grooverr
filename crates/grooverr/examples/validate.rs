//! Reads a real library with a complete server and compares it with DeadSync (ADR-0029).
//!
//! `mise run validate <folder>`. It only reads the folder. The report has names of songs, so it stays outside the repo.
//!
//! The files of the server are in a new folder in `TMPDIR`. It must be on the same disk as the folder, because the projections
//! have all its songs as hard links.
//!
//! It starts itself again for two things: the judge can load only one folder in a process, and a server that is killed must be
//! a process of its own.
#![expect(clippy::unwrap_used, reason = "it uses the server of the tests")]
#![expect(dead_code, reason = "the tests use more of it")]

#[path = "validate/previews.rs"]
mod previews;
#[path = "validate/projections.rs"]
mod projections;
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
use grooverr_proto::v1::{Chart, Difficulty, Library, Pack, Song, StepsType, library::State};
use previews::Place;
use protovalidate_buffa::Validate;
use serde::de::DeserializeOwned;
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use support::TestServer;

/// The report shows no more of these. The number is always complete.
const SHOWN_DIFFERENCES: usize = 40;

/// How far the length that the game counts can be from ours.
const LENGTH_SLACK: f64 = 1.0;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let folder = arguments.next().context("name the folder of the library")?;
    if let Some(other) = arguments.next().map(PathBuf::from) {
        return match folder.to_str() {
            Some(projections::JUDGE) => projections::judge(&other),
            Some(projections::SERVE) => projections::serve(&other).await,
            _ => bail!("name only one folder"),
        };
    }
    let folder = PathBuf::from(folder).canonicalize()?;
    let mut differences = Vec::new();

    let start = Instant::now();
    let before = files_of(&folder)?;
    println!("Files: {} in {:.1?}", before.len(), start.elapsed());

    let server = TestServer::start().await;
    let library = read(&server, &folder, &mut differences).await?;
    let catalog = Catalog::load(&server, &mut differences).await?;
    println!(
        "API: {} packs, {} songs, {} charts",
        catalog.packs.len(),
        catalog.songs.len(),
        catalog.charts
    );
    if library.song_count.map(i32::cast_unsigned) != u32::try_from(catalog.songs.len()).ok() {
        differences.push(format!("The library says {:?} songs", library.song_count));
    }
    time_lists(&server).await?;
    println!("Memory: at most {}", memory()?);
    let config = &server.running.app.config.config_dir;
    println!("Database: {} MB", size_of(config)? / 1_000_000);

    let cache = tempfile::tempdir()?;
    let start = Instant::now();
    let judged = deadsync_judge::load(&folder, cache.path())?;
    println!("Judge: {} packs in {:.1?}", judged.len(), start.elapsed());
    catalog.compare(&judged, &mut differences);
    let places = catalog.places(&judged);
    let slowest =
        previews::preview_ac1_notes_as_in_the_game(server.member(), places, &mut differences)
            .await?;
    previews::preview_ac3_starts_in_a_second(server.member(), &slowest, &mut differences).await?;
    if library.supports_hardlinks != Some(true) {
        bail!(
            "set TMPDIR to a folder on the disk of the library, so that projections need no space"
        );
    }
    let server = projections::check_all(server, &folder, &judged, &mut differences).await?;
    projections::check_kill(server, &folder, &judged, &mut differences).await?;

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

/// Adds the folder as a library, waits until it is read, and reads it once more without a change.
async fn read(
    server: &TestServer,
    folder: &Path,
    differences: &mut Vec<String>,
) -> anyhow::Result<Library> {
    let start = Instant::now();
    let create = json!({"library": {"folder": folder}});
    let library = server.admin().call("CreateLibrary", create).await;
    let library = library.map_err(|error| anyhow::anyhow!("{error}"))?;
    existing_library_ac4_first_songs_in_time(server, start, differences).await?;
    let path = json!({"path": library["path"]});
    let library = loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let library = get(server, "GetLibrary", &path).await?;
        let library = serde_json::from_value::<Library>(library)?;
        // The watcher can start a second refresh.
        let done = [State::ACTIVE, State::FAILED].map(|state| Some(state.into()));
        if done.contains(&library.state) {
            break library;
        }
    };
    catalog_ac6_ready_in_time(start.elapsed(), differences);
    println!("The library is {:?}", library.state);
    let problems = library.problems.iter();
    problems.for_each(|problem| println!("Problem: {:?}", problem.message));
    let start = Instant::now();
    server.refresh().await;
    println!("Read again without a change: {:.1?}", start.elapsed());
    Ok(library)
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

fn catalog_ac6_ready_in_time(took: Duration, differences: &mut Vec<String>) {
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
struct Catalog {
    /// By the name of the folder.
    packs: BTreeMap<String, Pack>,
    /// By the names of the two folders, with their charts.
    songs: BTreeMap<(String, String), (Song, Vec<Chart>)>,
    charts: usize,
}

impl Catalog {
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
