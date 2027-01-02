//! `GameProfileService`: what each game knows about a person, and who that is (ADR-0055). `player` reads the files.

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GameProfile, GameProfileService, GetGameProfileRequest, ListGameProfilesRequest,
    ListGameProfilesResponse, UpdateGameProfileRequest,
};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    app::App,
    game, player,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Table},
        mask,
        page::Page,
        row,
    },
};

const FROM: &str = "FROM game_profile profile
    JOIN game ON game.path = profile.game
    JOIN player ON player.id = profile.player";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "profile.display_name",
            kind: Kind::Text,
        },
        Field {
            name: "player",
            sql: "player.path",
            kind: Kind::Path(Some(("player", "path"))),
        },
        Field {
            name: "game",
            sql: "profile.game",
            kind: Kind::Path(Some(("game", "path"))),
        },
    ],
    functions: &[],
    lists: &[],
};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl GameProfileService for App {
    async fn get_game_profile(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetGameProfileRequest>,
    ) -> ServiceResult<GameProfile> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_game_profiles(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListGameProfilesRequest>,
    ) -> ServiceResult<ListGameProfilesResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let parent = request.parent.expect("required");
        let filter = request.filter.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&parent, &filter],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &parent, &filter, &page);
        Response::ok(self.db.read(read).await?)
    }

    async fn update_game_profile(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateGameProfileRequest>,
    ) -> ServiceResult<GameProfile> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let new = request.game_profile.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &new);
        if !fields.iter().any(|field| field == "player") {
            return Response::ok(self.db.read(move |conn| get(conn, &path)).await?);
        }
        // Nobody writes hearts or a name for the player now.
        let _files = self.files.lock().await;
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let old = get(tx, &path)?;
            let Some(player) = other_player(tx, &old, new.player.as_deref())? else {
                return Ok(old);
            };
            player::give(tx, &path, &player)?;
            let name = old.display_name.as_deref().unwrap_or_default();
            changes.update(&path, name, vec!["player".to_owned()]);
            get(tx, &path)
        });
        let updated = updated.await?;
        self.signals.plays.wake();
        Response::ok(updated)
    }
}

/// The player that the profile must go to, unless it has them already.
///
/// # Errors
///
/// `NOT_FOUND`, or `PLAYER_IN_USE` if nobody would be left for a user or a link to a site.
fn other_player(
    conn: &Connection,
    old: &GameProfile,
    wanted: Option<&str>,
) -> Result<Option<String>, Error> {
    let path = old.path.as_deref().unwrap_or_default();
    let now = old.player.as_deref().unwrap_or_default();
    let is_last = player::profiles_of(conn, now)?.len() == 1;
    let Some(wanted) = wanted else {
        return Ok(if is_last {
            None
        } else {
            Some(player::own_player(conn, path)?)
        });
    };
    if wanted == now {
        return Ok(None);
    }
    player::get(conn, wanted)?;
    let sql = "SELECT EXISTS (SELECT 1 FROM user WHERE player = ?1)
        OR EXISTS (SELECT 1 FROM player_link WHERE player = ?1)";
    if is_last && conn.query_row(sql, [now], |row| row.get(0))? {
        return Err(error::player_in_use(now));
    }
    Ok(Some(wanted.to_owned()))
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<GameProfile> {
    Ok(GameProfile {
        path: row.get("path")?,
        update_time: row::time(row, "file_time")?.into(),
        display_name: row.get("display_name")?,
        problems: row::problems(row)?,
        game: row.get("game")?,
        player: row.get("player_path")?,
        initials: row.get("initials")?,
        play_count: row.get("play_count")?,
        writable: row.get("writable")?,
        ..GameProfile::default()
    })
}

fn select() -> String {
    format!(
        "SELECT profile.*, player.path AS player_path,
            (SELECT count(*) FROM score_file WHERE score_file.profile = profile.id) AS play_count {FROM}"
    )
}

/// Reads one profile.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<GameProfile, Error> {
    let sql = format!("{} WHERE profile.path = ?", select());
    let profile = conn.query_row(&sql, [path], from_row).optional()?;
    profile.ok_or_else(|| error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    parent: &str,
    filter: &str,
    page: &Page,
) -> Result<ListGameProfilesResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let mut values = Vec::new();
    let mut where_sql = String::new();
    if parent != "games/-" {
        game::get(conn, parent)?;
        where_sql.push_str("profile.game = ? AND ");
        values.push(parent.to_owned().into());
    }
    where_sql.push_str(&condition.sql);
    values.extend(condition.values);
    let count = format!("SELECT count(*) {FROM} WHERE {where_sql}");
    let sql = format!(
        "{} WHERE {where_sql}
            ORDER BY game.position, profile.display_name COLLATE NOCASE, profile.path {}",
        select(),
        page.limit()
    );
    let found = page.read(conn, &count, &sql, &values, from_row)?;
    Ok(ListGameProfilesResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListGameProfilesResponse::default()
    })
}
