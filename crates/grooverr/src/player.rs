//! `PlayerService`: the profiles of the game. The truth is in `profile.ini` (ADR-0005).

mod stats;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_deadsync::profile;
use grooverr_proto::v1::{
    CreatePlayerRequest, GetPlayerRequest, GetPlayerStatsRequest, ListPlayersRequest,
    ListPlayersResponse, Player, PlayerService, PlayerStats, Problem, UpdatePlayerRequest,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        files::FilesLock,
        mask,
        page::{self, Page},
        problems, row,
        small_files::{self, Found},
        time,
        work::blocking,
    },
};

const SELECT: &str = "SELECT player.*, created.create_time FROM player LEFT JOIN created ON created.path = player.path";

/// The key of the problems of the server with the profiles.
const PROBLEMS: &str = "players";

/// A player as the files have it.
#[derive(Debug, Clone)]
struct OnDisk {
    player: Player,
    folder: String,
    /// When the file last changed.
    file_time: String,
}

/// A name or initials that a client changed, until the game has it too. While somebody plays, the game writes back what it
/// had.
struct Edit {
    is_name: bool,
    value: String,
    old_value: String,
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl PlayerService for App {
    async fn get_player(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetPlayerRequest>,
    ) -> ServiceResult<Player> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_players(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListPlayersRequest>,
    ) -> ServiceResult<ListPlayersResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        Response::ok(self.db.read(move |conn| list(conn, &page)).await?)
    }

    async fn get_player_stats(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetPlayerStatsRequest>,
    ) -> ServiceResult<PlayerStats> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| stats::get(conn, &path)).await?)
    }

    async fn create_player(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreatePlayerRequest>,
    ) -> ServiceResult<Player> {
        let player = request.to_owned_message().player;
        let player = player.into_option().expect("required");
        let name = name_of(&player)?;
        let files = self.files.lock().await;
        let wanted = name.clone();
        self.db
            .read(move |conn| check_name(conn, &wanted, None))
            .await?;
        let profiles = self.config.profiles_dir.clone();
        let made = blocking(move || {
            make_profile(&files, &profiles, &name, player.initials.as_deref())
                .map_err(|error| error::storage_failed(&profiles, &error))
        });
        let made = made.await?;
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            save(tx, &made)?;
            let path = made.player.path.as_deref().expect("a profile has a `Guid`");
            created::set(tx, path)?;
            let player = get(tx, path)?;
            changes.create(path, player.display_name.as_deref().unwrap_or_default());
            Ok(player)
        });
        Response::ok(created.await?)
    }

    async fn update_player(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdatePlayerRequest>,
    ) -> ServiceResult<Player> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let new = request.player.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &new);
        let has = |name| fields.iter().any(|field| field == name);
        let name = has("display_name").then(|| name_of(&new)).transpose()?;
        let initials = has("initials").then_some(new.initials);

        let files = self.files.lock().await;
        let wanted = name.clone();
        let folder = self.db.read(move |conn| {
            let folder = folder_of(conn, &path)?;
            if let Some(name) = &wanted {
                check_name(conn, name, Some(&path))?;
            }
            Ok(folder)
        });
        let folder = PathBuf::from(folder.await?);
        let changed = blocking(move || {
            change_profile(&files, &folder, name.as_deref(), initials.as_ref())
                .map_err(|error| error::storage_failed(&folder, &error))
        });
        let (old, new) = changed.await?;
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let edits = edits_between(&old, &new.player);
            save(tx, &new)?;
            let path = new.player.path.as_deref().expect("a profile has a `Guid`");
            for edit in &edits {
                insert_edit(tx, path, edit)?;
            }
            let fields = edits.iter().map(|edit| {
                let field = if edit.is_name {
                    "display_name"
                } else {
                    "initials"
                };
                field.to_owned()
            });
            let player = get(tx, path)?;
            let name = player.display_name.as_deref().unwrap_or_default();
            changes.update(path, name, fields.collect());
            Ok(player)
        });
        Response::ok(updated.await?)
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Player> {
    Ok(Player {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        problems: row::problems(row)?,
        initials: row.get("initials")?,
        ..Player::default()
    })
}

/// Reads one player.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Player, Error> {
    let player = conn
        .query_row(&format!("{SELECT} WHERE player.path = ?"), [path], from_row)
        .optional()?;
    player.ok_or_else(|| error::not_found(path))
}

/// The folder of the profile.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn folder_of(conn: &Connection, path: &str) -> Result<String, Error> {
    let sql = "SELECT folder FROM player WHERE path = ?";
    let folder = conn.query_row(sql, [path], |row| row.get(0)).optional()?;
    folder.ok_or_else(|| error::not_found(path))
}

/// A player, and the folder of its profile.
#[derive(Debug, Clone)]
pub struct Folder {
    /// The ID in the database.
    pub id: i64,
    /// Such as `players/ann`.
    pub path: String,
    /// Where the profile files are.
    pub folder: PathBuf,
}

/// One player, and the folder of its profile.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn folder(conn: &Connection, path: &str) -> Result<Folder, Error> {
    folders(conn)?
        .into_iter()
        .find(|player| player.path == path)
        .ok_or_else(|| error::not_found(path))
}

/// All players, by their path.
///
/// # Errors
///
/// If the database cannot be read.
pub fn folders(conn: &Connection) -> Result<Vec<Folder>, Error> {
    let sql = "SELECT id, path, folder FROM player ORDER BY path";
    let mut players = conn.prepare_cached(sql)?;
    let players = players.query_map([], |row| {
        Ok(Folder {
            id: row.get(0)?,
            path: row.get(1)?,
            folder: row.get::<_, String>(2)?.into(),
        })
    })?;
    Ok(players.collect::<Result<_, _>>()?)
}

fn list(conn: &Connection, page: &Page) -> Result<ListPlayersResponse, Error> {
    let total = conn.query_row("SELECT count(*) FROM player", [], |row| row.get(0))?;
    let sql = format!(
        "{SELECT} ORDER BY player.display_name COLLATE NOCASE, player.path LIMIT ? OFFSET ?"
    );
    let mut players = conn.prepare(&sql)?;
    let players = players.query_map([page.size, page.offset], from_row)?;
    Ok(ListPlayersResponse {
        results: players.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListPlayersResponse::default()
    })
}

/// The name, as the game reads it from the file.
fn name_of(player: &Player) -> Result<String, Error> {
    let name = player.display_name.as_deref().unwrap_or_default().trim();
    if name.is_empty() {
        let why = "A player must have a name that is not only spaces.";
        return Err(error::invalid_field("player.display_name", why));
    }
    Ok(name.to_owned())
}

fn check_name(conn: &Connection, name: &str, but: Option<&str>) -> Result<(), Error> {
    let sql = "SELECT path FROM player WHERE display_name = ? AND path IS NOT ?";
    let other = conn.query_row(sql, params![name, but], |row| row.get::<_, String>(0));
    match other.optional()? {
        Some(other) => Err(error::already_exists(&other)),
        None => Ok(()),
    }
}

/// Makes only the file with the name. The game makes the others itself, also those with login keys.
fn make_profile(
    files: &FilesLock,
    profiles: &Path,
    name: &str,
    initials: Option<&str>,
) -> std::io::Result<OnDisk> {
    let ini = profile::new_ini(name, initials);
    let guid = profile::player(&ini).and_then(|player| player.path);
    let guid = guid.unwrap_or_default().replace("players/", "");
    let existing = small_files::list(profiles)?.unwrap_or_default();
    let existing = existing.iter().filter_map(|folder| folder.file_name());
    let existing = existing.map(|name| name.to_string_lossy().into_owned());
    let folder = profile::folder_name(name, &guid, &existing.collect::<Vec<_>>());
    let folder = profiles.join(folder);
    files.create_dir(&folder)?;
    files.replace(&folder.join(profile::FILE), ini.as_bytes())?;
    read_profile(&folder)
}

/// Changes only the lines of the name and the initials, and gives the player before and after it.
fn change_profile(
    files: &FilesLock,
    folder: &Path,
    name: Option<&str>,
    initials: Option<&Option<String>>,
) -> std::io::Result<(Player, OnDisk)> {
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
fn read_profile(folder: &Path) -> std::io::Result<OnDisk> {
    let no_player = || std::io::Error::other("it has no player any more");
    let folder_name = folder.to_str().ok_or_else(no_player)?;
    Ok(OnDisk {
        player: profile::read(folder)?.ok_or_else(no_player)?,
        folder: folder_name.to_owned(),
        file_time: time::of_file(&fs::metadata(folder.join(profile::FILE))?),
    })
}

fn edits_between(old: &Player, new: &Player) -> Vec<Edit> {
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

fn save(conn: &Connection, found: &OnDisk) -> Result<(), Error> {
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
    Ok(())
}

/// A second edit before the game knew of the first one keeps the `old_value` of the first: the game still has that.
fn insert_edit(conn: &Connection, player: &str, edit: &Edit) -> Result<(), Error> {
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
    let write = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        for (path, is_name) in done {
            let sql = "DELETE FROM player_edit WHERE player = ? AND type = ?";
            tx.execute(sql, [path.as_str(), edit_type(is_name)])?;
        }
        let other_problems = small_files::set_problems(tx, PROBLEMS, &server_problems)?;
        let changed = players.map(|players| Ok(save_all(tx, &players)? || other_problems));
        changed.transpose()
    };
    let changed = app.db.write(&Caller::server(), write).await?;
    Ok(changed.map(|changed| Found {
        changed,
        player_problems,
    }))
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
    let folders = match small_files::list(profiles) {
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
                    None => players.push(found),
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
) -> std::io::Result<OnDisk> {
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
    Ok(change_profile(files, folder, name, initials.as_ref())?.1)
}

/// Says if something is different.
fn save_all(conn: &Connection, players: &[OnDisk]) -> Result<bool, Error> {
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
    let some = !changed.is_empty() || !old.is_empty();
    for path in old.keys() {
        conn.execute("DELETE FROM player WHERE path = ?", [path])?;
        created::remove(conn, path)?;
    }
    for player in changed {
        save(conn, player)?;
    }
    Ok(some)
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
