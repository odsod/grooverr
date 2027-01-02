//! `GameService`: the games that people play here (ADR-0055). What they have is read in `app::games`.

mod detect;
mod folders;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreateGameRequest, DeleteGameRequest, DetectGamesRequest, DetectGamesResponse, Game,
    GameService, GetGameRequest, ListGamesRequest, ListGamesResponse, Problem, UpdateGameRequest,
    game::Type,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

pub use self::folders::{Folders, check_writable};
use crate::{
    app::{self, App},
    server::{
        caller::Caller,
        directory,
        error::{self, Children, Error},
        files::NotWritable,
        mask, name,
        page::Page,
        position, problems, row, time,
        work::blocking,
    },
};

/// The field of a request with the directory.
const DIRECTORY: &str = "game.directory";

const TABLE: &str = "game";

/// Those that Grooverr can read.
const TYPES: &[Type] = &[Type::DEADSYNC];

const SELECT: &str = "SELECT game.*, ifnull(state.problems, '[]') AS problems, state.writable,
        (SELECT count(*) FROM game_profile WHERE game_profile.game = game.path) AS profile_count
    FROM game LEFT JOIN game_state state ON state.game = game.path";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl GameService for App {
    async fn get_game(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetGameRequest>,
    ) -> ServiceResult<Game> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_games(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListGamesRequest>,
    ) -> ServiceResult<ListGamesResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        Response::ok(self.db.read(move |conn| list(conn, &page)).await?)
    }

    async fn detect_games(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DetectGamesRequest>,
    ) -> ServiceResult<DetectGamesResponse> {
        let added = self.db.read(all).await?;
        let config = Arc::clone(&self.config);
        Response::ok(blocking(move || Ok(detect::detect(&config, &added))).await?)
    }

    async fn create_game(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateGameRequest>,
    ) -> ServiceResult<Game> {
        let new = request.to_owned_message().game;
        let new = new.into_option().expect("required");
        check_time_zone(new.time_zone.as_deref())?;
        let kind = type_of(&new);
        let files = self.files.lock().await;
        let directory = PathBuf::from(new.directory.as_deref().expect("required"));
        let directory = self.check_game(kind, directory, None).await?;
        let data_dirs = self.config.data_dirs.clone();
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let name = match new.display_name {
                Some(name) => {
                    name::check(tx, TABLE, &name, None)?;
                    name
                }
                None => name::free(tx, TABLE, &name_of(kind, &data_dirs, &directory))?,
            };
            let path = name::free_path(tx, TABLE, "games", &name, &directory)?;
            let sql = "INSERT INTO game (path, display_name, type, directory, position, game_courses_directories,
                    plays_enabled, time_zone, create_time, update_time)
                SELECT ?1, ?2, ?3, ?4, count(*) + 1, ?5, ?6, ?7, ?8, ?8 FROM game";
            tx.execute(
                sql,
                params![
                    path,
                    name,
                    row::name(kind),
                    text(&directory),
                    json(&new.game_courses_directories)?,
                    new.plays_enabled.unwrap_or(true),
                    new.time_zone,
                    time::now(),
                ],
            )?;
            if let Some(position) = new.position {
                position::move_to(tx, TABLE, &path, position)?;
                app::plays_changed(tx)?;
            }
            changes.create(&path, &name);
            Ok(path)
        });
        let path = created.await?;
        self.read_game(&files, &path).await?;
        self.signals.plays.wake();
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn update_game(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateGameRequest>,
    ) -> ServiceResult<Game> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let new = request.game.into_option().expect("required");
        let named = mask::fields(request.update_mask.as_option(), &new);
        let is_named = |field: &str| named.iter().any(|name| name == field);
        for (field, is_empty) in [
            ("directory", new.directory.is_none()),
            ("display_name", new.display_name.is_none()),
            ("plays_enabled", new.plays_enabled.is_none()),
            ("position", new.position.is_none()),
        ] {
            if is_empty && is_named(field) {
                let field = format!("game.{field}");
                return Err(error::invalid_field(&field, "It cannot be empty.").into());
            }
        }
        check_time_zone(new.time_zone.as_deref())?;
        let files = self.files.lock().await;
        let wanted = path.clone();
        let old = self.db.read(move |conn| get(conn, &wanted)).await?;
        let mut changed = old.clone();
        if is_named("display_name") {
            changed.display_name = new.display_name;
        }
        if is_named("directory") && new.directory != old.directory {
            let directory = PathBuf::from(new.directory.unwrap_or_default());
            let directory = self.check_game(type_of(&old), directory, Some(&path));
            changed.directory = Some(text(&directory.await?));
        }
        if is_named("game_courses_directories") {
            changed.game_courses_directories = new.game_courses_directories;
        }
        if is_named("plays_enabled") {
            changed.plays_enabled = new.plays_enabled;
        }
        if is_named("time_zone") {
            changed.time_zone = new.time_zone;
        }
        check_type(&changed)?;
        let position = new.position.filter(|_| is_named("position"));
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            update(tx, &changed)?;
            if let Some(position) = position {
                position::move_to(tx, TABLE, &path, position)?;
            }
            let new = get(tx, &path)?;
            let fields = differences(&old, &new);
            if !fields.is_empty() {
                let sql = "UPDATE game SET update_time = ? WHERE path = ?";
                tx.execute(sql, [&time::now(), &path])?;
                // Which plays count, and whose values they have.
                app::plays_changed(tx)?;
                changes.update(
                    &path,
                    new.display_name.as_deref().unwrap_or_default(),
                    fields,
                );
            }
            Ok(path)
        });
        let path = updated.await?;
        self.read_game(&files, &path).await?;
        self.signals.plays.wake();
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn delete_game(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteGameRequest>,
    ) -> ServiceResult<Empty> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let force = request.force.unwrap_or_default();
        // Nobody changes its files now.
        let _files = self.files.lock().await;
        let deleted = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let old = get(tx, &path)?;
            let profiles = usize::try_from(old.profile_count.unwrap_or_default());
            let profiles = profiles.unwrap_or_default();
            if profiles > 0 && !force {
                let children = [Children {
                    name: "profiles",
                    count: profiles,
                }];
                return Err(error::has_children(&path, &children));
            }
            app::forget_game(tx, &path)?;
            tx.execute("DELETE FROM game_state WHERE game = ?", [&path])?;
            tx.execute("DELETE FROM game WHERE path = ?", [&path])?;
            position::close_gap(tx, TABLE)?;
            changes.delete(&path, old.display_name.as_deref().unwrap_or_default());
            Ok(())
        });
        deleted.await?;
        self.signals.plays.wake();
        Response::ok(Empty::default())
    }
}

impl App {
    /// Looks if the game is in the directory. If there is nothing, and the game is a new one, it makes its folders.
    async fn check_game(
        &self,
        kind: Type,
        directory: PathBuf,
        own_path: Option<&str>,
    ) -> Result<PathBuf, Error> {
        let is_new = own_path.is_none();
        let others = self.db.read(all).await?.into_iter();
        let others = others.filter(|other| other.path.as_deref() != own_path);
        let others = others.collect::<Vec<_>>();
        let data_dirs = self.config.data_dirs.clone();
        blocking(move || {
            let found = directory::check(&data_dirs, DIRECTORY, &directory)?;
            for other in others {
                let there = Path::new(other.directory.as_deref().unwrap_or_default());
                if directory::real(there) == found {
                    let path = other.path.unwrap_or_default();
                    return Err(error::already_exists(&path));
                }
            }
            let folders = Folders::find(kind, &found);
            let folders = folders.map_err(|error| error::storage_failed(&found, &error))?;
            let is_empty = fs::read_dir(&found).is_ok_and(|mut all| all.next().is_none());
            if !folders.are_there() {
                let can_make = is_new && kind == Type::DEADSYNC && (is_empty || !found.exists());
                if !can_make {
                    return Err(error::invalid_field(
                        DIRECTORY,
                        &not_there(kind, &directory),
                    ));
                }
                for folder in [&folders.profiles, &folders.courses, &folders.playlists] {
                    directory::make(folder)?;
                }
            }
            // As the person wrote it, because that is the path that they know.
            Ok(directory.components().collect())
        })
        .await
    }
}

fn not_there(kind: Type, directory: &Path) -> String {
    let name = directory.display();
    let other = detect::game_in(directory).map(|other| label(other.kind));
    let other = other.map_or_else(String::new, |other| format!(" It has {other}."));
    format!(
        "`{name}` is not the data folder of {}.{other} Call DetectGames to find the right one.",
        label(kind)
    )
}

/// The name of the game for people.
fn label(kind: Type) -> &'static str {
    match kind {
        Type::DEADSYNC => "DeadSync",
        Type::ITGMANIA => "ITGmania",
        Type::STEPMANIA => "StepMania",
        Type::PROJECT_OUTFOX => "Project OutFox",
        Type::TYPE_UNSPECIFIED => "a game",
    }
}

/// A name for people, from the type and the folder below the data: `DeadSync dev` for `/data/deadsync-dev`.
fn name_of(kind: Type, data_dirs: &[PathBuf], directory: &Path) -> String {
    let label = label(kind);
    let is_data = data_dirs.iter().any(|data| data == directory);
    let folder = directory.file_name().filter(|_| !is_data);
    let folder = folder.unwrap_or_default().to_string_lossy();
    let folder = folder.trim_start_matches('.');
    let own = label.replace(' ', "-");
    let rest = match folder.get(..own.len()) {
        Some(start) if start.eq_ignore_ascii_case(&own) => &folder[own.len()..],
        _ => folder,
    };
    format!("{label} {}", rest.trim_matches(['-', '_', ' ']))
        .trim_end()
        .to_owned()
}

fn type_of(game: &Game) -> Type {
    game.r#type
        .and_then(|kind| kind.as_known())
        .unwrap_or_default()
}

/// The rules of the schema on fields of one type know it only in `CreateGame`.
fn check_type(game: &Game) -> Result<(), Error> {
    let is_deadsync = type_of(game) == Type::DEADSYNC;
    if !is_deadsync && !game.game_courses_directories.is_empty() {
        let why = "Only a game of the type `DEADSYNC` has it.";
        return Err(error::invalid_field("game.game_courses_directories", why));
    }
    if is_deadsync && game.time_zone.is_some() {
        let why = "A game of the type `DEADSYNC` has none, because its times have one.";
        return Err(error::invalid_field("game.time_zone", why));
    }
    Ok(())
}

fn check_time_zone(name: Option<&str>) -> Result<(), Error> {
    let Some(name) = name else {
        return Ok(());
    };
    jiff::tz::TimeZone::get(name).map(|_| ()).map_err(|_error| {
        let why = format!("There is no time zone `{name}`. Use a name such as `Europe/Stockholm`.");
        error::invalid_field("game.time_zone", &why)
    })
}

fn update(conn: &Connection, game: &Game) -> Result<(), Error> {
    let path = game.path.as_deref();
    let name = game.display_name.as_deref().unwrap_or_default();
    name::check(conn, TABLE, name, path)?;
    let sql = "UPDATE game SET display_name = ?, directory = ?, game_courses_directories = ?, plays_enabled = ?, time_zone = ?
        WHERE path = ?";
    conn.execute(
        sql,
        params![
            name,
            game.directory,
            json(&game.game_courses_directories)?,
            game.plays_enabled,
            game.time_zone,
            path,
        ],
    )?;
    Ok(())
}

/// The fields that somebody changed.
fn differences(old: &Game, new: &Game) -> Vec<String> {
    let fields = [
        ("display_name", old.display_name == new.display_name),
        ("directory", old.directory == new.directory),
        ("position", old.position == new.position),
        (
            "game_courses_directories",
            old.game_courses_directories == new.game_courses_directories,
        ),
        ("plays_enabled", old.plays_enabled == new.plays_enabled),
        ("time_zone", old.time_zone == new.time_zone),
    ];
    let changed = fields.into_iter().filter(|(_, is_same)| !is_same);
    changed.map(|(field, _)| field.to_owned()).collect()
}

fn json(directories: &[String]) -> Result<String, Error> {
    serde_json::to_string(directories).map_err(|error| error::internal(&error))
}

fn text(directory: &Path) -> String {
    directory.display().to_string()
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Game> {
    Ok(Game {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        r#type: row::value(row, "type")?,
        problems: row::problems(row)?,
        directory: row.get("directory")?,
        position: row.get("position")?,
        game_courses_directories: row::json(row, "game_courses_directories")?.unwrap_or_default(),
        writable: row.get("writable")?,
        profile_count: row.get("profile_count")?,
        plays_enabled: row.get("plays_enabled")?,
        time_zone: row.get("time_zone")?,
        ..Game::default()
    })
}

/// Reads one game.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Game, Error> {
    let sql = format!("{SELECT} WHERE game.path = ?");
    let game = conn.query_row(&sql, [path], from_row).optional()?;
    game.ok_or_else(|| error::not_found(path))
}

/// Reads all of them, by `position`.
///
/// # Errors
///
/// If the database cannot be read.
pub fn all(conn: &Connection) -> Result<Vec<Game>, Error> {
    let mut statement = conn.prepare(&format!("{SELECT} ORDER BY game.position"))?;
    let found = statement.query_map([], from_row)?;
    Ok(found.collect::<Result<_, _>>()?)
}

fn list(conn: &Connection, page: &Page) -> Result<ListGamesResponse, Error> {
    let count = "SELECT count(*) FROM game";
    let sql = format!("{SELECT} ORDER BY game.position {}", page.limit());
    let found = page.read(conn, count, &sql, &[], from_row)?;
    Ok(ListGamesResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListGamesResponse::default()
    })
}

/// The folders of a game.
///
/// # Errors
///
/// `BLOCKED_BY_PROBLEM` if its data folder cannot be read.
pub fn folders_of(game: &Game) -> Result<Folders, Error> {
    let directory = Path::new(game.directory.as_deref().unwrap_or_default());
    Folders::find(type_of(game), directory)
        .map_err(|error| error::storage_failed(directory, &error))
}

/// Where a new file goes if nobody says in which game: the first one where `folder` is not read-only. Gives its path, and its folders.
///
/// # Errors
///
/// `READ_ONLY` if all are, `BLOCKED_BY_PROBLEM` if it has a fault, or `INVALID_FIELD` for `field` if there is no game.
pub(crate) fn default_of(
    conn: &Connection,
    folder: impl Fn(&Folders) -> &PathBuf,
    field: &str,
) -> Result<(String, Folders), Error> {
    let mut read_only = None;
    for game in all(conn)? {
        let folders = folders_of(&game)?;
        match folders.check_writable(folder(&folders)) {
            Err(why @ NotWritable::ReadOnly(_)) => read_only = read_only.or(Some(why)),
            // The file does not go somewhere else without a word.
            Err(why) => return Err(why.into()),
            Ok(()) => return Ok((game.path.unwrap_or_default(), folders)),
        }
    }
    let none = "There is no game yet. Add one with CreateGame.";
    Err(read_only.map_or_else(|| error::invalid_field(field, none), Error::from))
}

/// Saves how a game is, after it was read.
///
/// # Errors
///
/// If the database cannot be written.
pub(crate) fn save_state(
    conn: &Connection,
    path: &str,
    problems: &[Problem],
    writable: bool,
) -> Result<(), Error> {
    let sql = "INSERT INTO game_state (game, problems, writable) VALUES (?1, ?2, ?3)
        ON CONFLICT (game) DO UPDATE SET problems = ?2, writable = ?3
            WHERE problems <> ?2 OR writable <> ?3";
    conn.execute(sql, params![path, problems::to_json(problems)?, writable])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_comes_from_the_type_and_the_folder() {
        let data = [
            "/data",
            "/home/ann/.local/share",
            "/home/ann/.stepmania-5.1",
        ];
        let data = data.map(PathBuf::from);
        for (kind, directory, name) in [
            (Type::DEADSYNC, "/data", "DeadSync"),
            (Type::DEADSYNC, "/data/deadsync", "DeadSync"),
            (Type::DEADSYNC, "/data/deadsync-dev", "DeadSync dev"),
            (Type::DEADSYNC, "/data/cab/mini", "DeadSync mini"),
            (Type::DEADSYNC, "/data/é", "DeadSync é"),
            (Type::ITGMANIA, "/data/.itgmania", "ITGmania"),
            (
                Type::PROJECT_OUTFOX,
                "/data/.project-outfox",
                "Project OutFox",
            ),
            (Type::STEPMANIA, "/data/.stepmania-5.1", "StepMania 5.1"),
        ] {
            assert_eq!(name_of(kind, &data, Path::new(directory)), name);
        }
    }
}
