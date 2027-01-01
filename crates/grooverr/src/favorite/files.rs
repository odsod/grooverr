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

use super::{Change, path_of};
use crate::{
    app::App,
    player::Folder,
    server::{
        caller::Caller,
        created,
        database::Changes,
        error::{self, Error},
        files::{FilesLock, check_writable, conflict_copies},
        problems, row,
        small_files::Found,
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

/// One player and one kind of heart.
#[derive(Clone, PartialEq, Eq, Hash)]
struct HeartKey {
    /// The path of the player.
    player: String,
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

/// What the index has of the hearts of all players.
struct Known {
    /// The hearts of the index, by player and kind.
    favorites: HashMap<HeartKey, BTreeSet<String>>,
    /// The edits of ours that the game has not taken, by player and kind.
    edits: HashMap<HeartKey, Vec<HeartEdit>>,
    /// The series of the library.
    series: SeriesTexts,
}

/// One row of a heart or an edit from the index.
struct HeartRow {
    /// The path of the player.
    player: String,
    /// The kind of heart.
    kind: Type,
    /// The chart hash, pack name or series name.
    target: String,
    /// `Some` for an edit, with its value, and `None` for a heart.
    value: Option<String>,
}

/// What a read does to the hearts of one kind of one player.
struct KindPlan {
    /// The kind of heart.
    kind: Type,
    /// The hearts that the index should have.
    targets: BTreeSet<String>,
    /// The edits of ours that the game has taken, to delete from the index.
    edits_done: Vec<String>,
}

/// What a read does to the hearts of one player.
struct PlayerPlan {
    /// The player.
    player: Folder,
    /// One plan for each kind that changes.
    kinds: Vec<KindPlan>,
}

/// What a read of all favorite files does.
struct Plan {
    /// The players whose hearts change in the index.
    players: Vec<PlayerPlan>,
    /// What is wrong with the files of a player.
    player_problems: Vec<(String, Problem)>,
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

/// Looks if the file with the hearts on series can be changed, for each player who has one on one of these series.
///
/// # Errors
///
/// `BLOCKED_BY_PROBLEM`, with the file or folder.
pub(crate) fn check_series(conn: &Connection, series: &BTreeSet<String>) -> Result<(), Error> {
    for player in crate::player::folders(conn)? {
        let file = player.folder.join(file_name(Type::SERIES));
        let lines = read_favorite(&player.folder, Type::SERIES).map_err(|error| {
            let what = format!("cannot be read: {error}");
            error::blocked_by_problem(problems::invalid_file(&file.display().to_string(), &what))
        })?;
        if !SeriesTexts::targets(Type::SERIES, &lines).is_disjoint(series) {
            check_writable(&player.folder).map_err(error::blocked_by_problem)?;
        }
    }
    Ok(())
}

/// Saves the hearts of one kind of a player in the index, and removes the rows that are gone.
///
/// # Errors
///
/// If the database cannot be written.
pub(super) fn save_kind(
    conn: &Connection,
    player: &Folder,
    kind: Type,
    targets: &BTreeSet<String>,
) -> Result<(), Error> {
    let json = serde_json::to_string(&targets.iter().collect::<Vec<_>>())
        .map_err(|error| error::internal(&error))?;
    let sql = "DELETE FROM favorite
        WHERE player = ? AND type = ?
            AND target NOT IN (SELECT value FROM json_each(?))
        RETURNING path";
    let mut delete = conn.prepare_cached(sql)?;
    let gone = delete.query_map(params![player.id, row::name(kind), json], |row| {
        row.get::<_, String>(0)
    })?;
    for path in gone {
        created::remove(conn, &path?)?;
    }
    let sql = "INSERT OR IGNORE INTO favorite (player, type, target, path)
        VALUES (?, ?, ?, ?)";
    let mut insert = conn.prepare_cached(sql)?;
    for target in targets {
        let path = path_of(&player.path, kind, target);
        insert.execute(params![player.id, row::name(kind), target, path])?;
    }
    Ok(())
}

/// Reads the favorite files of all players, and writes the index.
///
/// Without `players`, their folder is gone and nothing changes.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(
    app: &App,
    files: &FilesLock,
    players: Option<&[Folder]>,
) -> Result<Found, Error> {
    let Some(players) = players.map(<[_]>::to_vec) else {
        return Ok(Found::default());
    };
    let known = app.db.read(known).await?;
    let files = files.clone();
    let read = move || Ok(read_all(&files, &players, &known));
    let plan = blocking(read).await?;
    let players = plan.players;
    let player_problems = plan.player_problems;
    let changed = plan.changed;
    if !changed && players.is_empty() {
        return Ok(Found { player_problems });
    }
    let write = move |tx: &Transaction<'_>, _: &mut Changes| {
        for player in &players {
            for kind in &player.kinds {
                save_kind(tx, &player.player, kind.kind, &kind.targets)?;
                for target in &kind.edits_done {
                    let sql = "DELETE FROM player_edit
                        WHERE player = ? AND type = ? AND target = ?";
                    tx.execute(
                        sql,
                        params![player.player.path, row::name(kind.kind), target],
                    )?;
                }
            }
        }
        Ok(())
    };
    app.db.write(&Caller::server(), write).await?;
    Ok(Found { player_problems })
}

/// A conflict copy of a file with hearts.
struct HeartCopy {
    /// The path of the player.
    player: String,
    /// The kind of heart.
    kind: Type,
    /// The copy.
    file: PathBuf,
    /// The chart hashes, pack names or series names with a heart only in the copy, or why it cannot be read.
    only_here: Result<BTreeSet<String>, String>,
}

/// Finds the conflict copies of the favorite files, and says which hearts are only there. The hearts must be up to date before.
///
/// Without `players`, their folder is gone, and there is nothing to find.
///
/// # Errors
///
/// If the database cannot be read.
pub async fn read_conflict_copies(app: &App, players: Option<&[Folder]>) -> Result<Found, Error> {
    let players = players.unwrap_or_default().to_vec();
    let (copies, mut player_problems) = blocking(move || Ok(find_copies(&players))).await?;
    if !copies.is_empty() {
        let describe = move |conn: &Connection| {
            let describe = |copy: HeartCopy| {
                let what = match &copy.only_here {
                    Ok(targets) => only_in_copy(conn, copy.kind, targets)?,
                    Err(why) => format!("It cannot be read: {why}."),
                };
                Ok((copy.player, problems::conflict_copy(&copy.file, &what)))
            };
            copies
                .into_iter()
                .map(describe)
                .collect::<Result<Vec<_>, Error>>()
        };
        player_problems.extend(app.db.read(describe).await?);
    }
    Ok(Found { player_problems })
}

fn find_copies(players: &[Folder]) -> (Vec<HeartCopy>, Vec<(String, Problem)>) {
    let mut copies = Vec::new();
    let mut wrong = Vec::new();
    for player in players {
        for &kind in KINDS {
            let files = match conflict_copies(&player.folder, file_name(kind)) {
                Ok(files) => files,
                Err(error) => {
                    let folder = player.folder.display().to_string();
                    let what = format!("cannot be read: {error}");
                    wrong.push((
                        player.path.clone(),
                        problems::storage_failed(&folder, &what),
                    ));
                    break;
                }
            };
            for file in files {
                let only_here = only_here(&player.folder, kind, &file);
                copies.push(HeartCopy {
                    player: player.path.clone(),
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

/// The hearts of the players, and their unfinished edits from the index.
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
    let sql = "SELECT player.path, favorite.type, favorite.target, NULL
        FROM favorite
            JOIN player ON player.id = favorite.player
        UNION ALL
        SELECT player, type, target, value
        FROM player_edit
        WHERE type IN ('CHART', 'PACK', 'SERIES')";
    let mut rows = conn.prepare_cached(sql)?;
    let rows = rows.query_map([], |row| {
        Ok(HeartRow {
            player: row.get(0)?,
            kind: row::known::<Type>(row, "type")?,
            target: row.get(2)?,
            value: row.get(3)?,
        })
    })?;
    for row in rows {
        let row = row?;
        let key = HeartKey {
            player: row.player,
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
fn read_all(files: &FilesLock, all: &[Folder], known: &Known) -> Plan {
    let mut players = Vec::new();
    let mut player_problems = Vec::new();
    let mut changed = false;
    for player in all {
        let mut kinds = Vec::new();
        for &kind in KINDS {
            let file = player.folder.join(file_name(kind));
            let name = file.display().to_string();
            let key = HeartKey {
                player: player.path.clone(),
                kind,
            };
            let before = known.favorites.get(&key).cloned().unwrap_or_default();
            let lines = match read_favorite(&player.folder, kind) {
                Ok(set) => set,
                Err(error) => {
                    let what = format!("cannot be read: {error}");
                    let problem = problems::invalid_file(&name, &what);
                    player_problems.push((player.path.clone(), problem));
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
            if new_lines != lines
                && let Err(error) = files.replace(&file, &render_favorites(kind, &new_lines))
            {
                let what = format!("cannot be written: {error}");
                let problem = problems::storage_failed(&name, &what);
                player_problems.push((player.path.clone(), problem));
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
        if !kinds.is_empty() && player.folder.is_dir() {
            players.push(PlayerPlan {
                player: player.clone(),
                kinds,
            });
        }
    }
    Plan {
        players,
        player_problems,
        changed,
    }
}
