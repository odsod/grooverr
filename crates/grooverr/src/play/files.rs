//! The score files of the players, and their rows in the index. Only the game writes the files. A user can delete one.

use std::{
    collections::{BTreeMap, HashMap},
    io,
    path::{Path, PathBuf},
};

use grooverr_deadsync::score::{
    ReadError, index_file, local_dir, read_score_header, scan_score_files,
};
use grooverr_proto::v1::{Play, Problem, play::Type};
use rusqlite::{Connection, Transaction, params};

use super::records::{play_id, settle};
use crate::{
    app::App,
    indexer_player::changed,
    player::Folder,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        files::FilesLock,
        problems, row,
        small_files::Found,
        time,
        work::blocking,
    },
};

/// What a play is known by: what was played, and when.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct PlayKey {
    /// The chart hash or course hash.
    hash: String,
    /// The time of the play, in milliseconds.
    played_at_ms: i64,
}

/// A score file that the index has.
struct FileRow {
    id: i64,
    /// The path of the player.
    player: String,
    /// The chart hash or course hash.
    hash: String,
    /// The time of the play, as text.
    play_time: String,
}

/// The row of each score file in the index, by player and play.
type Known = HashMap<String, HashMap<PlayKey, i64>>;

/// A play that a file gave, before it is in the index.
struct FoundPlay {
    player: Folder,
    hash: String,
    played_at_ms: i64,
    play: Play,
}

struct Plan {
    inserts: Vec<FoundPlay>,
    /// The path of the player, the hash, and the row.
    deletes: Vec<(String, String, i64)>,
    player_problems: Vec<(String, Problem)>,
}

/// Reads the score files of all players and writes the new and gone plays into the index. Score files are never written.
///
/// Without `players`, their folder is gone. Then nothing changes.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(
    app: &App,
    _: &FilesLock,
    players: Option<&[Folder]>,
) -> Result<Found, Error> {
    let Some(players) = players.map(<[_]>::to_vec) else {
        return Ok(Found::default());
    };
    let known = app.db.read(known).await?;
    let plan = blocking(move || Ok(read_all(&players, &known))).await?;
    // Also what a link or a profile that came back has marked.
    let marked = app.db.read(|conn| changed::next(conn, 1)).await?;
    let changed = !plan.inserts.is_empty() || !plan.deletes.is_empty() || !marked.is_empty();
    let inserts = plan.inserts;
    let deletes = plan.deletes;
    let player_problems = plan.player_problems;
    if !changed {
        return Ok(Found { player_problems });
    }
    let write = move |tx: &Transaction<'_>, _: &mut Changes| {
        for (player, hash, row) in &deletes {
            tx.execute("DELETE FROM score_file WHERE id = ?", [row])?;
            changed::chart(tx, player, hash)?;
        }
        for found in &inserts {
            insert(tx, found)?;
            changed::chart(tx, &found.player.path, &found.hash)?;
        }
        settle(tx)
    };
    app.db.write(&Caller::server(), write).await?;
    Ok(Found { player_problems })
}

/// The score files that the index has.
///
/// # Errors
///
/// If the database cannot be read.
fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known = Known::new();
    let sql = "SELECT score_file.id, player.path AS player, score_file.hash, score_file.play_time
        FROM score_file
            JOIN player ON player.id = score_file.player";
    let mut statement = conn.prepare_cached(sql)?;
    let files = statement.query_map([], |row| {
        Ok(FileRow {
            id: row.get("id")?,
            player: row.get("player")?,
            hash: row.get("hash")?,
            play_time: row.get("play_time")?,
        })
    })?;
    for file in files {
        let file = file?;
        let time = file
            .play_time
            .parse::<jiff::Timestamp>()
            .map_err(|error| error::internal(&error))?;
        let played_at_ms = time.as_millisecond();
        let key = PlayKey {
            hash: file.hash,
            played_at_ms,
        };
        known.entry(file.player).or_default().insert(key, file.id);
    }
    Ok(known)
}

/// Reads every score file, and says what the index must change.
fn read_all(players: &[Folder], known: &Known) -> Plan {
    let mut plan = Plan {
        inserts: Vec::new(),
        deletes: Vec::new(),
        player_problems: Vec::new(),
    };
    for player in players {
        let dir = local_dir(&player.folder);
        let scan = match scan_score_files(&dir) {
            Ok(scan) => scan,
            Err(error) => {
                let what = format!("cannot be read: {error}");
                let problem = problems::storage_failed(&dir.display().to_string(), &what);
                plan.player_problems.push((player.path.clone(), problem));
                // Nobody knows what is in it now, so the index keeps what it has.
                continue;
            }
        };
        let existing = known.get(&player.path);
        let mut seen = BTreeMap::<PlayKey, PathBuf>::new();
        for (hash, played_at_ms, path) in scan {
            let key = PlayKey { hash, played_at_ms };
            seen.entry(key).or_insert(path);
        }
        for (key, path) in &seen {
            if existing.is_some_and(|known| known.contains_key(key)) {
                continue;
            }
            match read_score_header(path, &key.hash, key.played_at_ms) {
                Ok(read) => plan.inserts.push(FoundPlay {
                    player: player.clone(),
                    hash: key.hash.clone(),
                    played_at_ms: key.played_at_ms,
                    play: read,
                }),
                Err(error) => {
                    let what = match &error {
                        ReadError::File { source, .. } => format!("cannot be read: {source}"),
                        ReadError::Content { reason, .. } => {
                            format!("cannot be read: {reason}")
                        }
                    };
                    let problem = problems::invalid_file(&path.display().to_string(), &what);
                    plan.player_problems.push((player.path.clone(), problem));
                }
            }
        }
        for (key, &row) in existing.into_iter().flatten() {
            if !seen.contains_key(key) {
                let player = player.path.clone();
                plan.deletes.push((player, key.hash.clone(), row));
            }
        }
    }
    plan
}

/// Writes what one score file says into the index.
fn insert(conn: &Connection, found: &FoundPlay) -> Result<(), Error> {
    let play = &found.play;
    let kind = play
        .r#type
        .as_ref()
        .and_then(buffa::EnumValue::as_known)
        .unwrap_or(Type::TYPE_UNSPECIFIED);
    let time = jiff::Timestamp::from_millisecond(found.played_at_ms)
        .map_err(|error| error::internal(&error))?;
    let play_time = time::text(time);
    let grade = play
        .grade
        .as_ref()
        .and_then(buffa::EnumValue::as_known)
        .map(row::name);
    let judgments = play
        .judgments
        .as_option()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| error::internal(&error))?;
    let sql = "INSERT INTO score_file
        (player, type, hash, play_time, score_percent, ex_score_percent,
            hard_ex_score_percent, grade, passed, fail_offset_seconds, music_rate, judgments)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    conn.prepare_cached(sql)?.execute(params![
        found.player.id,
        row::name(kind),
        found.hash,
        play_time,
        play.score_percent,
        play.ex_score_percent,
        play.hard_ex_score_percent,
        grade,
        play.passed.unwrap_or(false),
        play.fail_offset_seconds,
        play.music_rate,
        judgments,
    ])?;
    Ok(())
}

/// Deletes the file of a play. Before it, the best scores that the game keeps, because the game makes them again from the files that are left.
///
/// # Errors
///
/// If a file cannot be deleted. One that is not there is no error.
pub fn delete(files: &FilesLock, profile: &Path, id: &str) -> Result<(), Error> {
    let dir = local_dir(profile);
    let scan = scan_score_files(&dir).map_err(|error| error::storage_failed(&dir, &error))?;
    let plays = scan
        .into_iter()
        .filter(|(hash, played_at_ms, _)| play_id(hash, *played_at_ms) == id)
        .map(|(_, _, file)| file);
    for file in std::iter::once(index_file(profile)).chain(plays) {
        match files.delete(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(error::storage_failed(&file, &error));
            }
            _ => {}
        }
    }
    Ok(())
}
