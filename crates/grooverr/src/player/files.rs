//! The profiles of the players, and their rows in the index.

use std::{collections::HashMap, fs, io, path::Path};

use grooverr_deadsync::profile;
use grooverr_proto::v1::{Player, Problem};
use rusqlite::{Connection, Transaction, params};

use crate::{
    app::App,
    indexer_player::changed,
    server::{
        caller::Caller,
        created,
        error::Error,
        files::{FilesLock, conflict_copies, list},
        problems,
        small_files::{self, Found},
        time,
        work::blocking,
    },
};

/// The key of the problems of the server with the profiles.
const PROBLEMS: &str = "players";

/// A player as the files have it.
#[derive(Debug, Clone)]
pub struct OnDisk {
    pub player: Player,
    folder: String,
    /// When the file last changed.
    file_time: String,
}

/// A name or initials that a client changed, until the game has it too. While somebody plays, the game writes back what it
/// had.
pub struct Edit {
    pub is_name: bool,
    value: String,
    old_value: String,
}

/// Makes only the file with the name. The game makes the others itself, also those with login keys.
pub fn create(
    files: &FilesLock,
    profiles: &Path,
    name: &str,
    initials: Option<&str>,
) -> io::Result<OnDisk> {
    let ini = profile::new_ini(name, initials);
    let guid = profile::player(&ini).and_then(|player| player.path);
    let guid = guid.unwrap_or_default().replace("players/", "");
    let existing = list(profiles)?.unwrap_or_default();
    let existing = existing.iter().filter_map(|folder| folder.file_name());
    let existing = existing.map(|name| name.to_string_lossy().into_owned());
    let folder = profile::folder_name(name, &guid, &existing.collect::<Vec<_>>());
    let folder = profiles.join(folder);
    files.create_dir(&folder)?;
    files.replace(&folder.join(profile::FILE), ini.as_bytes())?;
    read_profile(&folder)
}

/// Changes only the lines of the name and the initials, and gives the player before and after it.
pub fn change(
    files: &FilesLock,
    folder: &Path,
    name: Option<&str>,
    initials: Option<&Option<String>>,
) -> io::Result<(Player, OnDisk)> {
    let old = read_profile(folder)?;
    let file = folder.join(profile::FILE);
    let ini = fs::read_to_string(&file)?;
    let mut new = ini.clone();
    if let Some(name) = name {
        new = profile::with_name(&new, name);
    }
    if let Some(initials) = initials {
        new = profile::with_initials(&new, initials.as_deref());
    }
    if new != ini {
        files.replace(&file, new.as_bytes())?;
    }
    Ok((old.player, read_profile(folder)?))
}

/// A folder that has no player any more is an error, because the caller knew one there.
fn read_profile(folder: &Path) -> io::Result<OnDisk> {
    let no_player = || io::Error::other("it has no player any more");
    let folder_name = folder.to_str().ok_or_else(no_player)?;
    Ok(OnDisk {
        player: profile::read(folder)?.ok_or_else(no_player)?,
        folder: folder_name.to_owned(),
        file_time: time::of_file(&fs::metadata(folder.join(profile::FILE))?),
    })
}

pub fn edits_between(old: &Player, new: &Player) -> Vec<Edit> {
    let pairs = [
        (true, &old.display_name, &new.display_name),
        (false, &old.initials, &new.initials),
    ];
    let changed = pairs.into_iter().filter(|(_, old, new)| old != new);
    let edits = changed.map(|(is_name, old, new)| Edit {
        is_name,
        value: new.clone().unwrap_or_default(),
        old_value: old.clone().unwrap_or_default(),
    });
    edits.collect()
}

pub fn save(conn: &Connection, found: &OnDisk) -> Result<(), Error> {
    let player = &found.player;
    let sql = "INSERT INTO player (path, folder, file_time, display_name, initials, update_time)
        VALUES (?1, ?2, ?3, ?4, ?5, ?3)
        ON CONFLICT (path) DO UPDATE SET folder = ?2, file_time = ?3, display_name = ?4, initials = ?5, update_time = ?3";
    conn.execute(
        sql,
        params![
            player.path,
            found.folder,
            found.file_time,
            player.display_name,
            player.initials
        ],
    )?;
    // The profile can be back, or the index new.
    changed::links_of(conn, player.path.as_deref().unwrap_or_default())
}

/// A second edit before the game knew of the first one keeps the `old_value` of the first: the game still has that.
pub fn insert_edit(conn: &Connection, player: &str, edit: &Edit) -> Result<(), Error> {
    let sql = "INSERT INTO player_edit (player, type, target, value, old_value, update_time) VALUES (?, ?, '', ?, ?, ?)
        ON CONFLICT (player, type, target) DO UPDATE SET value = excluded.value, update_time = excluded.update_time";
    conn.execute(
        sql,
        params![
            player,
            edit_type(edit.is_name),
            edit.value,
            edit.old_value,
            time::now()
        ],
    )?;
    Ok(())
}

fn edit_type(is_name: bool) -> &'static str {
    if is_name { "NAME" } else { "INITIALS" }
}

/// What the index has.
#[derive(Default)]
struct Known {
    /// The time of each file, by the path of the player.
    file_times: HashMap<String, String>,
    /// There were players, also if the index is new and has none.
    had_some: bool,
    edits: HashMap<String, Vec<Edit>>,
    /// The players, by their folder. A profile file that cannot be read keeps them.
    by_folder: HashMap<String, OnDisk>,
}

/// Brings the players up to date with the profiles, and writes a name or initials again that the game has overwritten.
///
/// Gives nothing if the folder of the players is gone, such as a disk that is not mounted. Then the index keeps the players
/// and all that they have.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(app: &App, files: &FilesLock) -> Result<Option<Found>, Error> {
    let known = app.db.read(known).await?;
    let profiles = app.config.profiles_dir.clone();
    let files = files.clone();
    let read = move || Ok(read_all(&files, &profiles, &known));
    let Profiles {
        players,
        done,
        server_problems,
        player_problems,
    } = blocking(read).await?;
    let there = players.is_some();
    let write = move |tx: &Transaction<'_>, _: &mut _| {
        for (path, is_name) in done {
            let sql = "DELETE FROM player_edit WHERE player = ? AND type = ?";
            tx.execute(sql, [path.as_str(), edit_type(is_name)])?;
        }
        small_files::set_problems(tx, PROBLEMS, &server_problems)?;
        if let Some(players) = players {
            save_all(tx, &players)?;
        }
        Ok(())
    };
    app.db.write(&Caller::server(), write).await?;
    Ok(there.then_some(Found { player_problems }))
}

fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known = Known::default();
    let mut players =
        conn.prepare_cached("SELECT path, folder, file_time, display_name, initials FROM player")?;
    let players = players.query_map([], |row| {
        let path: String = row.get(0)?;
        let folder: String = row.get(1)?;
        let file_time: String = row.get(2)?;
        let player = Player {
            path: Some(path.clone()),
            display_name: row.get(3)?,
            initials: row.get(4)?,
            ..Player::default()
        };
        Ok((
            (path, file_time.clone()),
            (
                folder.clone(),
                OnDisk {
                    player,
                    folder,
                    file_time,
                },
            ),
        ))
    })?;
    for row in players {
        let ((path, file_time), (folder, player)) = row?;
        known.file_times.insert(path, file_time);
        known.by_folder.insert(folder, player);
    }
    let sql = "SELECT EXISTS (SELECT 1 FROM user WHERE player IS NOT NULL)";
    known.had_some = !known.file_times.is_empty()
        || !created::list(conn, "players")?.is_empty()
        || conn.query_row(sql, [], |row| row.get(0))?;
    let sql =
        "SELECT player, type, value, old_value FROM player_edit WHERE type IN ('NAME', 'INITIALS')";
    let mut edits = conn.prepare_cached(sql)?;
    let mut edits = edits.query([])?;
    while let Some(row) = edits.next()? {
        let edit = Edit {
            is_name: row.get::<_, String>(1)? == edit_type(true),
            value: row.get(2)?,
            old_value: row.get(3)?,
        };
        known.edits.entry(row.get(0)?).or_default().push(edit);
    }
    Ok(known)
}

/// The players, the edits that the game has now, and what is wrong. No players at all means that the folder is gone, and not
/// that they are.
struct Profiles {
    players: Option<Vec<OnDisk>>,
    done: Vec<(String, bool)>,
    /// What is wrong with the folder of the players.
    server_problems: Vec<Problem>,
    /// What is wrong with one player.
    player_problems: Vec<(String, Problem)>,
}

fn read_all(files: &FilesLock, profiles: &Path, known: &Known) -> Profiles {
    let folder = profiles.display().to_string();
    let mut folders = match list(profiles) {
        Err(error) => {
            let problem = problems::storage_failed(&folder, &format!("cannot be read: {error}"));
            return Profiles {
                players: None,
                done: Vec::new(),
                server_problems: vec![problem],
                player_problems: Vec::new(),
            };
        }
        Ok(folders) => folders.unwrap_or_default(),
    };
    // A sync tool keeps its own files here, such as `.stignore`. What we cannot look at stays, because it can be a player.
    folders.retain(|folder| !folder.is_file());
    if folders.is_empty() && known.had_some {
        let what = "is gone or empty, but had players before. Is its disk there";
        let problem = problems::storage_failed(&folder, what);
        return Profiles {
            players: None,
            done: Vec::new(),
            server_problems: vec![problem],
            player_problems: Vec::new(),
        };
    }
    let mut players = Vec::<OnDisk>::new();
    let mut done = Vec::new();
    let mut server_problems = Vec::new();
    let mut player_problems = Vec::new();
    for folder in folders {
        match profile::read(&folder) {
            // A folder without a player is not wrong: the game makes others too.
            Ok(None) => {
                keep_old(
                    &folder,
                    known,
                    "cannot be read: it is not there or has no `Guid`",
                    &mut players,
                    &mut player_problems,
                );
            }
            Err(error) => {
                let what = format!("cannot be read: {error}");
                if !keep_old(&folder, known, &what, &mut players, &mut player_problems) {
                    let file = folder.join(profile::FILE).display().to_string();
                    server_problems.push(problems::invalid_file(&file, &what));
                }
            }
            Ok(Some(_)) => match read_and_repair(files, &folder, known, &mut done) {
                Ok(found) => match players
                    .iter()
                    .find(|other| other.player.path == found.player.path)
                {
                    None => {
                        player_problems.extend(copies_of(&folder, &found.player));
                        players.push(found);
                    }
                    Some(other) => {
                        let what = format!(
                            "is the same player as `{}`, so only that one is used",
                            other.folder
                        );
                        server_problems.push(problems::storage_failed(&found.folder, &what));
                    }
                },
                Err(error) => {
                    let what = format!("cannot be read: {error}");
                    if !keep_old(&folder, known, &what, &mut players, &mut player_problems) {
                        let file = folder.join(profile::FILE).display().to_string();
                        server_problems.push(problems::invalid_file(&file, &what));
                    }
                }
            },
        }
    }
    Profiles {
        players: Some(players),
        done,
        server_problems,
        player_problems,
    }
}

/// The conflict copies of the profile file of a player, with the name and the initials that are only there.
fn copies_of(folder: &Path, player: &Player) -> Vec<(String, Problem)> {
    let path = player.path.clone().unwrap_or_default();
    let copies = match conflict_copies(folder, profile::FILE) {
        Ok(copies) => copies,
        Err(error) => {
            let what = format!("cannot be read: {error}");
            let folder = folder.display().to_string();
            return vec![(path, problems::storage_failed(&folder, &what))];
        }
    };
    let copies = copies.iter().map(|file| {
        let what = match fs::read_to_string(file) {
            Ok(ini) => only_in_copy(player, profile::player(&ini).as_ref()),
            Err(error) => format!("It cannot be read: {error}."),
        };
        (path.clone(), problems::conflict_copy(file, &what))
    });
    copies.collect()
}

fn only_in_copy(player: &Player, copy: Option<&Player>) -> String {
    let Some(copy) = copy else {
        return "It has no player.".to_owned();
    };
    let pairs = [
        ("name", &player.display_name, &copy.display_name),
        ("initials", &player.initials, &copy.initials),
    ];
    let other = pairs.into_iter().filter(|(_, now, copy)| now != copy);
    let other =
        other.filter_map(|(what, _, copy)| Some(format!("the {what} `{}`", copy.as_ref()?)));
    let other = other.collect::<Vec<_>>();
    if other.is_empty() {
        return "It has the same name and initials.".to_owned();
    }
    format!("Only the copy has {}.", other.join(" and "))
}

/// Keeps a player in the index when their profile file cannot be read, with the problem on the player.
fn keep_old(
    folder: &Path,
    known: &Known,
    what: &str,
    players: &mut Vec<OnDisk>,
    wrong: &mut Vec<(String, Problem)>,
) -> bool {
    let Some(old) = folder
        .to_str()
        .and_then(|name| known.by_folder.get(name))
        .cloned()
    else {
        return false;
    };
    let file = folder.join(profile::FILE).display().to_string();
    let path = old.player.path.clone().unwrap_or_default();
    wrong.push((path, problems::invalid_file(&file, what)));
    if !players
        .iter()
        .any(|other| other.player.path == old.player.path)
    {
        players.push(old);
    }
    true
}

/// Reads a profile. If the game wrote back the name or initials from before an edit, it writes those of the edit again.
fn read_and_repair(
    files: &FilesLock,
    folder: &Path,
    known: &Known,
    done: &mut Vec<(String, bool)>,
) -> io::Result<OnDisk> {
    let found = read_profile(folder)?;
    let path = found.player.path.clone().unwrap_or_default();
    let is_ours = known.file_times.get(&path) == Some(&found.file_time);
    let (mut name, mut initials) = (None, None);
    for edit in known.edits.get(&path).into_iter().flatten() {
        let now = if edit.is_name {
            &found.player.display_name
        } else {
            &found.player.initials
        };
        if now.as_deref().unwrap_or_default() == edit.old_value {
            if edit.is_name {
                name = Some(edit.value.as_str());
            } else {
                initials = Some(Some(edit.value.clone()));
            }
        } else if !is_ours {
            // The game has it now, or the player chose another one there.
            done.push((path.clone(), edit.is_name));
        }
    }
    if name.is_none() && initials.is_none() {
        return Ok(found);
    }
    Ok(change(files, folder, name, initials.as_ref())?.1)
}

/// Saves the players that are new or changed, and removes those that are gone.
fn save_all(conn: &Connection, players: &[OnDisk]) -> Result<(), Error> {
    let sql = "SELECT path, folder, file_time FROM player";
    let mut old = conn.prepare_cached(sql)?;
    let old = old.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            (row.get::<_, String>(1)?, row.get::<_, String>(2)?),
        ))
    })?;
    let mut old = old.collect::<Result<HashMap<_, _>, _>>()?;
    let mut changed = Vec::new();
    for player in players {
        let path = player.player.path.as_deref().unwrap_or_default();
        let same = old
            .remove(path)
            .is_some_and(|(folder, time)| folder == player.folder && time == player.file_time);
        if !same {
            changed.push(player);
        }
    }
    for path in old.keys() {
        conn.execute("DELETE FROM player WHERE path = ?", [path])?;
        created::remove(conn, path)?;
    }
    for player in changed {
        save(conn, player)?;
    }
    Ok(())
}

/// Writes what is wrong with the files of each player, after all of them were read.
///
/// # Errors
///
/// If the database cannot be written.
pub fn save_problems(conn: &Connection, found: &[(String, Problem)]) -> Result<(), Error> {
    let mut by_player = HashMap::<&str, Vec<Problem>>::new();
    for (player, problem) in found {
        by_player.entry(player).or_default().push(problem.clone());
    }
    let mut paths = conn.prepare_cached("SELECT path FROM player")?;
    let paths = paths.query_map([], |row| row.get::<_, String>(0))?;
    for path in paths.collect::<Result<Vec<_>, _>>()? {
        let problems = by_player.remove(path.as_str()).unwrap_or_default();
        conn.execute(
            "UPDATE player SET problems = ?1 WHERE path = ?2 AND problems <> ?1",
            [&problems::to_json(&problems)?, &path],
        )?;
    }
    Ok(())
}
