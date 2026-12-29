//! The files of the favorite hearts, and their rows in the index.

use std::{
    collections::{BTreeSet, HashMap},
    fs, io,
    path::Path,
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
type Written = (Vec<(Type, BTreeSet<String>)>, Vec<(Type, String, bool)>);

pub(super) fn write_changes(
    files: &FilesLock,
    folder: &Path,
    changes: &[Change],
) -> Result<Written, Error> {
    let (mut writes, mut moved, mut after) = (Vec::new(), Vec::new(), Vec::new());
    for kind in KINDS {
        if !changes.iter().any(|(k, _, _)| *k == kind) {
            continue;
        }
        let file = folder.join(file_name(kind));
        let original = match fs::read(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            read => Some(read.map_err(|error| error::storage_failed(folder, &error))?),
        };
        let before = match &original {
            Some(bytes) => parse_favorites(
                kind,
                std::str::from_utf8(bytes).map_err(|_error| {
                    let why = "cannot be read: it is not UTF-8";
                    let file = file.display().to_string();
                    error::blocked_by_problem(problems::invalid_file(&file, why))
                })?,
            ),
            None => BTreeSet::new(),
        };
        let mut sets = before.clone();
        for (_, target, set) in changes.iter().filter(|(k, _, _)| *k == kind) {
            match set {
                true => sets.insert(target.clone()),
                false => sets.remove(target),
            };
        }
        for target in sets.symmetric_difference(&before) {
            moved.push((kind, target.clone(), sets.contains(target)));
        }
        if sets != before {
            writes.push((file, original, render_favorites(kind, &sets)));
        }
        after.push((kind, sets));
    }
    for (place, (file, _, bytes)) in writes.iter().enumerate() {
        if let Err(error) = files.replace(file, bytes) {
            for (file, original, _) in writes[..place].iter().rev() {
                let _ = match original {
                    Some(bytes) => files.replace(file, bytes),
                    None => files.delete(file),
                };
            }
            return Err(error::storage_failed(folder, &error));
        }
    }
    Ok((after, moved))
}
pub(super) fn save_kind(
    conn: &Connection,
    player: &Folder,
    kind: Type,
    targets: &BTreeSet<String>,
) -> Result<(), Error> {
    let json = serde_json::to_string(&targets.iter().collect::<Vec<_>>())
        .map_err(|error| error::internal(&error))?;
    let mut delete = conn.prepare_cached(
        "DELETE FROM favorite WHERE player = ? AND type = ?
        AND target NOT IN (SELECT value FROM json_each(?)) RETURNING path",
    )?;
    let gone = delete.query_map(params![player.id, row::name(kind), json], |row| {
        row.get::<_, String>(0)
    })?;
    for path in gone {
        created::remove(conn, &path?)?;
    }
    let mut insert = conn.prepare_cached(
        "INSERT OR IGNORE INTO favorite (player, type, target, path) VALUES (?, ?, ?, ?)",
    )?;
    for target in targets {
        let path = path_of(&player.path, kind, target);
        insert.execute(params![player.id, row::name(kind), target, path])?;
    }
    Ok(())
}
type Map<T> = HashMap<(String, Type), T>;
type Known = (Vec<Folder>, Map<BTreeSet<String>>, Map<Vec<(String, bool)>>);
type KindPlan = (Type, BTreeSet<String>, Vec<String>);
type Plan = (Vec<(Folder, Vec<KindPlan>)>, Vec<(String, Problem)>, bool);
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
    let (players, player_problems, changed) =
        blocking(move || Ok(read_all(&files, &known))).await?;
    if !changed && players.is_empty() {
        return Ok(Found {
            changed: false,
            player_problems,
        });
    }
    let write = move |tx: &Transaction<'_>, _: &mut Changes| {
        for (player, kinds) in &players {
            for (kind, targets, edits_done) in kinds {
                save_kind(tx, player, *kind, targets)?;
                for target in edits_done {
                    let sql =
                        "DELETE FROM player_edit WHERE player = ? AND type = ? AND target = ?";
                    tx.execute(sql, params![player.path, row::name(*kind), target])?;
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
fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known: Known = (player::folders(conn)?, HashMap::new(), HashMap::new());
    let sql = "SELECT player.path, favorite.type, favorite.target, NULL FROM favorite JOIN player ON player.id = favorite.player UNION ALL SELECT player, type, target, value FROM player_edit WHERE type IN ('CHART', 'PACK', 'SERIES')";
    let mut stmt = conn.prepare_cached(sql)?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row::known::<Type>(row, "type")?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<String>>(3)?,
        ))
    })?;
    for row in rows {
        let (player, kind, target, value) = row?;
        let key = (player, kind);
        if let Some(value) = value {
            known
                .2
                .entry(key)
                .or_default()
                .push((target, value == "SET"));
        } else {
            known.1.entry(key).or_default().insert(target);
        }
    }
    Ok(known)
}
fn read_all(files: &FilesLock, known: &Known) -> Plan {
    let (all_players, favorites, edits) = known;
    let (mut players, mut player_problems, mut changed) = (Vec::new(), Vec::new(), false);
    for player in all_players {
        let mut kinds = Vec::new();
        for kind in KINDS {
            let file = player.folder.join(file_name(kind));
            let name = file.display().to_string();
            let key = (player.path.clone(), kind);
            let before = favorites.get(&key).cloned().unwrap_or_default();
            let mut targets = match read_favorite(&player.folder, kind) {
                Ok(set) => set,
                Err(error) => {
                    let what = format!("cannot be read: {error}");
                    let problem = problems::invalid_file(&name, &what);
                    player_problems.push((player.path.clone(), problem));
                    if before.is_empty() {
                        continue;
                    }
                    changed = true;
                    kinds.push((kind, BTreeSet::new(), Vec::new()));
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
                for (target, set) in edits.get(&key).into_iter().flatten() {
                    if file_set.contains(target) == *set || diff.iter().all(|other| other == target)
                    {
                        edits_done.push(target.clone());
                    } else if *set {
                        targets.insert(target.clone());
                    } else {
                        targets.remove(target);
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
                kinds.push((kind, targets, edits_done));
            }
        }
        if !kinds.is_empty() {
            players.push((player.clone(), kinds));
        }
    }
    (players, player_problems, changed)
}
