//! The score files of the players, and their rows in the index. Only the game writes the files. A user can delete one.

use std::{
    collections::{BTreeMap, HashMap},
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
    player::Profile,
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
    site_profile::changed,
};

/// What a play is known by: what was played, and when.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct PlayKey {
    /// The chart hash or course hash, or the text of the file if a game saves no hash.
    pub(crate) hash: String,
    /// The time of the play, in milliseconds.
    pub(crate) played_at_ms: i64,
}

/// A score file that the index has.
struct FileRow {
    id: i64,
    /// The path of the profile.
    profile: String,
    /// The chart hash or course hash.
    hash: String,
    /// The time of the play, as text.
    play_time: String,
}

/// The row of each score file in the index, by profile and play.
type Known = HashMap<String, HashMap<PlayKey, i64>>;

/// A play that a file gave, before it is in the index.
struct FoundPlay {
    profile: Profile,
    key: PlayKey,
    play: Play,
}

/// What the index must change, so that it has the plays that the files have.
pub(crate) struct Plan {
    known: Known,
    inserts: Vec<FoundPlay>,
    /// The path of the player, the hash, and the row.
    deletes: Vec<(String, String, i64)>,
}

impl Plan {
    /// A plan without changes.
    ///
    /// # Errors
    ///
    /// If the database cannot be read.
    pub(crate) fn new(conn: &Connection) -> Result<Self, Error> {
        Ok(Self {
            known: known(conn)?,
            inserts: Vec::new(),
            deletes: Vec::new(),
        })
    }

    /// Plans what makes these the plays of the profile.
    pub(crate) fn compare(&mut self, profile: &Profile, plays: BTreeMap<PlayKey, Play>) {
        self.delete_others(profile, |key| plays.contains_key(key));
        for (key, play) in plays {
            if !self.knows(profile, &key) {
                self.insert(profile, key, play);
            }
        }
    }

    fn knows(&self, profile: &Profile, key: &PlayKey) -> bool {
        let known = self.known.get(&profile.path);
        known.is_some_and(|known| known.contains_key(key))
    }

    fn insert(&mut self, profile: &Profile, key: PlayKey, play: Play) {
        self.inserts.push(FoundPlay {
            profile: profile.clone(),
            key,
            play,
        });
    }

    fn delete_others(&mut self, profile: &Profile, is_there: impl Fn(&PlayKey) -> bool) {
        for (key, &row) in self.known.get(&profile.path).into_iter().flatten() {
            if !is_there(key) {
                let player = profile.player.clone();
                self.deletes.push((player, key.hash.clone(), row));
            }
        }
    }

    /// Writes the changes into the index, and makes the plays again that they touch.
    ///
    /// # Errors
    ///
    /// If the database cannot be used.
    pub(crate) async fn save(self, app: &App) -> Result<(), Error> {
        // Also what a link or a profile that came back has marked.
        let marked = app.db.read(|conn| changed::next(conn, 1)).await?;
        let (inserts, deletes) = (self.inserts, self.deletes);
        if inserts.is_empty() && deletes.is_empty() && marked.is_empty() {
            return Ok(());
        }
        let write = move |tx: &Transaction<'_>, _: &mut Changes| {
            for (player, hash, row) in &deletes {
                tx.execute("DELETE FROM score_file WHERE id = ?", [row])?;
                changed::chart(tx, player, hash)?;
            }
            for found in &inserts {
                insert(tx, found)?;
                changed::chart(tx, &found.profile.player, &found.key.hash)?;
            }
            settle(tx)
        };
        app.db.write(&Caller::server(), write).await
    }
}

/// Reads the score files of these profiles and writes the new and gone plays into the index. Score files are never written.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(app: &App, _: &FilesLock, profiles: &[Profile]) -> Result<Found, Error> {
    let mut plan = app.db.read(Plan::new).await?;
    let profiles = profiles.to_vec();
    let read = move || {
        let profile_problems = read_all(&profiles, &mut plan);
        Ok((plan, profile_problems))
    };
    let (plan, profile_problems) = blocking(read).await?;
    plan.save(app).await?;
    Ok(Found {
        profile_problems,
        ..Found::default()
    })
}

/// The score files that the index has.
///
/// # Errors
///
/// If the database cannot be read.
fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known = Known::new();
    let sql =
        "SELECT score_file.id, game_profile.path AS profile, score_file.hash, score_file.play_time
        FROM score_file
            JOIN game_profile ON game_profile.id = score_file.profile";
    let mut statement = conn.prepare_cached(sql)?;
    let files = statement.query_map([], |row| {
        Ok(FileRow {
            id: row.get("id")?,
            profile: row.get("profile")?,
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
        known.entry(file.profile).or_default().insert(key, file.id);
    }
    Ok(known)
}

/// Reads every score file that is new, and gives what is wrong with them.
fn read_all(profiles: &[Profile], plan: &mut Plan) -> Vec<(String, Problem)> {
    let mut wrong = Vec::new();
    for profile in profiles {
        let dir = local_dir(&profile.folder);
        let scan = match scan_score_files(&dir) {
            Ok(scan) => scan,
            Err(error) => {
                let what = format!("cannot be read: {error}");
                let problem = problems::storage_failed(&dir.display().to_string(), &what);
                wrong.push((profile.path.clone(), problem));
                // Nobody knows what is in it now, so the index keeps what it has.
                continue;
            }
        };
        let mut seen = BTreeMap::<PlayKey, PathBuf>::new();
        for (hash, played_at_ms, path) in scan {
            let key = PlayKey { hash, played_at_ms };
            seen.entry(key).or_insert(path);
        }
        plan.delete_others(profile, |key| seen.contains_key(key));
        for (key, path) in seen {
            if plan.knows(profile, &key) {
                continue;
            }
            match read_score_header(&path, &key.hash, key.played_at_ms) {
                Ok(read) => plan.insert(profile, key, read),
                Err(error) => {
                    let what = match &error {
                        ReadError::File { source, .. } => format!("cannot be read: {source}"),
                        ReadError::Content { reason, .. } => {
                            format!("cannot be read: {reason}")
                        }
                    };
                    let problem = problems::invalid_file(&path.display().to_string(), &what);
                    wrong.push((profile.path.clone(), problem));
                }
            }
        }
    }
    wrong
}

/// Writes what one score file says into the index.
fn insert(conn: &Connection, found: &FoundPlay) -> Result<(), Error> {
    let play = &found.play;
    let kind = play
        .r#type
        .as_ref()
        .and_then(buffa::EnumValue::as_known)
        .unwrap_or(Type::TYPE_UNSPECIFIED);
    let time = jiff::Timestamp::from_millisecond(found.key.played_at_ms)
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
        (profile, type, hash, play_time, score_percent, ex_score_percent,
            hard_ex_score_percent, grade, passed, fail_offset_seconds, music_rate, judgments)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    conn.prepare_cached(sql)?.execute(params![
        found.profile.id,
        row::name(kind),
        found.key.hash,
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
/// If a file cannot be deleted.
pub fn delete(files: &FilesLock, profile: &Path, id: &str) -> Result<(), Error> {
    let dir = local_dir(profile);
    let scan = scan_score_files(&dir).map_err(|error| error::storage_failed(&dir, &error))?;
    let plays = scan
        .into_iter()
        .filter(|(hash, played_at_ms, _)| play_id(hash, *played_at_ms) == id)
        .map(|(_, _, file)| file);
    for file in std::iter::once(index_file(profile)).chain(plays) {
        files
            .delete(&file)
            .map_err(|error| error::storage_failed(&file, &error))?;
    }
    Ok(())
}
