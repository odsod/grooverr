//! The score files of the players, and their rows in the index. Only the game writes the files. A user can delete one.

use std::{
    collections::{BTreeMap, HashMap},
    io,
    path::{Path, PathBuf},
};

use grooverr_core::id;
use grooverr_deadsync::score::{
    ReadError, index_file, local_dir, read_score_header, scan_score_files,
};
use grooverr_proto::v1::{Play, Problem, play::Type};
use rusqlite::{Connection, Transaction, params};

use crate::{
    app::App,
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

/// One play row from the index.
struct PlayRow {
    /// The path of the player.
    player: String,
    /// The chart hash or course hash.
    hash: String,
    /// The time of the play, as text.
    play_time: String,
    /// The path of the play in the API.
    path: String,
}

/// The path of each play row in the index, by player and play.
type Known = HashMap<String, HashMap<PlayKey, String>>;

/// A play that a file gave, before it is in the index.
struct FoundPlay {
    player: Folder,
    hash: String,
    played_at_ms: i64,
    play: Play,
}

struct Plan {
    inserts: Vec<FoundPlay>,
    deletes: Vec<String>,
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
    let changed = !plan.inserts.is_empty() || !plan.deletes.is_empty();
    let inserts = plan.inserts;
    let deletes = plan.deletes;
    let player_problems = plan.player_problems;
    if !changed {
        return Ok(Found { player_problems });
    }
    let write = move |tx: &Transaction<'_>, _: &mut Changes| {
        for path in &deletes {
            tx.execute("DELETE FROM play WHERE path = ?", [path])?;
        }
        for found in &inserts {
            insert(tx, found)?;
        }
        Ok(())
    };
    app.db.write(&Caller::server(), write).await?;
    Ok(Found { player_problems })
}

/// The plays that the index has.
///
/// # Errors
///
/// If the database cannot be read.
fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known = Known::new();
    let sql = "SELECT player.path, play.hash, play.play_time, play.path
        FROM play
            JOIN player ON player.id = play.player";
    let mut statement = conn.prepare_cached(sql)?;
    let plays = statement.query_map([], |row| {
        Ok(PlayRow {
            player: row.get(0)?,
            hash: row.get(1)?,
            play_time: row.get(2)?,
            path: row.get(3)?,
        })
    })?;
    for play in plays {
        let play = play?;
        let time = play
            .play_time
            .parse::<jiff::Timestamp>()
            .map_err(|error| error::internal(&error))?;
        let played_at_ms = time.as_millisecond();
        let key = PlayKey {
            hash: play.hash,
            played_at_ms,
        };
        known.entry(play.player).or_default().insert(key, play.path);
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
        for (key, path) in existing.into_iter().flatten() {
            if !seen.contains_key(key) {
                plan.deletes.push(path.clone());
            }
        }
    }
    plan
}

/// Writes one play into the index.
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
    let path = format!(
        "{}/plays/{}",
        found.player.path,
        play_id(&found.hash, found.played_at_ms)
    );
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
    let sql = "INSERT INTO play
        (path, player, type, hash, play_time, score_percent, ex_score_percent,
            hard_ex_score_percent, grade, passed, fail_offset_seconds, music_rate, judgments)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    conn.prepare_cached(sql)?.execute(params![
        path,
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

/// The ID of a play: its date in UTC and a hash of what was played and when.
fn play_id(hash: &str, played_at_ms: i64) -> String {
    let time =
        jiff::Timestamp::from_millisecond(played_at_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    let date = time.to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
    let digest = id::sha256(format!("{hash}\0{played_at_ms}").as_bytes());
    format!("{date}-{}", &digest[..6])
}
