//! `PlayerService`: the profiles of the game. The truth is in `profile.ini` (ADR-0005).

mod files;
mod links;
mod stats;

use std::path::PathBuf;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreatePlayerRequest, GetPlayerRequest, GetPlayerStatsRequest, ListPlayersRequest,
    ListPlayersResponse, Player, PlayerService, PlayerStats, UpdatePlayerRequest,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

pub use self::files::{read_files, save_problems};
use crate::{
    app::App,
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        mask,
        page::Page,
        row,
        work::blocking,
    },
};

const SELECT: &str = "SELECT player.*, created.create_time,
    (SELECT json_group_array(indexer_player ORDER BY indexer) FROM player_link WHERE player_link.player = player.path)
        AS indexer_players
    FROM player LEFT JOIN created ON created.path = player.path";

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
        let links = links::fetch(self, &player.indexer_players).await?;
        let lock = self.files.lock().await;
        let wanted = name.clone();
        self.db
            .read(move |conn| check_name(conn, &wanted, None))
            .await?;
        let profiles = self.config.profiles_dir.clone();
        let made = blocking(move || {
            files::create(&lock, &profiles, &name, player.initials.as_deref())
                .map_err(|error| error::storage_failed(&profiles, &error))
        });
        let made = made.await?;
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            files::save(tx, &made)?;
            let path = made.player.path.as_deref().expect("a profile has a `Guid`");
            created::set(tx, path)?;
            links::save(tx, path, &links)?;
            let player = get(tx, path)?;
            changes.create(path, player.display_name.as_deref().unwrap_or_default());
            Ok(player)
        });
        let created = created.await?;
        links::wake(self, &created);
        Response::ok(created)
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
        let links = if has("indexer_players") {
            Some(links::fetch(self, &new.indexer_players).await?)
        } else {
            None
        };

        let lock = self.files.lock().await;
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
            files::change(&lock, &folder, name.as_deref(), initials.as_ref())
                .map_err(|error| error::storage_failed(&folder, &error))
        });
        let (old, new) = changed.await?;
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let edits = files::edits_between(&old, &new.player);
            files::save(tx, &new)?;
            let path = new.player.path.as_deref().expect("a profile has a `Guid`");
            for edit in &edits {
                files::insert_edit(tx, path, edit)?;
            }
            let linked = match &links {
                Some(links) => links::save(tx, path, links)?,
                None => false,
            };
            let fields = edits.iter().map(|edit| {
                let field = if edit.is_name {
                    "display_name"
                } else {
                    "initials"
                };
                field.to_owned()
            });
            let fields = fields.chain(linked.then(|| "indexer_players".to_owned()));
            let player = get(tx, path)?;
            let name = player.display_name.as_deref().unwrap_or_default();
            changes.update(path, name, fields.collect());
            Ok(player)
        });
        let updated = updated.await?;
        links::wake(self, &updated);
        Response::ok(updated)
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
        indexer_players: row::json(row, "indexer_players")?.unwrap_or_default(),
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
    let count = "SELECT count(*) FROM player";
    let limit = page.limit();
    let sql = format!("{SELECT} ORDER BY player.display_name COLLATE NOCASE, player.path {limit}");
    let found = page.read(conn, count, &sql, &[], from_row)?;
    Ok(ListPlayersResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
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
