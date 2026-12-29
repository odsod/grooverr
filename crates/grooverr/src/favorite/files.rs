//! The files of the favorite hearts, and their rows in the index.

use std::{
    collections::{BTreeSet, HashMap},
    fs, io,
    path::{Path, PathBuf},
};

use grooverr_deadsync::favorite::{file_name, parse_favorites, read_favorite, render_favorites};
use grooverr_proto::v1::{Problem, favorite::Type};
use rusqlite::{Connection, Transaction, params};

use super::{Change, path_of};
use crate::{
    app::App,
    player::{self, Folder},
    server::{
        caller::Caller,
        created,
        database::Changes,
        error::{self, Error},
        files::FilesLock,
        problems, row,
        small_files::Found,
        work::blocking,
    },
};

const KINDS: [Type; 3] = [Type::CHART, Type::PACK, Type::SERIES];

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
    /// All players, in order of path.
    players: Vec<Folder>,
    /// The hearts of the index, by player and kind.
    favorites: HashMap<HeartKey, BTreeSet<String>>,
    /// The edits of ours that the game has not taken, by player and kind.
    edits: HashMap<HeartKey, Vec<HeartEdit>>,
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
) -> Result<Written, Error> {
    let mut writes = Vec::new();
    let mut moved = Vec::new();
    let mut after = Vec::new();
    for kind in KINDS {
        if !changes.iter().any(|change| change.kind == kind) {
            continue;
        }
        let file = folder.join(file_name(kind));
        let original = match fs::read(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            read => Some(read.map_err(|error| error::storage_failed(folder, &error))?),
        };
        let before = match &original {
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
        if sets != before {
            writes.push(FileWrite {
                file,
                original,
                bytes: render_favorites(kind, &sets),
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
/// Without `players_there`, the folder of the players is gone and nothing changes.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(app: &App, files: &FilesLock, players_there: bool) -> Result<Found, Error> {
    if !players_there {
        return Ok(Found::default());
    }
    let known = app.db.read(known).await?;
    let files = files.clone();
    let read = move || Ok(read_all(&files, &known));
    let plan = blocking(read).await?;
    let players = plan.players;
    let player_problems = plan.player_problems;
    let changed = plan.changed;
    if !changed && players.is_empty() {
        return Ok(Found {
            changed: false,
            player_problems,
        });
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
    Ok(Found {
        changed,
        player_problems,
    })
}

/// The players, their hearts, and their unfinished edits from the index.
///
/// # Errors
///
/// If the database cannot be read.
fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known = Known {
        players: player::folders(conn)?,
        favorites: HashMap::new(),
        edits: HashMap::new(),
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
fn read_all(files: &FilesLock, known: &Known) -> Plan {
    let mut players = Vec::new();
    let mut player_problems = Vec::new();
    let mut changed = false;
    for player in &known.players {
        let mut kinds = Vec::new();
        for kind in KINDS {
            let file = player.folder.join(file_name(kind));
            let name = file.display().to_string();
            let key = HeartKey {
                player: player.path.clone(),
                kind,
            };
            let before = known.favorites.get(&key).cloned().unwrap_or_default();
            let mut targets = match read_favorite(&player.folder, kind) {
                Ok(set) => set,
                Err(error) => {
                    let what = format!("cannot be read: {error}");
                    let problem = problems::invalid_file(&name, &what);
                    player_problems.push((player.path.clone(), problem));
                    // Nobody knows what changed in the file, so the index keeps what it has.
                    continue;
                }
            };
            let file_set = targets.clone();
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
                if targets != file_set
                    && let Err(error) = files.replace(&file, &render_favorites(kind, &targets))
                {
                    let what = format!("cannot be written: {error}");
                    let problem = problems::storage_failed(&name, &what);
                    player_problems.push((player.path.clone(), problem));
                    targets.clone_from(&before);
                    edits_done.clear();
                }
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
