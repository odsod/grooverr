//! The files of the favorite hearts, and their rows in the index.

use std::{
    collections::{BTreeSet, HashMap},
    fs, io,
    path::{Path, PathBuf},
};

use grooverr_deadsync::{
    favorite::{file_name, parse_favorites, read_favorite, render_favorites},
    series::split,
};
use grooverr_proto::v1::{Problem, favorite::Type};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::{Change, name_of};
use crate::{
    app::App,
    player::{Profile, profiles},
    server::{
        caller::Caller,
        created,
        database::Changes,
        error::{self, Error},
        files::{FilesLock, NotWritable, conflict_copies},
        problems, row,
        small_files::Found,
        time,
        work::blocking,
    },
};

const KINDS: &[Type] = &[Type::CHART, Type::PACK, Type::SERIES];

/// The most names in the message of a conflict copy.
const MAX_NAMES: usize = 20;

/// The text of each series in a file, by its name. The number of its place is only in the files (ADR-0034), so the index and our
/// edits have the name.
pub(super) struct SeriesTexts(HashMap<String, String>);

impl SeriesTexts {
    /// Reads those of the library.
    pub(super) fn read(conn: &Connection) -> Result<Self, Error> {
        Ok(Self(crate::pack::series_texts(conn)?))
    }

    /// What the lines of a file have a heart on.
    fn targets(kind: Type, lines: &BTreeSet<String>) -> BTreeSet<String> {
        let target = |line: &String| match kind {
            Type::SERIES => split(line).1.to_owned(),
            _ => line.clone(),
        };
        lines.iter().map(target).collect()
    }

    /// The lines that a file should have. A series that the library does not have keeps its line.
    fn lines(
        &self,
        kind: Type,
        targets: &BTreeSet<String>,
        before: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        if kind != Type::SERIES {
            return targets.clone();
        }
        let line = |target: &String| {
            let old = || before.iter().find(|line| split(line).1 == target);
            let line = self.0.get(target).or_else(old);
            line.unwrap_or(target).clone()
        };
        targets.iter().map(line).collect()
    }
}

/// What a write changed in the files.
pub(super) struct Written {
    /// The hearts of each kind after the write.
    pub(super) after: Vec<KindHearts>,
    /// The hearts that were added or removed.
    pub(super) moved: Vec<Change>,
}

/// The hearts of one kind after a write.
pub(super) struct KindHearts {
    /// The kind of heart.
    pub(super) kind: Type,
    /// The chart hashes, pack names or series names with a heart.
    pub(super) targets: BTreeSet<String>,
}

/// A file to write, with what it had before so that an error can undo it.
struct FileWrite {
    /// The file to write.
    file: PathBuf,
    /// The bytes before the write, or `None` if the file was not there.
    original: Option<Vec<u8>>,
    /// The bytes to write.
    bytes: Vec<u8>,
}

/// One profile and one kind of heart.
#[derive(Clone, PartialEq, Eq, Hash)]
struct HeartKey {
    /// The path of the profile.
    profile: String,
    /// The kind of heart.
    kind: Type,
}

/// An edit of ours that the game has not taken yet.
struct HeartEdit {
    /// The chart hash, pack name or series name.
    target: String,
    /// True if we added the heart, false if we removed it.
    set: bool,
}

/// What the index has of the hearts in all profiles.
struct Known {
    /// The hearts of the index, by profile and kind.
    favorites: HashMap<HeartKey, BTreeSet<String>>,
    /// The edits of ours that the game has not taken, by profile and kind.
    edits: HashMap<HeartKey, Vec<HeartEdit>>,
    /// The series of the library.
    series: SeriesTexts,
}

/// One row of a heart or an edit from the index.
struct HeartRow {
    /// The path of the profile.
    profile: String,
    /// The kind of heart.
    kind: Type,
    /// The chart hash, pack name or series name.
    target: String,
    /// `Some` for an edit, with its value, and `None` for a heart.
    value: Option<String>,
}

/// What a read does to the hearts of one kind in one profile.
struct KindPlan {
    /// The kind of heart.
    kind: Type,
    /// The hearts that the index should have.
    targets: BTreeSet<String>,
    /// The edits of ours that the game has taken, to delete from the index.
    edits_done: Vec<String>,
}

/// What a read does to the hearts in one profile.
struct ProfilePlan {
    /// The profile.
    profile: Profile,
    /// One plan for each kind that changes.
    kinds: Vec<KindPlan>,
}

/// What a read of all favorite files does.
struct Plan {
    /// The profiles whose hearts change in the index.
    profiles: Vec<ProfilePlan>,
    /// What is wrong with the files of a profile.
    profile_problems: Vec<(String, Problem)>,
    /// True if a heart in the index changes.
    changed: bool,
}

/// Writes the hearts that changed to their files, and says what the files have now.
///
/// # Errors
///
/// If a file cannot be read or written, or it is not UTF-8.
pub(super) fn write_changes(
    files: &FilesLock,
    folder: &Path,
    changes: &[Change],
    series: &SeriesTexts,
) -> Result<Written, Error> {
    let mut writes = Vec::new();
    let mut moved = Vec::new();
    let mut after = Vec::new();
    for &kind in KINDS {
        if !changes.iter().any(|change| change.kind == kind) {
            continue;
        }
        let file = folder.join(file_name(kind));
        let original = match fs::read(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            read => Some(read.map_err(|error| error::storage_failed(folder, &error))?),
        };
        let lines = match &original {
            Some(bytes) => {
                let text = std::str::from_utf8(bytes).map_err(|_error| {
                    let why = "cannot be read: it is not UTF-8";
                    let name = file.display().to_string();
                    error::blocked_by_problem(problems::invalid_file(&name, why))
                })?;
                parse_favorites(kind, text)
            }
            None => BTreeSet::new(),
        };
        let before = SeriesTexts::targets(kind, &lines);
        let mut sets = before.clone();
        for change in changes {
            if change.kind != kind {
                continue;
            }
            if change.set {
                sets.insert(change.target.clone());
            } else {
                sets.remove(&change.target);
            }
        }
        for target in sets.symmetric_difference(&before) {
            moved.push(Change {
                kind,
                target: target.clone(),
                set: sets.contains(target),
            });
        }
        let new_lines = series.lines(kind, &sets, &lines);
        if new_lines != lines {
            writes.push(FileWrite {
                file,
                original,
                bytes: render_favorites(kind, &new_lines),
            });
        }
        after.push(KindHearts {
            kind,
            targets: sets,
        });
    }
    for (place, write) in writes.iter().enumerate() {
        if let Err(error) = files.replace(&write.file, &write.bytes) {
            for earlier in writes[..place].iter().rev() {
                let _ = match &earlier.original {
                    Some(bytes) => files.replace(&earlier.file, bytes),
                    None => files.delete(&earlier.file),
                };
            }
            return Err(error::storage_failed(folder, &error));
        }
    }
    Ok(Written { after, moved })
}

/// Looks if the file with the hearts on series can be changed, in each profile that has one on one of these series.
///
/// # Errors
///
/// `BLOCKED_BY_PROBLEM`, with the file or folder.
pub(crate) fn check_series(conn: &Connection, series: &BTreeSet<String>) -> Result<(), Error> {
    for profile in profiles(conn)? {
        // One that is read-only keeps its hearts under the old text.
        let why_not = match profile.check_writable() {
            Err(NotWritable::ReadOnly(_)) => continue,
            writable => writable,
        };
        let file = profile.folder.join(file_name(Type::SERIES));
        let lines = read_favorite(&profile.folder, Type::SERIES).map_err(|error| {
            let what = format!("cannot be read: {error}");
            error::blocked_by_problem(problems::invalid_file(&file.display().to_string(), &what))
        })?;
        if !SeriesTexts::targets(Type::SERIES, &lines).is_disjoint(series) {
            why_not?;
        }
    }
    Ok(())
}

/// The hearts on charts that the index has of a profile.
///
/// # Errors
///
/// If the database cannot be read.
pub(crate) fn charts_of(conn: &Connection, profile: &Profile) -> Result<BTreeSet<String>, Error> {
    let sql = "SELECT target FROM profile_favorite WHERE profile = ? AND type = 'CHART'";
    let mut charts = conn.prepare_cached(sql)?;
    let charts = charts.query_map([profile.id], |row| row.get(0))?;
    Ok(charts.collect::<Result<_, _>>()?)
}

/// Saves the hearts of one kind in a profile, and removes the rows that are gone.
///
/// # Errors
///
/// If the database cannot be written.
pub(crate) fn save_kind(
    conn: &Connection,
    profile: &Profile,
    kind: Type,
    targets: &BTreeSet<String>,
) -> Result<(), Error> {
    let json = serde_json::to_string(&targets.iter().collect::<Vec<_>>())
        .map_err(|error| error::internal(&error))?;
    let sql = "DELETE FROM profile_favorite
        WHERE profile = ? AND type = ?
            AND target NOT IN (SELECT value FROM json_each(?))
        RETURNING name";
    let mut delete = conn.prepare_cached(sql)?;
    let gone = delete.query_map(params![profile.id, row::name(kind), json], |row| {
        row.get::<_, String>(0)
    })?;
    for name in gone.collect::<Result<Vec<_>, _>>()? {
        let path = format!("{}/favorites/{name}", profile.player);
        // Another game can still have it.
        let sql = "SELECT EXISTS (SELECT 1 FROM favorite WHERE path = ?)";
        if !conn.query_row(sql, [&path], |row| row.get(0))? {
            created::remove(conn, &path)?;
        }
    }
    let sql = "INSERT OR IGNORE INTO profile_favorite (profile, type, target, name)
        VALUES (?, ?, ?, ?)";
    let mut insert = conn.prepare_cached(sql)?;
    for target in targets {
        insert.execute(params![
            profile.id,
            row::name(kind),
            target,
            name_of(kind, target)
        ])?;
    }
    Ok(())
}

/// Remembers an edit of ours until the game has it too.
///
/// # Errors
///
/// If the database cannot be written.
pub(super) fn insert_edit(
    conn: &Connection,
    profile: &Profile,
    change: &Change,
) -> Result<(), Error> {
    let value = if change.set { "SET" } else { "CLEAR" };
    let sql = "INSERT INTO profile_edit (profile, type, target, value, old_value, update_time)
        VALUES (?, ?, ?, ?, NULL, ?)
        ON CONFLICT (profile, type, target) DO UPDATE SET
            value = excluded.value, old_value = NULL, update_time = excluded.update_time";
    conn.execute(
        sql,
        params![
            profile.path,
            row::name(change.kind),
            change.target,
            value,
            time::now()
        ],
    )?;
    Ok(())
}

/// Those of the profiles that have the heart of a change.
///
/// # Errors
///
/// If the database cannot be read.
pub(super) fn with_heart<'a>(
    conn: &Connection,
    profiles: &'a [Profile],
    change: &Change,
) -> Result<Vec<&'a Profile>, Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM profile_favorite WHERE profile = ? AND type = ? AND target = ?)";
    let mut has = conn.prepare_cached(sql)?;
    let mut found = Vec::new();
    for profile in profiles {
        let values = params![profile.id, row::name(change.kind), change.target];
        if has.query_row(values, |row| row.get(0))? {
            found.push(profile);
        }
    }
    Ok(found)
}

/// Reads the favorite files of these profiles, and writes the index.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(
    app: &App,
    files: &FilesLock,
    profiles: &[Profile],
) -> Result<Found, Error> {
    let known = app.db.read(known).await?;
    let files = files.clone();
    let of_profiles = profiles.to_vec();
    let plan = blocking(move || Ok(read_all(&files, &of_profiles, &known))).await?;
    let found = Found {
        profile_problems: plan.profile_problems,
        ..Found::default()
    };
    let profiles = plan.profiles;
    if !plan.changed && profiles.is_empty() {
        return Ok(found);
    }
    let write = move |tx: &Transaction<'_>, _: &mut Changes| {
        for plan in &profiles {
            for kind in &plan.kinds {
                save_kind(tx, &plan.profile, kind.kind, &kind.targets)?;
                for target in &kind.edits_done {
                    let sql = "DELETE FROM profile_edit
                        WHERE profile = ? AND type = ? AND target = ?";
                    tx.execute(
                        sql,
                        params![plan.profile.path, row::name(kind.kind), target],
                    )?;
                }
            }
        }
        Ok(())
    };
    app.db.write(&Caller::server(), write).await?;
    Ok(found)
}

/// A conflict copy of a file with hearts.
struct HeartCopy {
    /// The path of the profile.
    profile: String,
    /// The kind of heart.
    kind: Type,
    /// The copy.
    file: PathBuf,
    /// The chart hashes, pack names or series names with a heart only in the copy, or why it cannot be read.
    only_here: Result<BTreeSet<String>, String>,
}

/// Finds the conflict copies of the favorite files, and says which hearts are only there. The hearts must be up to date before.
///
/// # Errors
///
/// If the database cannot be read.
pub async fn read_conflict_copies(app: &App, profiles: &[Profile]) -> Result<Found, Error> {
    let profiles = profiles.to_vec();
    let (copies, mut profile_problems) = blocking(move || Ok(find_copies(&profiles))).await?;
    if !copies.is_empty() {
        let describe = move |conn: &Connection| {
            let describe = |copy: HeartCopy| {
                let what = match &copy.only_here {
                    Ok(targets) => only_in_copy(conn, copy.kind, targets)?,
                    Err(why) => format!("It cannot be read: {why}."),
                };
                Ok((copy.profile, problems::conflict_copy(&copy.file, &what)))
            };
            copies
                .into_iter()
                .map(describe)
                .collect::<Result<Vec<_>, Error>>()
        };
        profile_problems.extend(app.db.read(describe).await?);
    }
    Ok(Found {
        profile_problems,
        ..Found::default()
    })
}

fn find_copies(profiles: &[Profile]) -> (Vec<HeartCopy>, Vec<(String, Problem)>) {
    let mut copies = Vec::new();
    let mut wrong = Vec::new();
    for profile in profiles {
        for &kind in KINDS {
            let files = match conflict_copies(&profile.folder, file_name(kind)) {
                Ok(files) => files,
                Err(error) => {
                    let folder = profile.folder.display().to_string();
                    let what = format!("cannot be read: {error}");
                    wrong.push((
                        profile.path.clone(),
                        problems::storage_failed(&folder, &what),
                    ));
                    break;
                }
            };
            for file in files {
                let only_here = only_here(&profile.folder, kind, &file);
                copies.push(HeartCopy {
                    profile: profile.path.clone(),
                    kind,
                    file,
                    only_here: only_here.map_err(|error| error.to_string()),
                });
            }
        }
    }
    (copies, wrong)
}

fn only_here(folder: &Path, kind: Type, copy: &Path) -> io::Result<BTreeSet<String>> {
    let copy = parse_favorites(kind, &fs::read_to_string(copy)?);
    let now = SeriesTexts::targets(kind, &read_favorite(folder, kind)?);
    Ok(&SeriesTexts::targets(kind, &copy) - &now)
}

/// Says which hearts are only in a copy, in words of a person. The file has only the hash of a chart.
fn only_in_copy(
    conn: &Connection,
    kind: Type,
    targets: &BTreeSet<String>,
) -> Result<String, Error> {
    if targets.is_empty() {
        return Ok("It has no heart that is missing, so it can be deleted.".to_owned());
    }
    let mut names = BTreeSet::new();
    let mut unknown = 0;
    for target in targets {
        let name = match kind {
            Type::CHART => chart_name(conn, target)?,
            _ => Some(format!("`{target}`")),
        };
        match name {
            Some(name) => _ = names.insert(name),
            None => unknown += 1,
        }
    }
    let more = names.len().saturating_sub(MAX_NAMES);
    let mut parts = names.into_iter().take(MAX_NAMES).collect::<Vec<_>>();
    if more > 0 {
        parts.push(format!("{more} more"));
    }
    if unknown > 0 {
        let charts = if unknown == 1 { "chart" } else { "charts" };
        parts.push(format!("{unknown} {charts} not in the library"));
    }
    Ok(format!(
        "Only the copy has a heart on: {}.",
        parts.join(", ")
    ))
}

/// Such as `Song` (Hard). Nothing if the library does not have the chart.
fn chart_name(conn: &Connection, hash: &str) -> Result<Option<String>, Error> {
    let sql = "SELECT ifnull(song.display_name, song.folder_name),
            substr(steps.difficulty, 1, 1) || lower(substr(steps.difficulty, 2))
        FROM chart JOIN song ON song.id = chart.song
            JOIN steps ON steps.song = song.id AND steps.chart = chart.id
        WHERE chart.path = 'charts/' || ? ORDER BY steps.position LIMIT 1";
    let name = conn.prepare_cached(sql)?.query_row([hash], |row| {
        let (song, difficulty) = (row.get::<_, String>(0)?, row.get::<_, String>(1)?);
        Ok(format!("`{song}` ({difficulty})"))
    });
    Ok(name.optional()?)
}

/// The hearts in the profiles, and the unfinished edits of them, from the index.
///
/// # Errors
///
/// If the database cannot be read.
fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known = Known {
        favorites: HashMap::new(),
        edits: HashMap::new(),
        series: SeriesTexts::read(conn)?,
    };
    let sql = "SELECT game_profile.path, heart.type, heart.target, NULL
        FROM profile_favorite heart
            JOIN game_profile ON game_profile.id = heart.profile
        UNION ALL
        SELECT profile, type, target, value
        FROM profile_edit
        WHERE type IN ('CHART', 'PACK', 'SERIES')";
    let mut rows = conn.prepare_cached(sql)?;
    let rows = rows.query_map([], |row| {
        Ok(HeartRow {
            profile: row.get(0)?,
            kind: row::known::<Type>(row, "type")?,
            target: row.get(2)?,
            value: row.get(3)?,
        })
    })?;
    for row in rows {
        let row = row?;
        let key = HeartKey {
            profile: row.profile,
            kind: row.kind,
        };
        if let Some(value) = row.value {
            known.edits.entry(key).or_default().push(HeartEdit {
                target: row.target,
                set: value == "SET",
            });
        } else {
            known.favorites.entry(key).or_default().insert(row.target);
        }
    }
    Ok(known)
}

/// Reads every favorite file, and says what the index must change.
fn read_all(files: &FilesLock, all: &[Profile], known: &Known) -> Plan {
    let mut profiles = Vec::new();
    let mut profile_problems = Vec::new();
    let mut changed = false;
    for profile in all {
        let mut kinds = Vec::new();
        for &kind in KINDS {
            let file = profile.folder.join(file_name(kind));
            let name = file.display().to_string();
            let key = HeartKey {
                profile: profile.path.clone(),
                kind,
            };
            let before = known.favorites.get(&key).cloned().unwrap_or_default();
            let lines = match read_favorite(&profile.folder, kind) {
                Ok(set) => set,
                Err(error) => {
                    let what = format!("cannot be read: {error}");
                    let problem = problems::invalid_file(&name, &what);
                    profile_problems.push((profile.path.clone(), problem));
                    // Nobody knows what changed in the file, so the index keeps what it has.
                    continue;
                }
            };
            let file_set = SeriesTexts::targets(kind, &lines);
            let mut targets = file_set.clone();
            let mut edits_done = Vec::new();
            if file_set != before {
                let diff = before
                    .symmetric_difference(&file_set)
                    .cloned()
                    .collect::<BTreeSet<_>>();
                for edit in known.edits.get(&key).into_iter().flatten() {
                    if file_set.contains(&edit.target) == edit.set
                        || diff.iter().all(|other| *other == edit.target)
                    {
                        edits_done.push(edit.target.clone());
                    } else if edit.set {
                        targets.insert(edit.target.clone());
                    } else {
                        targets.remove(&edit.target);
                    }
                }
            }
            let new_lines = known.series.lines(kind, &targets, &lines);
            // Without the right to write, the index has the heart that the game lost, and the file gets it when that is possible.
            if new_lines != lines
                && profile.check_writable().is_ok()
                && let Err(error) = files.replace(&file, &render_favorites(kind, &new_lines))
            {
                let what = format!("cannot be written: {error}");
                let problem = problems::storage_failed(&name, &what);
                profile_problems.push((profile.path.clone(), problem));
                targets.clone_from(&before);
                edits_done.clear();
            }
            changed |= targets != before;
            if targets != before || !edits_done.is_empty() {
                kinds.push(KindPlan {
                    kind,
                    targets,
                    edits_done,
                });
            }
        }
        // Asked after the reading: a disk that went away in between looks as if no file had a heart.
        if !kinds.is_empty() && profile.folder.is_dir() {
            profiles.push(ProfilePlan {
                profile: profile.clone(),
                kinds,
            });
        }
    }
    Plan {
        profiles,
        profile_problems,
        changed,
    }
}
