//! What the players of `ITGmania`, `StepMania` and Project `OutFox` have in their files (ADR-0056). Grooverr only reads them.
//!
//! The games save the folder of a song and not the hash of a chart. So each look finds the charts again, because songs come and go.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use grooverr_core::playlist::folders;
use grooverr_deadsync::itgmania::{self, Played, Stats};
use grooverr_proto::v1::{Game, Play, Problem, favorite::Type};
use jiff::tz::TimeZone;
use rusqlite::{Connection, Transaction};

use super::App;
use crate::{
    favorite,
    game::Folders,
    play::{self, PlayKey},
    player::Profile,
    server::{
        caller::Caller,
        error::{self, Error},
        files::{FilesLock, list},
        problems, row,
        small_files::Found,
        time,
        work::blocking,
    },
};

/// The files that were read, with their size and time, so that one that did not change is not read again.
#[derive(Debug, Clone, Default)]
pub struct Cache(Arc<Mutex<Files>>);

type Files = HashMap<PathBuf, (Mark, Arc<Stats>)>;

/// The size and the time of a file.
type Mark = (u64, String);

/// What the files of one profile have.
struct Theirs {
    profile: Profile,
    /// The folders of the songs with a heart.
    hearts: Vec<String>,
    stats: Arc<Stats>,
}

/// What the files of a game have.
#[derive(Default)]
struct Read {
    /// Without those whose files cannot be read now, because the index keeps what it has of them.
    profiles: Vec<Theirs>,
    /// From the files for each play, of all players. Not set if nobody knows what is there.
    uploads: Option<Vec<Arc<Stats>>>,
    found: Found,
}

/// A chart or course, and when it was played.
type Plays = BTreeMap<PlayKey, Play>;

/// Brings the hearts and plays of these profiles up to date.
///
/// # Errors
///
/// If the database cannot be used.
pub(super) async fn read_files(
    app: &App,
    _: &FilesLock,
    game: &Game,
    folders: &Folders,
    profiles: &[Profile],
) -> Result<Found, Error> {
    let zone = match &game.time_zone {
        Some(name) => TimeZone::get(name).map_err(|error| error::internal(&error))?,
        None => TimeZone::system(),
    };
    let (cache, folders) = (app.itgmania.clone(), folders.clone());
    let profiles = profiles.to_vec();
    let read = blocking(move || Ok(read_all(&cache, &folders, profiles))).await?;
    let found = read.found;
    let (profiles, uploads) = (read.profiles, read.uploads);
    let compare = move |conn: &Connection| {
        let mut finder = Finder::default();
        let mut changed = Vec::new();
        let mut plan = play::Plan::new(conn)?;
        for theirs in &profiles {
            let targets = hearts(conn, &theirs.hearts)?;
            if targets != favorite::charts_of(conn, &theirs.profile)? {
                changed.push((theirs.profile.clone(), targets));
            }
            if let Some(uploads) = &uploads {
                let plays = plays(conn, &mut finder, &zone, theirs, uploads)?;
                plan.compare(&theirs.profile, plays);
            }
        }
        Ok((changed, plan))
    };
    let (hearts, plan) = app.db.read(compare).await?;
    if !hearts.is_empty() {
        let write = move |tx: &Transaction<'_>, _: &mut _| {
            for (profile, targets) in &hearts {
                favorite::save_kind(tx, profile, Type::CHART, targets)?;
            }
            Ok(())
        };
        app.db.write(&Caller::server(), write).await?;
    }
    plan.save(app).await?;
    Ok(found)
}

/// The plays of a profile. One that is in two files is there one time.
fn plays(
    conn: &Connection,
    finder: &mut Finder,
    zone: &TimeZone,
    theirs: &Theirs,
    uploads: &[Arc<Stats>],
) -> Result<Plays, Error> {
    let guid = theirs.profile.path.rsplit('/').next();
    let uploads = uploads.iter().flat_map(|upload| &upload.scores);
    let uploads = uploads.filter(|score| score.guid.as_deref() == guid);
    let mut plays = Plays::new();
    for score in uploads.chain(&theirs.stats.scores) {
        // On the night when the clocks go back, an hour comes two times. It is the first, as in the import of DeadSync.
        let Ok(time) = zone.to_timestamp(score.time) else {
            continue;
        };
        let key = PlayKey {
            hash: finder.hash(conn, &score.played)?,
            played_at_ms: time.as_millisecond(),
        };
        plays.entry(key).or_insert_with(|| score.play.clone());
    }
    Ok(plays)
}

fn read_all(cache: &Cache, folders: &Folders, profiles: Vec<Profile>) -> Read {
    let mut cache = cache.0.lock().unwrap_or_else(PoisonError::into_inner);
    let mut read = Read::default();
    let mut present = BTreeSet::new();
    for profile in profiles {
        let Ok(Some(file)) = itgmania::stats_file(&profile.folder) else {
            // The look at the profiles has said it.
            continue;
        };
        present.insert(file.clone());
        let hearts = itgmania::read_hearts(&profile.folder).map_err(|error| {
            let file = profile.folder.join("favorites.txt");
            cannot_read(&file, &error)
        });
        match (hearts, stats(&mut cache, &file)) {
            (Ok(mut hearts), Ok(stats)) => {
                hearts.extend(stats.hearts.iter().cloned());
                let wrong = wrong(&file, &stats).into_iter();
                let wrong = wrong.map(|problem| (profile.path.clone(), problem));
                read.found.profile_problems.extend(wrong);
                read.profiles.push(Theirs {
                    profile,
                    hearts,
                    stats,
                });
            }
            (hearts, stats) => {
                let problems = hearts.err().into_iter().chain(stats.err());
                let problems = problems.map(|problem| (profile.path.clone(), problem));
                read.found.profile_problems.extend(problems);
            }
        }
    }
    match list(&folders.uploads) {
        Ok(files) => {
            let mut uploads = Vec::new();
            let is_xml = |file: &PathBuf| file.extension().is_some_and(|name| name == "xml");
            for file in files.unwrap_or_default().into_iter().filter(is_xml) {
                match stats(&mut cache, &file) {
                    Ok(stats) => {
                        read.found.game_problems.extend(wrong(&file, &stats));
                        uploads.push(stats);
                    }
                    Err(problem) => read.found.game_problems.push(problem),
                }
                present.insert(file);
            }
            read.uploads = Some(uploads);
        }
        Err(error) => {
            let folder = folders.uploads.display().to_string();
            let what = format!("cannot be read: {error}");
            let problem = problems::storage_failed(&folder, &what);
            read.found.game_problems.push(problem);
        }
    }
    cache.retain(|file, _| !file.starts_with(&folders.directory) || present.contains(file));
    read
}

fn stats(cache: &mut Files, file: &Path) -> Result<Arc<Stats>, Problem> {
    let cannot = |error: io::Error| cannot_read(file, &error);
    let metadata = file.metadata().map_err(cannot)?;
    let mark = (metadata.len(), time::of_file(&metadata));
    if let Some((known, stats)) = cache.get(file)
        && *known == mark
    {
        return Ok(Arc::clone(stats));
    }
    let stats = Arc::new(itgmania::read_stats(file).map_err(cannot)?);
    cache.insert(file.to_owned(), (mark, Arc::clone(&stats)));
    Ok(stats)
}

fn cannot_read(file: &Path, error: &io::Error) -> Problem {
    let what = format!("cannot be read: {error}");
    problems::invalid_file(&file.display().to_string(), &what)
}

fn wrong(file: &Path, stats: &Stats) -> Option<Problem> {
    let what = stats.wrong.as_ref()?;
    let what = format!("cannot be read as a whole: {what}");
    Some(problems::invalid_file(&file.display().to_string(), &what))
}

/// Finds charts by what the games call them.
#[derive(Default)]
struct Finder {
    hashes: HashMap<Played, String>,
}

impl Finder {
    /// The hash of the chart, or the text of the file if the library does not have it or it is a course.
    fn hash(&mut self, conn: &Connection, played: &Played) -> Result<String, Error> {
        if let Some(known) = self.hashes.get(played) {
            return Ok(known.clone());
        }
        let hash = chart_of(conn, played)?.unwrap_or_else(|| played.text());
        self.hashes.insert(played.clone(), hash.clone());
        Ok(hash)
    }
}

/// All charts of these songs, or the folder of one that the library does not have.
fn hearts(conn: &Connection, songs: &[String]) -> Result<BTreeSet<String>, Error> {
    let mut targets = BTreeSet::new();
    for line in songs {
        let Some((pack, song)) = folders(line) else {
            targets.insert(line.clone());
            continue;
        };
        let charts = charts(conn, pack, song)?;
        if charts.is_empty() {
            targets.insert(format!("{pack}/{song}"));
        }
        targets.extend(charts.into_iter().map(|chart| chart.hash));
    }
    Ok(targets)
}

/// A chart of a song.
struct Chart {
    hash: String,
    steps_type: String,
    /// The name of the type in the simfile, if we do not know it.
    simfile_steps_type: Option<String>,
    difficulty: String,
    description: Option<String>,
    name: Option<String>,
}

/// The charts of a song. If several song folders have it, those of the first one, as in a playlist.
fn charts(conn: &Connection, pack: &str, song: &str) -> Result<Vec<Chart>, Error> {
    let sql = "SELECT substr(chart.path, 8) AS hash, chart.steps_type, chart.simfile_steps_type, steps.difficulty,
            steps.description, steps.chart_name
        FROM song JOIN pack ON pack.id = song.pack
            JOIN steps ON steps.song = song.id
            JOIN chart ON chart.id = steps.chart
        WHERE song.folder_name = ? COLLATE NOCASE AND song.pack_folder = ? COLLATE NOCASE AND pack.is_first
        ORDER BY steps.position";
    let mut charts = conn.prepare_cached(sql)?;
    let charts = charts.query_map([song, pack], |row| {
        Ok(Chart {
            hash: row.get("hash")?,
            steps_type: row.get("steps_type")?,
            simfile_steps_type: row.get("simfile_steps_type")?,
            difficulty: row.get("difficulty")?,
            description: row.get("description")?,
            name: row.get("chart_name")?,
        })
    })?;
    Ok(charts.collect::<Result<_, _>>()?)
}

/// The hash of a chart, if the library has it. Nothing for a course.
fn chart_of(conn: &Connection, played: &Played) -> Result<Option<String>, Error> {
    let Played::Chart {
        song,
        steps_type,
        difficulty,
        description,
    } = played
    else {
        return Ok(None);
    };
    let Some((pack, song)) = folders(song) else {
        return Ok(None);
    };
    let kind = row::name(played.steps_type());
    let mut charts = charts(conn, pack, song)?;
    charts.retain(|chart| {
        let unknown = chart.simfile_steps_type.as_ref();
        chart.steps_type == kind
            && unknown.is_none_or(|name| name.eq_ignore_ascii_case(steps_type))
            && chart.difficulty.eq_ignore_ascii_case(difficulty)
    });
    // A song can have many edits, and only their names tell them apart. An only one can have got another name.
    if charts.len() > 1 && difficulty.eq_ignore_ascii_case("Edit") {
        charts.retain(|chart| {
            let mut names = [&chart.description, &chart.name].into_iter().flatten();
            names.any(|name| name.trim().eq_ignore_ascii_case(description.trim()))
        });
    }
    Ok(charts.into_iter().next().map(|chart| chart.hash))
}
