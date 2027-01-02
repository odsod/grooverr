//! `PlayerService`: the people who dance. Each is made from their profiles in the games (ADR-0056), and the truth is in the
//! `profile.ini` of each (ADR-0005).

mod files;
mod links;
mod profiles;
mod stats;

use std::collections::BTreeSet;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreatePlayerRequest, GetPlayerRequest, GetPlayerStatsRequest, ListPlayersRequest,
    ListPlayersResponse, Player, PlayerService, PlayerStats, UpdatePlayerRequest,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

pub use self::{
    files::{read_files, save_problems},
    profiles::{Profile, give, own_player, profiles, profiles_in, profiles_of, settle, writable},
};
use crate::{
    app::App,
    game,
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
    (SELECT json_group_array(site_profile ORDER BY site) FROM player_link WHERE player_link.player = player.path)
        AS site_profiles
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
        let links = links::fetch(self, &player.site_profiles).await?;
        let lock = self.files.lock().await;
        let wanted = name.clone();
        let game = self.db.read(move |conn| {
            check_name(conn, &wanted, None)?;
            game::default_of(conn, |folders| &folders.profiles, "player")
        });
        let (game, folders) = game.await?;
        let made = blocking(move || {
            files::create(&lock, &game, &folders, &name, player.initials.as_deref())
                .map_err(|error| error::storage_failed(&folders.profiles, &error))
        });
        let made = made.await?;
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let path = files::save(tx, &made)?;
            settle(tx)?;
            created::set(tx, &path)?;
            links::save(tx, &path, &links)?;
            let player = get(tx, &path)?;
            changes.create(&path, player.display_name.as_deref().unwrap_or_default());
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
        let links = if has("site_profiles") {
            Some(links::fetch(self, &new.site_profiles).await?)
        } else {
            None
        };

        let lock = self.files.lock().await;
        let (wanted, player) = (name.clone(), path.clone());
        let profiles = self.db.read(move |conn| {
            if let Some(name) = &wanted {
                check_name(conn, name, Some(&player))?;
            }
            profiles_of(conn, &player)
        });
        let profiles = profiles.await?;
        let changed = blocking(move || {
            if name.is_none() && initials.is_none() {
                return Ok(Vec::new());
            }
            let change = |profile: &Profile| {
                files::change(&lock, profile, name.as_deref(), initials.as_ref())
                    .map_err(|error| error::storage_failed(&profile.folder, &error))
            };
            writable(profiles)?.iter().map(change).collect()
        });
        let changed = changed.await?;
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let mut fields = BTreeSet::new();
            for (old, new) in &changed {
                files::save(tx, new)?;
                for edit in files::edits_between(old, new) {
                    files::insert_edit(tx, &new.path, &edit)?;
                    fields.insert(if edit.is_name {
                        "display_name"
                    } else {
                        "initials"
                    });
                }
            }
            settle(tx)?;
            if let Some(links) = &links
                && links::save(tx, &path, links)?
            {
                fields.insert("site_profiles");
            }
            let player = get(tx, &path)?;
            let name = player.display_name.as_deref().unwrap_or_default();
            let fields = fields.into_iter().map(str::to_owned);
            changes.update(&path, name, fields.collect());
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
        initials: row.get("initials")?,
        site_profiles: row::json(row, "site_profiles")?.unwrap_or_default(),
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
