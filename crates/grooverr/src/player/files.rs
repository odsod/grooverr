//! The files of the profiles, and their rows in the index.

use std::{collections::HashMap, fs, io, path::Path};

use grooverr_deadsync::profile;
use grooverr_proto::v1::{Problem, game::Type};
use rusqlite::{Connection, Transaction, params};

use super::profiles::{Profile, owner, settle};
use crate::{
    app::App,
    game::{self, Folders},
    server::{
        caller::Caller,
        error::Error,
        files::{FilesLock, NotWritable, conflict_copies, list},
        problems,
        small_files::Found,
        time,
        work::blocking,
    },
    site_profile::changed,
};

/// A profile as its file has it.
#[derive(Debug, Clone)]
pub struct OnDisk {
    /// Such as `games/deadsync-1ab2c3/profiles/{guid}`.
    pub path: String,
    game: String,
    profile: profile::Profile,
    folder: String,
    /// When the file last changed.
    file_time: String,
    /// Grooverr can write in its folder.
    writable: bool,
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
    game: &str,
    folders: &Folders,
    name: &str,
    initials: Option<&str>,
) -> io::Result<OnDisk> {
    let ini = profile::new_ini(name, initials);
    let guid = profile::parse(&ini).map(|profile| profile.guid);
    let guid = guid.unwrap_or_default();
    let existing = list(&folders.profiles)?.unwrap_or_default();
    let existing = existing.iter().filter_map(|folder| folder.file_name());
    let existing = existing.map(|name| name.to_string_lossy().into_owned());
    let folder = profile::folder_name(name, &guid, &existing.collect::<Vec<_>>());
    let folder = folders.profiles.join(folder);
    files.create_dir(&folder)?;
    files.replace(&folder.join(profile::FILE), ini.as_bytes())?;
    read_profile(game, folders.kind, &folder)
}

/// Changes only the lines of the name and the initials, and gives the profile before and after it.
pub fn change(
    files: &FilesLock,
    profile: &Profile,
    name: Option<&str>,
    initials: Option<&Option<String>>,
) -> io::Result<(OnDisk, OnDisk)> {
    change_in(
        files,
        (&profile.game, profile.kind),
        &profile.folder,
        name,
        initials,
    )
}

fn change_in(
    files: &FilesLock,
    (game, kind): (&str, Type),
    folder: &Path,
    name: Option<&str>,
    initials: Option<&Option<String>>,
) -> io::Result<(OnDisk, OnDisk)> {
    let old = read_profile(game, kind, folder)?;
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
    Ok((old, read_profile(game, kind, folder)?))
}

/// A folder that has no player any more is an error, because the caller knew one there.
fn read_profile(game: &str, kind: Type, folder: &Path) -> io::Result<OnDisk> {
    let no_player = || io::Error::other("it has no player any more");
    let folder_name = folder.to_str().ok_or_else(no_player)?;
    let profile = game::read_profile(kind, folder)?.ok_or_else(no_player)?;
    Ok(OnDisk {
        path: format!("{game}/profiles/{}", profile.guid),
        game: game.to_owned(),
        profile,
        folder: folder_name.to_owned(),
        file_time: time::of_file(&fs::metadata(folder.join(game::profile_file(kind)))?),
        writable: game::check_writable(kind, folder).is_ok(),
    })
}

pub fn edits_between(old: &OnDisk, new: &OnDisk) -> Vec<Edit> {
    let (old, new) = (&old.profile, &new.profile);
    let initials = |profile: &profile::Profile| profile.initials.clone().unwrap_or_default();
    let pairs = [
        (true, old.name.clone(), new.name.clone()),
        (false, initials(old), initials(new)),
    ];
    let changed = pairs.into_iter().filter(|(_, old, new)| old != new);
    let edits = changed.map(|(is_name, old_value, value)| Edit {
        is_name,
        value,
        old_value,
    });
    edits.collect()
}

/// Saves a profile, and gives the path of its player. `settle` must follow.
pub fn save(conn: &Connection, found: &OnDisk) -> Result<String, Error> {
    let player = owner(conn, &found.path)?;
    let (name, initials) = (&found.profile.name, &found.profile.initials);
    let sql = "INSERT OR IGNORE INTO player (path, display_name, initials, update_time) VALUES (?, ?, ?, ?)";
    conn.execute(sql, params![player, name, initials, found.file_time])?;
    let sql = "INSERT INTO game_profile (path, game, player, folder, file_time, display_name, initials, writable)
        VALUES (?1, ?2, (SELECT id FROM player WHERE path = ?3), ?4, ?5, ?6, ?7, ?8)
        ON CONFLICT (path) DO UPDATE SET folder = ?4, file_time = ?5, display_name = ?6, initials = ?7, writable = ?8";
    conn.execute(
        sql,
        params![
            found.path,
            found.game,
            player,
            found.folder,
            found.file_time,
            name,
            initials,
            found.writable
        ],
    )?;
    // The profile can be back, or the index new.
    changed::links_of(conn, &player)?;
    Ok(player)
}

/// A second edit before the game knew of the first one keeps the `old_value` of the first: the game still has that.
pub fn insert_edit(conn: &Connection, profile: &str, edit: &Edit) -> Result<(), Error> {
    let sql = "INSERT INTO profile_edit (profile, type, target, value, old_value, update_time) VALUES (?, ?, '', ?, ?, ?)
        ON CONFLICT (profile, type, target) DO UPDATE SET value = excluded.value, update_time = excluded.update_time";
    conn.execute(
        sql,
        params![
            profile,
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

/// What the index has of one game.
#[derive(Default)]
struct Known {
    /// There were profiles, also if the index is new and has none.
    had_some: bool,
    /// By the path of the profile.
    edits: HashMap<String, Vec<Edit>>,
    /// The profiles, by their folder. A file that cannot be read keeps them.
    by_folder: HashMap<String, OnDisk>,
}

/// Brings the profiles of a game up to date, and writes a name or initials again that the game has overwritten.
///
/// Also says if the profiles are there. If none is left, such as with a disk that is not mounted, they are not. Then the index
/// keeps them and all that they have.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(
    app: &App,
    files: &FilesLock,
    game: &str,
    folders: &Folders,
) -> Result<(Found, bool), Error> {
    let of_game = game.to_owned();
    let known = app.db.read(move |conn| known(conn, &of_game)).await?;
    let files = files.clone();
    let (of_game, folders) = (game.to_owned(), folders.clone());
    let read = move || Ok(read_all(&files, &of_game, &folders, &known));
    let Read {
        profiles,
        done,
        found,
    } = blocking(read).await?;
    let there = profiles.is_some();
    let game = game.to_owned();
    let write = move |tx: &Transaction<'_>, _: &mut _| {
        for (path, is_name) in done {
            let sql = "DELETE FROM profile_edit WHERE profile = ? AND type = ?";
            tx.execute(sql, [path.as_str(), edit_type(is_name)])?;
        }
        if let Some(profiles) = profiles {
            save_all(tx, &game, &profiles)?;
        }
        settle(tx)
    };
    app.db.write(&Caller::server(), write).await?;
    Ok((found, there))
}

fn known(conn: &Connection, game: &str) -> Result<Known, Error> {
    Ok(Known {
        had_some: conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM profile_player WHERE profile GLOB ? || '/*')",
            [game],
            |row| row.get(0),
        )?,
        edits: edits(conn, game)?,
        by_folder: saved(conn, game)?
            .into_iter()
            .map(|profile| (profile.folder.clone(), profile))
            .collect(),
    })
}

fn saved(conn: &Connection, game: &str) -> Result<Vec<OnDisk>, Error> {
    let sql = "SELECT path, game, display_name, initials, folder, file_time, writable FROM game_profile WHERE game = ?";
    let mut saved = conn.prepare_cached(sql)?;
    let saved = saved.query_map([game], |row| {
        let path = row.get::<_, String>("path")?;
        let guid = path.rsplit('/').next().unwrap_or_default().to_owned();
        Ok(OnDisk {
            path,
            game: row.get("game")?,
            profile: profile::Profile {
                guid,
                name: row.get("display_name")?,
                initials: row.get("initials")?,
            },
            folder: row.get("folder")?,
            file_time: row.get("file_time")?,
            writable: row.get("writable")?,
        })
    })?;
    Ok(saved.collect::<Result<_, _>>()?)
}

fn edits(conn: &Connection, game: &str) -> Result<HashMap<String, Vec<Edit>>, Error> {
    let sql = "SELECT profile, type, value, old_value FROM profile_edit
        WHERE type IN ('NAME', 'INITIALS') AND profile GLOB ? || '/*'";
    let mut rows = conn.prepare_cached(sql)?;
    let mut rows = rows.query([game])?;
    let mut edits = HashMap::<_, Vec<_>>::new();
    while let Some(row) = rows.next()? {
        let edit = Edit {
            is_name: row.get::<_, String>(1)? == edit_type(true),
            value: row.get(2)?,
            old_value: row.get(3)?,
        };
        edits.entry(row.get(0)?).or_default().push(edit);
    }
    Ok(edits)
}

/// The profiles, the edits that the game has now, and what is wrong.
struct Read {
    /// Not set if nobody knows which ones there are now.
    profiles: Option<Vec<OnDisk>>,
    done: Vec<(String, bool)>,
    found: Found,
}

fn read_all(files: &FilesLock, game: &str, folders: &Folders, known: &Known) -> Read {
    let mut found = Found::default();
    let mut done = Vec::new();
    let mut all = match list(&folders.profiles) {
        Err(error) => {
            let what = format!("cannot be read: {error}");
            let folder = folders.profiles.display().to_string();
            found
                .game_problems
                .push(problems::storage_failed(&folder, &what));
            return Read {
                profiles: None,
                done,
                found,
            };
        }
        Ok(all) => all.unwrap_or_default(),
    };
    // A sync tool keeps its own files here, such as `.stignore`. What we cannot look at stays, because it can be a profile.
    all.retain(|folder| !folder.is_file());
    let mut profiles = Vec::<OnDisk>::new();
    for folder in all {
        let wrong = match game::read_profile(folders.kind, &folder) {
            // A folder without a profile is not wrong: the game makes others too.
            Ok(None) => {
                let what = "cannot be read: it is not there or has no `Guid`";
                keep_old(
                    folders.kind,
                    &folder,
                    known,
                    what,
                    &mut profiles,
                    &mut found,
                );
                continue;
            }
            Ok(Some(_)) => {
                match read_and_repair(files, (game, folders.kind), &folder, known, &mut done) {
                    Ok(profile) => {
                        add(profile, &folder, folders, &mut profiles, &mut found);
                        continue;
                    }
                    Err(error) => error,
                }
            }
            Err(error) => error,
        };
        let what = format!("cannot be read: {wrong}");
        if !keep_old(
            folders.kind,
            &folder,
            known,
            &what,
            &mut profiles,
            &mut found,
        ) {
            let file = folder
                .join(game::profile_file(folders.kind))
                .display()
                .to_string();
            found
                .game_problems
                .push(problems::invalid_file(&file, &what));
        }
    }
    let is_there = !profiles.is_empty();
    let nothing_left =
        problems::nothing_left(&folders.profiles, "players", known.had_some, is_there);
    let profiles = nothing_left.is_none().then_some(profiles);
    found.game_problems.extend(nothing_left);
    Read {
        profiles,
        done,
        found,
    }
}

/// Adds a profile that was read, unless another folder has the same one.
fn add(
    profile: OnDisk,
    folder: &Path,
    folders: &Folders,
    profiles: &mut Vec<OnDisk>,
    found: &mut Found,
) {
    if let Some(other) = profiles.iter().find(|other| other.path == profile.path) {
        let what = format!(
            "is the same player as `{}`, so only that one is used",
            other.folder
        );
        let problem = problems::storage_failed(&profile.folder, &what);
        return found.game_problems.push(problem);
    }
    let copies = copies_of(folder, &profile.profile).into_iter();
    // If the folder with all profiles has the fault too, the game has the problem.
    let fault = folders.check_writable(&folders.profiles).is_ok();
    let fault = fault.then(|| game::check_writable(folders.kind, folder).err());
    let fault = fault.flatten().and_then(NotWritable::fault);
    let wrong = copies.chain(fault);
    let wrong = wrong.map(|problem| (profile.path.clone(), problem));
    found.profile_problems.extend(wrong);
    profiles.push(profile);
}

/// The conflict copies of a profile file, with the name and the initials that are only there.
fn copies_of(folder: &Path, profile: &profile::Profile) -> Vec<Problem> {
    let copies = match conflict_copies(folder, profile::FILE) {
        Ok(copies) => copies,
        Err(error) => {
            let what = format!("cannot be read: {error}");
            let folder = folder.display().to_string();
            return vec![problems::storage_failed(&folder, &what)];
        }
    };
    let copies = copies.iter().map(|file| {
        let what = match fs::read_to_string(file) {
            Ok(ini) => only_in_copy(profile, profile::parse(&ini)),
            Err(error) => format!("It cannot be read: {error}."),
        };
        problems::conflict_copy(file, &what)
    });
    copies.collect()
}

fn only_in_copy(profile: &profile::Profile, copy: Option<profile::Profile>) -> String {
    let Some(copy) = copy else {
        return "It has no player.".to_owned();
    };
    let pairs = [
        ("name", Some(&profile.name), Some(&copy.name)),
        (
            "initials",
            profile.initials.as_ref(),
            copy.initials.as_ref(),
        ),
    ];
    let other = pairs.into_iter().filter(|(_, now, copy)| now != copy);
    let other = other.filter_map(|(what, _, copy)| Some(format!("the {what} `{}`", copy?)));
    let other = other.collect::<Vec<_>>();
    if other.is_empty() {
        return "It has the same name and initials.".to_owned();
    }
    format!("Only the copy has {}.", other.join(" and "))
}

/// Keeps a profile in the index when its file cannot be read, with the problem on it.
fn keep_old(
    kind: Type,
    folder: &Path,
    known: &Known,
    what: &str,
    profiles: &mut Vec<OnDisk>,
    found: &mut Found,
) -> bool {
    let old = folder.to_str().and_then(|name| known.by_folder.get(name));
    let Some(old) = old.cloned() else {
        return false;
    };
    let file = folder.join(game::profile_file(kind)).display().to_string();
    let problem = problems::invalid_file(&file, what);
    found.profile_problems.push((old.path.clone(), problem));
    if !profiles.iter().any(|other| other.path == old.path) {
        profiles.push(old);
    }
    true
}

/// Reads a profile. If the game wrote back the name or initials from before an edit, it writes those of the edit again.
fn read_and_repair(
    files: &FilesLock,
    (game, kind): (&str, Type),
    folder: &Path,
    known: &Known,
    done: &mut Vec<(String, bool)>,
) -> io::Result<OnDisk> {
    let found = read_profile(game, kind, folder)?;
    let old = known.by_folder.values().find(|old| old.path == found.path);
    let is_ours = old.is_some_and(|old| old.file_time == found.file_time);
    let (mut name, mut initials) = (None, None);
    for edit in known.edits.get(&found.path).into_iter().flatten() {
        let now = if edit.is_name {
            Some(found.profile.name.as_str())
        } else {
            found.profile.initials.as_deref()
        };
        if now.unwrap_or_default() == edit.old_value {
            if edit.is_name {
                name = Some(edit.value.as_str());
            } else {
                initials = Some(Some(edit.value.clone()));
            }
        } else if !is_ours {
            // The game has it now, or the player chose another one there.
            done.push((found.path.clone(), edit.is_name));
        }
    }
    // Without the right to write, it waits until there is one.
    if !found.writable || (name.is_none() && initials.is_none()) {
        return Ok(found);
    }
    Ok(change_in(files, (game, kind), folder, name, initials.as_ref())?.1)
}

/// Saves the profiles that are new or changed, and removes those that are gone.
fn save_all(conn: &Connection, game: &str, profiles: &[OnDisk]) -> Result<(), Error> {
    let saved = saved(conn, game)?.into_iter();
    let mut old = saved
        .map(|profile| (profile.path.clone(), profile))
        .collect::<HashMap<_, _>>();
    let mut changed = Vec::new();
    for profile in profiles {
        let same = old.remove(&profile.path).is_some_and(|old| {
            old.folder == profile.folder
                && old.file_time == profile.file_time
                && old.writable == profile.writable
        });
        if !same {
            changed.push(profile);
        }
    }
    for path in old.keys() {
        changed::profile(conn, path)?;
        conn.execute("DELETE FROM game_profile WHERE path = ?", [path])?;
    }
    for profile in changed {
        save(conn, profile)?;
    }
    Ok(())
}

/// Writes what is wrong with each profile of a game, after all files of it were read.
///
/// # Errors
///
/// If the database cannot be written.
pub fn save_problems(
    conn: &Connection,
    game: &str,
    found: &[(String, Problem)],
) -> Result<(), Error> {
    let mut by_profile = HashMap::<&str, Vec<Problem>>::new();
    for (profile, problem) in found {
        by_profile.entry(profile).or_default().push(problem.clone());
    }
    let mut paths = conn.prepare_cached("SELECT path FROM game_profile WHERE game = ?")?;
    let paths = paths.query_map([game], |row| row.get::<_, String>(0))?;
    for path in paths.collect::<Result<Vec<_>, _>>()? {
        let problems = by_profile.remove(path.as_str()).unwrap_or_default();
        conn.execute(
            "UPDATE game_profile SET problems = ?1 WHERE path = ?2 AND problems <> ?1",
            [&problems::to_json(&problems)?, &path],
        )?;
    }
    Ok(())
}
