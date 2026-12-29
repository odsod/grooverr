//! The worker that makes the projections as they are asked for (ADR-0025).
//!
//! It always compares the folder on disk with the filter, and does the difference: a song at a time, complete or not at all. It
//! remembers nothing in between. So a restart, a new try and a change in the middle are all the same thing.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use futures_util::FutureExt;
use grooverr_core::sync::correction_delta;
use grooverr_proto::v1::{Problem, Sync, problem::Reason, projection::State};
use rusqlite::{Connection, params, params_from_iter};

use super::folder::{
    Fault, PresentPack, WantedPack, WantedSong, Workshop, is_song, list_projection,
};
use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter, problems, row,
        work::blocking,
    },
    song,
};

/// How often the progress is saved.
const PROGRESS_EVERY: Duration = Duration::from_secs(1);
/// The most problems of one kind that a projection shows. After a person has corrected these, the next ones show.
const MAX_PROBLEMS: usize = 100;
/// How long a client waits for the first look at a library.
const RETRY_AFTER: Duration = Duration::from_secs(10);

/// The names of the folders of a pack and a song in it.
type Folders = (String, String);

/// What the worker knows from one round to the next. After a restart, it starts again.
#[derive(Debug, Default)]
pub struct Tries {
    has_started: bool,
    /// The projections with an error that can pass.
    failing: HashMap<String, Failing>,
    /// When the next try is due.
    wait: Option<Duration>,
}

#[derive(Debug)]
struct Failing {
    since: Instant,
    is_given_up: bool,
}

/// What a projection must be, and what is known about the songs.
#[derive(Debug)]
struct Asked {
    path: String,
    folder: PathBuf,
    state: State,
    filter: String,
    sync: Option<Sync>,
    must_delete: bool,
    /// By the folder of the pack.
    packs: BTreeMap<String, Pack>,
    /// The songs in the folder when it was last looked at, with the folders of their originals.
    before: BTreeMap<Folders, Option<String>>,
}

/// A pack in the catalog.
#[derive(Debug)]
struct Pack {
    folder: PathBuf,
    ini: Vec<(&'static str, String)>,
    songs: BTreeMap<String, Song>,
}

/// A song in the catalog.
#[derive(Debug)]
struct Song {
    folder: String,
    is_wanted: bool,
    has_problems: bool,
    sync: Option<Sync>,
}

/// One small change of the folder.
#[derive(Debug)]
enum Step {
    PutPack(String, WantedPack),
    PutSong(Folders, WantedSong),
    /// With the folder of its original.
    RemoveSong(Folders, String),
    RemovePack(String),
}

/// What is there, and what is missing to be as asked.
#[derive(Debug, Default)]
struct Difference {
    songs: BTreeMap<Folders, Option<String>>,
    steps: VecDeque<Step>,
    /// The songs in `steps`.
    pending: usize,
    faults: Vec<Fault>,
}

/// Brings all projections up to date, one after the other. Gives the time until it must try again.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn run(app: &App, tries: &mut Tries) -> Result<Option<Duration>, Error> {
    if !tries.has_started {
        // After an upgrade the index is empty. Without this, a filter would find no playlist and no heart, and all would go.
        app.read_small_folders().await?;
        let files = app.files.lock().await;
        let projections = app.config.projections_dir.clone();
        let cleaned = blocking(move || Ok(Workshop::new(&files, &projections).clean())).await?;
        if let Err(fault) = cleaned {
            tracing::warn!(?fault, "cannot delete what a stop left");
        }
        tries.has_started = true;
    }
    while !app.signals.stop.is_cancelled() {
        tries.wait = None;
        if round(app, tries).await? {
            break;
        }
    }
    Ok(tries.wait)
}

/// Says if it came to the end. If not, something has changed, and all is to be compared again.
async fn round(app: &App, tries: &mut Tries) -> Result<bool, Error> {
    let Some(paths) = app.db.read(to_build).await? else {
        // The refresh wakes us when it is done.
        return Ok(true);
    };
    tries.failing.retain(|path, _| paths.contains(path));
    let mut all = Vec::new();
    for path in paths {
        if app.signals.stop.is_cancelled() {
            return Ok(false);
        }
        match compare(app, &path, false).await {
            Ok(compared) => all.push(compared),
            Err(error) => fail(app, &path, &error).await?,
        }
    }
    // One song on a list does not wait for a new projection of 10,000.
    all.sort_by_key(|(_, difference)| difference.pending);
    for (asked, mut difference) in all {
        match build(app, &asked, &mut difference).await {
            Ok(true) => finish(app, asked, difference, tries).await?,
            Ok(false) => return Ok(false),
            Err(error) => fail(app, &asked.path, &error).await?,
        }
    }
    Ok(true)
}

/// The projections, or nothing while a library is read for the first time: a song that is not in the index then is not gone.
fn to_build(conn: &Connection) -> Result<Option<Vec<String>>, Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM library LEFT JOIN library_state ON library_state.library = library.path
        WHERE ifnull(state, ?1) = ?1)";
    if conn.query_row(sql, [row::name(State::CREATING)], |row| row.get(0))? {
        return Ok(None);
    }
    let mut paths = conn.prepare("SELECT path FROM projection ORDER BY create_time, path")?;
    let paths = paths.query_map([], |row| row.get(0))?;
    Ok(Some(paths.collect::<Result<_, _>>()?))
}

/// Fails if a song in the folder is the last copy. Then the projection cannot be deleted.
///
/// # Errors
///
/// `NOT_FOUND`, `BLOCKED_BY_PROBLEM`, or `BUSY` while a library is read for the first time.
pub async fn check_originals(app: &App, path: &str) -> Result<(), Error> {
    if app.db.read(to_build).await?.is_none() {
        return Err(error::busy(RETRY_AFTER));
    }
    let (_, difference) = compare(app, path, true).await?;
    match difference.faults.into_iter().next() {
        None => Ok(()),
        Some(Fault::Storage(folder, error)) => Err(error::storage_failed(&folder, &error)),
        Some(Fault::Lasting(problem)) => Err(error::blocked_by_problem(*problem)),
    }
}

/// Finds the difference. With `as_deleted`, as if the projection must be deleted.
async fn compare(app: &App, path: &str, as_deleted: bool) -> Result<(Asked, Difference), Error> {
    let folder = app.config.projections_dir.clone();
    let path = path.to_owned();
    let read = move |conn: &Connection| asked(conn, path, &folder, as_deleted);
    let (asked, fault) = app.db.read(read).await?;
    if let Some(problem) = fault {
        // Without its filter, nobody knows what must be there. So nothing changes.
        let difference = Difference {
            songs: asked.before.clone(),
            faults: vec![Fault::Lasting(Box::new(problem))],
            ..Difference::default()
        };
        return Ok((asked, difference));
    }
    blocking(move || {
        let difference = match list_projection(&asked.folder) {
            Ok(present) => find_difference(&asked, &present),
            Err(error) => Difference {
                songs: asked.before.clone(),
                faults: vec![Fault::Storage(asked.folder.clone(), error)],
                ..Difference::default()
            },
        };
        Ok((asked, difference))
    })
    .await
}

/// Reads all that is asked, and the problem of its filter if there is one.
fn asked(
    conn: &Connection,
    path: String,
    projections: &Path,
    as_deleted: bool,
) -> Result<(Asked, Option<Problem>), Error> {
    let projection = super::get(conn, &path)?;
    let sql = "SELECT must_delete FROM projection WHERE path = ?";
    let must_delete = as_deleted || conn.query_row(sql, [&path], |row| row.get(0))?;
    let mut before = conn.prepare(
        "SELECT pack_folder, song_folder, original FROM projection_song WHERE projection = ?",
    )?;
    let before = before.query_map([&path], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))?;
    let mut asked = Asked {
        folder: projections.join(path.trim_start_matches("projections/")),
        state: projection
            .state
            .and_then(|state| state.as_known())
            .unwrap_or(State::UPDATING),
        filter: projection.filter.unwrap_or_default(),
        sync: projection.sync.and_then(|sync| sync.as_known()),
        must_delete,
        packs: BTreeMap::new(),
        before: before.collect::<Result<_, _>>()?,
        path,
    };
    // One that must go wants nothing, and needs no filter that still works.
    let filter = if must_delete { "false" } else { &asked.filter };
    let condition = match filter::compile(conn, &song::TABLE, &Caller::server(), Some(filter)) {
        Ok(condition) => condition,
        Err(error) => match error.missing_path() {
            Some(missing) => return Ok((asked, Some(unresolved(missing)))),
            None => return Err(error),
        },
    };
    asked.packs = packs(conn, asked.sync)?;
    let sql = format!(
        "SELECT song.pack_folder, song.folder_name, library.folder || '/' || song.folder AS folder, song.sync,
            song.problems <> '[]' AS has_problems, ({}) AS is_wanted
        FROM song JOIN pack ON pack.id = song.pack JOIN library ON library.path = song.library",
        condition.sql
    );
    let mut songs = conn.prepare(&sql)?;
    let mut songs = songs.query(params_from_iter(&condition.values))?;
    while let Some(row) = songs.next()? {
        let has_problems = row.get("has_problems")?;
        let song = Song {
            folder: row.get("folder")?,
            is_wanted: row.get::<_, bool>("is_wanted")? && !has_problems,
            has_problems,
            sync: row::value(row, "sync")?.and_then(|sync| sync.as_known()),
        };
        if let Some(pack) = asked.packs.get_mut(&row.get::<_, String>("pack_folder")?) {
            pack.songs.insert(row.get("folder_name")?, song);
        }
    }
    Ok((asked, None))
}

fn unresolved(missing: &str) -> Problem {
    Problem {
        reason: Some(Reason::UNRESOLVED_FILTER.into()),
        message: Some(format!(
            "The filter names `{missing}`, which is gone. Nothing was changed."
        )),
        missing_resource: Some(missing.to_owned()),
        ..Problem::default()
    }
}

/// All packs, without their songs. `Pack.ini` must say what the original cannot: the corrections of a user, the sync, and the
/// series, because the folder of a series is not in a projection.
fn packs(conn: &Connection, sync: Option<Sync>) -> Result<BTreeMap<String, Pack>, Error> {
    let sql = "SELECT pack.folder_name, library.folder || '/' || pack.folder AS folder,
            nullif(display_name, ini_display_name) AS display_name,
            iif(series_folder_name IS NULL, nullif(series_display_name, ini_series_display_name), series_display_name)
                AS series,
            nullif(year, ini_year) AS year
        FROM pack JOIN library ON library.path = pack.library";
    let mut packs = conn.prepare(sql)?;
    let packs = packs.query_map([], |row| {
        let year = row.get::<_, Option<i64>>("year")?;
        let sync = sync.map(|sync| match sync {
            Sync::ITG_SYNC => "ITG",
            _ => "NULL",
        });
        let ini = [
            ("DisplayTitle", row.get("display_name")?),
            ("Series", row.get("series")?),
            ("Year", year.map(|year| year.to_string())),
            ("SyncOffset", sync.map(ToOwned::to_owned)),
        ];
        let ini = ini.into_iter();
        let pack = Pack {
            folder: PathBuf::from(row.get::<_, String>("folder")?),
            ini: ini.filter_map(|(key, value)| Some((key, value?))).collect(),
            songs: BTreeMap::new(),
        };
        Ok((row.get("folder_name")?, pack))
    })?;
    Ok(packs.collect::<Result<_, _>>()?)
}

fn find_difference(asked: &Asked, present: &BTreeMap<String, PresentPack>) -> Difference {
    let mut difference = Difference::default();
    let wanted = asked.packs.iter();
    let wanted = wanted.filter(|(_, pack)| pack.songs.values().any(|song| song.is_wanted));
    let names = wanted
        .map(|(name, _)| name)
        .chain(present.keys())
        .collect::<BTreeSet<_>>();
    let empty = PresentPack::default();
    for name in names {
        let there = present.get(name).unwrap_or(&empty);
        difference.add_pack(asked, name, there);
    }
    let is_song = |step: &&Step| matches!(step, Step::PutSong(..) | Step::RemoveSong(..));
    difference.pending = difference.steps.iter().filter(is_song).count();
    difference
}

impl Difference {
    fn add_pack(&mut self, asked: &Asked, name: &str, there: &PresentPack) {
        let pack = asked.packs.get(name);
        let songs = pack.into_iter().flat_map(|pack| &pack.songs);
        let wanted = songs
            .filter(|(_, song)| song.is_wanted)
            .collect::<BTreeMap<_, _>>();
        if let Some(pack) = pack.filter(|_| !wanted.is_empty()) {
            let shared = WantedPack {
                original: pack.folder.clone(),
                songs: pack.songs.keys().cloned().collect(),
                pack_ini: pack.ini.clone(),
            };
            let is_in = shared.is_in(there);
            self.add(is_in, Step::PutPack(name.to_owned(), shared));
        }
        for (song_name, song) in &wanted {
            let offset = song.sync.zip(asked.sync);
            let song = WantedSong {
                original: PathBuf::from(&song.folder),
                offset_seconds: offset.and_then(|(own, wanted)| correction_delta(own, wanted)),
            };
            let is_in = song.is_in(there, song_name);
            let folders = (name.to_owned(), (*song_name).clone());
            self.add(is_in, Step::PutSong(folders, song));
        }
        // The rules of ADR-0004: only a song whose original is there can leave.
        let mut keeps_some = false;
        for song_name in there.songs() {
            let folders = (name.to_owned(), song_name.clone());
            let original = match pack.and_then(|pack| pack.songs.get(song_name)) {
                Some(song) if song.has_problems => None,
                Some(song) => Some(song.folder.clone()),
                None => asked.before.get(&folders).cloned().flatten(),
            };
            self.songs.insert(folders.clone(), original.clone());
            if wanted.contains_key(song_name) {
                continue;
            }
            if let Some(original) = original.filter(|original| is_song(Path::new(original))) {
                self.steps.push_back(Step::RemoveSong(folders, original));
                continue;
            }
            keeps_some = true;
            let folder = asked.folder.join(name).join(song_name);
            self.faults.push(last_copy(&folder));
        }
        if there.has_strange_simfile {
            keeps_some = true;
            let folder = asked.folder.join(name);
            self.faults.push(last_copy(&folder));
        }
        // A folder that never was a pack of ours can be anything.
        let is_ours = pack.is_some() || asked.before.keys().any(|(pack, _)| pack == name);
        if wanted.is_empty() && !keeps_some && is_ours {
            self.steps.push_back(Step::RemovePack(name.to_owned()));
        }
    }

    fn add(&mut self, is_in: Result<bool, Fault>, step: Step) {
        match is_in {
            Ok(true) => {}
            Ok(false) => self.steps.push_back(step),
            Err(fault) => self.faults.push(fault),
        }
    }
}

fn last_copy(folder: &Path) -> Fault {
    let folder = folder.display().to_string();
    Fault::Lasting(Box::new(Problem {
        reason: Some(Reason::ORIGINAL_MISSING.into()),
        message: Some(format!(
            "`{folder}` stays, because its original is gone or cannot be read. Copy it back to a library, or delete it by hand."
        )),
        folder: Some(folder),
        ..Problem::default()
    }))
}

/// What is not saved yet.
#[derive(Debug, Default)]
struct Progress {
    /// The songs that came, with the folders of their originals.
    came: Vec<(Folders, Option<String>)>,
    gone: Vec<Folders>,
    pending: usize,
}

/// Does the steps. Says if it came to the end: something else can have changed, or the server stops.
async fn build(app: &App, asked: &Asked, difference: &mut Difference) -> Result<bool, Error> {
    let songs = &difference.songs;
    let came = songs
        .iter()
        .filter(|(folders, original)| asked.before.get(*folders) != Some(original));
    let gone = asked.before.keys();
    let gone = gone.filter(|folders| !songs.contains_key(*folders));
    let mut progress = Progress {
        came: came
            .map(|(folders, original)| (folders.clone(), original.clone()))
            .collect(),
        gone: gone.cloned().collect(),
        pending: difference.pending,
    };
    save_progress(app, asked, &mut progress).await?;
    let mut saved = Instant::now();
    while let Some(step) = difference.steps.pop_front() {
        let files = app.files.lock().await;
        let projections = app.config.projections_dir.clone();
        let folder = asked.folder.clone();
        let done = blocking(move || {
            let done = do_step(&Workshop::new(&files, &projections), &folder, &step);
            Ok(done.map(|()| step))
        });
        match done.await? {
            Ok(step) => progress.add(step),
            Err(fault) => difference.faults.push(fault),
        }
        let is_interrupted = app.signals.stop.is_cancelled()
            || app.signals.projections.woken().now_or_never().is_some();
        if is_interrupted || difference.steps.is_empty() || saved.elapsed() >= PROGRESS_EVERY {
            save_progress(app, asked, &mut progress).await?;
            saved = Instant::now();
        }
        if is_interrupted {
            return Ok(false);
        }
    }
    Ok(true)
}

impl Progress {
    fn add(&mut self, step: Step) {
        match step {
            Step::PutSong(folders, song) => {
                let original = song.original.to_str().map(ToOwned::to_owned);
                self.came.push((folders, original));
            }
            Step::RemoveSong(folders, _) => self.gone.push(folders),
            Step::PutPack(..) | Step::RemovePack(_) => return,
        }
        self.pending -= 1;
    }
}

fn do_step(workshop: &Workshop<'_>, folder: &Path, step: &Step) -> Result<(), Fault> {
    match step {
        Step::PutPack(name, pack) => workshop.put_pack(pack, &folder.join(name)),
        Step::PutSong((pack, song), wanted) => {
            workshop.put_song(wanted, &folder.join(pack).join(song))
        }
        Step::RemoveSong((pack, song), original) => {
            let place = folder.join(pack).join(song);
            // The disk can be gone since the comparison.
            if !is_song(Path::new(original)) {
                return Err(last_copy(&place));
            }
            workshop.remove(&place)
        }
        Step::RemovePack(name) => {
            let present = list_projection(folder)
                .map_err(|error| Fault::Storage(folder.to_owned(), error))?;
            // A song of it could not leave.
            if present.get(name).is_none_or(|pack| !pack.has_no_song()) {
                return Ok(());
            }
            workshop.remove(&folder.join(name))
        }
    }
}

async fn save_progress(app: &App, asked: &Asked, progress: &mut Progress) -> Result<(), Error> {
    let path = asked.path.clone();
    let came = std::mem::take(&mut progress.came);
    let gone = std::mem::take(&mut progress.gone);
    let pending = progress.pending;
    let save = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        let mut insert = tx.prepare_cached(
            "INSERT OR REPLACE INTO projection_song (projection, pack_folder, song_folder, original) VALUES (?, ?, ?, ?)",
        )?;
        for ((pack, song), original) in came {
            insert.execute(params![path, pack, song, original])?;
        }
        let mut delete = tx.prepare_cached(
            "DELETE FROM projection_song WHERE projection = ? AND pack_folder = ? AND song_folder = ?",
        )?;
        for (pack, song) in gone {
            delete.execute([&path, &pack, &song])?;
        }
        let pending = i64::try_from(pending).unwrap_or(i64::MAX);
        // Without a song to do, it stays as it is until the end.
        tx.execute(
            "UPDATE projection SET pending_song_count = ?1, state = iif(?1 > 0 AND state NOT IN (?2, ?3), ?4, state)
                WHERE path = ?5 AND pending_song_count <> ?1",
            params![
                pending,
                row::name(State::CREATING),
                row::name(State::DELETING),
                row::name(State::UPDATING),
                path
            ],
        )?;
        Ok(())
    };
    app.db.write(&Caller::server(), save).await
}

async fn finish(
    app: &App,
    asked: Asked,
    difference: Difference,
    tries: &mut Tries,
) -> Result<(), Error> {
    let mut faults = difference.faults;
    if asked.must_delete && faults.is_empty() {
        let files = app.files.lock().await;
        let projections = app.config.projections_dir.clone();
        let folder = asked.folder.clone();
        let remove = move || Ok(Workshop::new(&files, &projections).remove(&folder));
        match blocking(remove).await? {
            Ok(()) => return forget(app, asked.path).await,
            Err(fault) => faults.push(fault),
        }
    }
    let can_pass = faults
        .iter()
        .any(|fault| matches!(fault, Fault::Storage(..)));
    let goes_on = can_pass && tries.again(&asked, app.config.retry_for);
    if !can_pass {
        tries.failing.remove(&asked.path);
    }
    let state = match asked.state {
        _ if faults.is_empty() => State::ACTIVE,
        _ if !goes_on => State::FAILED,
        _ if asked.must_delete => State::DELETING,
        State::CREATING => State::CREATING,
        _ => State::UPDATING,
    };
    save_state(app, asked, state, problems_of(faults)).await
}

impl Tries {
    /// Says if an error that can pass gets one more try, and when: after longer and longer times, until `limit`.
    fn again(&mut self, asked: &Asked, limit: Duration) -> bool {
        // Somebody asked for one more after it was given up.
        if asked.state != State::FAILED {
            self.failing
                .retain(|path, failing| *path != asked.path || !failing.is_given_up);
        }
        let failing = self.failing.entry(asked.path.clone());
        let failing = failing.or_insert_with(|| Failing {
            since: Instant::now(),
            is_given_up: false,
        });
        let elapsed = failing.since.elapsed();
        failing.is_given_up |= elapsed >= limit;
        if failing.is_given_up {
            return false;
        }
        // Each time as long as all before together. The first time is 1 s of 5 minutes.
        let wait = elapsed.max(limit / 300);
        self.wait = Some(self.wait.map_or(wait, |other| other.min(wait)));
        true
    }
}

/// One for each cause. A full disk is one, however many songs it stops.
fn problems_of(faults: Vec<Fault>) -> Vec<Problem> {
    let mut causes = BTreeMap::<String, (PathBuf, usize)>::new();
    let mut found = Vec::new();
    for fault in faults {
        match fault {
            Fault::Lasting(problem) => found.push(*problem),
            Fault::Storage(folder, error) => {
                causes.entry(error.to_string()).or_insert((folder, 0)).1 += 1;
            }
        }
    }
    found.truncate(MAX_PROBLEMS);
    let storage = causes.into_iter().map(|(cause, (folder, count))| {
        let others = match count {
            1 => String::new(),
            _ => format!(", and {} more in the same way", count - 1),
        };
        let what = format!("cannot be used: {cause}{others}");
        problems::storage_failed(&folder.display().to_string(), &what)
    });
    found.extend(storage);
    found
}

/// Saves how it ended, if nobody asked for something else in between. Then there is one more round.
async fn save_state(
    app: &App,
    asked: Asked,
    state: State,
    found: Vec<Problem>,
) -> Result<(), Error> {
    let save = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        let found = problems::to_json(&found)?;
        let sql = "UPDATE projection SET state = ?1, problems = ?2
            WHERE path = ?3 AND filter = ?4 AND sync IS ?5 AND must_delete = ?6 AND (state <> ?1 OR problems <> ?2)";
        tx.execute(
            sql,
            params![
                row::name(state),
                found,
                asked.path,
                asked.filter,
                asked.sync.map(row::name),
                asked.must_delete
            ],
        )?;
        Ok(())
    };
    app.db.write(&Caller::server(), save).await
}

/// A fault of ours in one projection does not stop the others.
async fn fail(app: &App, path: &str, error: &Error) -> Result<(), Error> {
    tracing::error!(projection = path, %error, "a projection cannot be built");
    let path = path.to_owned();
    let save = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        let problem = Problem {
            reason: Some(Reason::UNEXPECTED.into()),
            message: Some(
                "Grooverr had a fault while it built the projection. The log has more.".to_owned(),
            ),
            ..Problem::default()
        };
        tx.execute(
            "UPDATE projection SET state = ?, problems = ? WHERE path = ?",
            [
                row::name(State::FAILED),
                &problems::to_json(&[problem])?,
                &path,
            ],
        )?;
        Ok(())
    };
    app.db.write(&Caller::server(), save).await
}

/// The folder is gone, so the projection is too.
async fn forget(app: &App, path: String) -> Result<(), Error> {
    let forget = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        tx.execute("DELETE FROM projection_song WHERE projection = ?", [&path])?;
        tx.execute("DELETE FROM projection WHERE path = ?", [&path])?;
        Ok(())
    };
    app.db.write(&Caller::server(), forget).await
}
