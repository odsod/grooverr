//! `FavoriteService`: hearts on charts, packs and series. The truth is in the three favorite files of each profile, which
//! DeadSync reads and the game also writes (ADR-0005).

mod files;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_proto::v1::{
    BatchCreateFavoritesRequest, BatchCreateFavoritesResponse, BatchDeleteFavoritesRequest,
    CreateFavoriteRequest, DeleteFavoriteRequest, Favorite, FavoriteService, GetFavoriteRequest,
    ListFavoritesRequest, ListFavoritesResponse,
    favorite::{Target, Type},
};
use rusqlite::{Connection, OptionalExtension, Row, params};

pub(crate) use self::files::{charts_of, check_series, save_kind};
pub use self::files::{read_conflict_copies, read_files};
use crate::{
    app::App,
    player::{self, Profile},
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        filter::{self, Field, Kind, Table},
        page::Page,
        row,
        work::blocking,
    },
};

const SELECT: &str = "SELECT favorite.path, favorite.type, favorite.target, created.create_time,
    chart.path AS chart_path, pack.path AS pack_path, fav_series.series AS series_path,
    COALESCE(song.display_name, pack.display_name, fav_series.series_display_name) AS display_name,
    player.path AS player_path,
    (SELECT json_group_array(path) FROM (SELECT DISTINCT game.path, game.position
        FROM profile_favorite heart JOIN game_profile profile ON profile.id = heart.profile
            JOIN game ON game.path = profile.game
        WHERE profile.player = favorite.player AND heart.type = favorite.type AND heart.target = favorite.target
        ORDER BY game.position)) AS games";

const FROM: &str = "FROM favorite
    LEFT JOIN player ON player.id = favorite.player
    LEFT JOIN chart ON favorite.type = 'CHART' AND chart.path = 'charts/' || favorite.target
    LEFT JOIN song ON song.id = chart.song
    LEFT JOIN pack ON favorite.type = 'PACK' AND pack.folder_name = favorite.target AND pack.is_first
    LEFT JOIN (SELECT DISTINCT series, series_display_name FROM pack WHERE series IS NOT NULL) fav_series
        ON favorite.type = 'SERIES' AND fav_series.series_display_name = favorite.target
    LEFT JOIN created ON created.path = favorite.path";

const fn field(name: &'static str, sql: &'static str, kind: Kind) -> Field {
    Field { name, sql, kind }
}

const TABLE: Table = Table {
    fields: &[
        field(
            "player",
            "player.path",
            Kind::Path(Some(("player", "path"))),
        ),
        field("type", "favorite.type", Kind::Name(filter::names::<Type>)),
        field("chart", "chart.path", Kind::Path(Some(("chart", "path")))),
        field("pack", "pack.path", Kind::Path(Some(("pack", "path")))),
        field(
            "series",
            "fav_series.series",
            Kind::Path(Some(("pack", "series"))),
        ),
        field(
            "unresolved_chart",
            "CASE WHEN favorite.type = 'CHART' AND chart.path IS NULL THEN favorite.target END",
            Kind::Text,
        ),
        field(
            "unresolved_pack",
            "CASE WHEN favorite.type = 'PACK' AND pack.path IS NULL THEN favorite.target END",
            Kind::Text,
        ),
        field(
            "unresolved_series",
            "CASE WHEN favorite.type = 'SERIES' AND fav_series.series IS NULL THEN favorite.target END",
            Kind::Text,
        ),
    ],
    functions: &[],
    lists: &[],
};

/// A change to one heart: add it or remove it.
#[derive(Clone)]
pub(super) struct Change {
    /// The kind of heart.
    pub(super) kind: Type,
    /// The chart hash, pack name or series name without its number.
    pub(super) target: String,
    /// True to add the heart, false to remove it.
    pub(super) set: bool,
}

/// The changes to the hearts of a player.
struct Edit {
    /// The path of the player.
    player: String,
    /// The profiles that get the changes.
    profiles: Vec<Profile>,
    /// The hearts to change.
    changes: Vec<Change>,
    /// The series of the library.
    series: files::SeriesTexts,
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl FavoriteService for App {
    async fn get_favorite(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetFavoriteRequest>,
    ) -> ServiceResult<Favorite> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_favorites(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListFavoritesRequest>,
    ) -> ServiceResult<ListFavoritesResponse> {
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

    async fn create_favorite(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateFavoriteRequest>,
    ) -> ServiceResult<Favorite> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let favorite = request.favorite.into_option().expect("required");
        Response::ok(
            self.create_favorites(&ctx, parent, vec![favorite])
                .await?
                .remove(0),
        )
    }

    async fn batch_create_favorites(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchCreateFavoritesRequest>,
    ) -> ServiceResult<BatchCreateFavoritesResponse> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let favorites = request
            .requests
            .into_iter()
            .map(|request| request.favorite.into_option().expect("required"));
        let results = self
            .create_favorites(&ctx, parent, favorites.collect())
            .await?;
        Response::ok(BatchCreateFavoritesResponse {
            results,
            ..BatchCreateFavoritesResponse::default()
        })
    }

    async fn delete_favorite(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteFavoriteRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        self.delete_favorites(&ctx, vec![path]).await?;
        Response::ok(Empty::default())
    }

    async fn batch_delete_favorites(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchDeleteFavoritesRequest>,
    ) -> ServiceResult<Empty> {
        let request = request.to_owned_message();
        self.delete_favorites(&ctx, request.paths).await?;
        Response::ok(Empty::default())
    }
}

impl App {
    async fn create_favorites(
        &self,
        ctx: &RequestContext,
        parent: String,
        favorites: Vec<Favorite>,
    ) -> Result<Vec<Favorite>, Error> {
        let edit = self
            .db
            .read(move |conn| {
                let profiles = player::writable(player::profiles_of(conn, &parent)?)?;
                let changes = favorites
                    .iter()
                    .map(|favorite| change_for(conn, favorite))
                    .collect::<Result<Vec<_>, _>>()?;
                let series = files::SeriesTexts::read(conn)?;
                Ok(Edit {
                    player: parent,
                    profiles,
                    changes,
                    series,
                })
            })
            .await?;
        let paths = edit
            .changes
            .iter()
            .map(|change| path_of(&edit.player, change.kind, &change.target))
            .collect::<Vec<_>>();
        self.edit_hearts(ctx, edit).await?;
        let paths = move |conn: &Connection| {
            paths
                .iter()
                .map(|path| get(conn, path))
                .collect::<Result<Vec<_>, Error>>()
        };
        self.db.read(paths).await
    }

    async fn delete_favorites(
        &self,
        ctx: &RequestContext,
        paths: Vec<String>,
    ) -> Result<(), Error> {
        let edit = self
            .db
            .read(move |conn| {
                let owner = paths[0].rsplit_once("/favorites/").expect("a player").0;
                let profiles = player::profiles_of(conn, owner)?;
                let changes = paths
                    .iter()
                    .map(|path| {
                        let (kind, target) = conn
                            .query_row(
                                "SELECT type, target FROM favorite WHERE path = ?",
                                [path],
                                |row| {
                                    Ok((row::known::<Type>(row, "type")?, row.get::<_, String>(1)?))
                                },
                            )
                            .optional()?
                            .ok_or_else(|| error::not_found(path))?;
                        Ok(Change {
                            kind,
                            target,
                            set: false,
                        })
                    })
                    .collect::<Result<Vec<_>, Error>>()?;
                for change in &changes {
                    // Else it would be gone in one game and stay in another.
                    for profile in files::with_heart(conn, &profiles, change)? {
                        profile.check_writable()?;
                    }
                }
                let series = files::SeriesTexts::read(conn)?;
                Ok(Edit {
                    player: owner.to_owned(),
                    profiles: player::writable(profiles)?,
                    changes,
                    series,
                })
            })
            .await?;
        self.edit_hearts(ctx, edit).await
    }

    /// Changes the favorite files in the profiles of a player, and the index with them.
    async fn edit_hearts(&self, ctx: &RequestContext, edit: Edit) -> Result<(), Error> {
        let Edit {
            player,
            profiles,
            changes,
            series,
        } = edit;
        let files = self.files.lock().await;
        let wanted = changes.clone();
        let written = blocking(move || {
            let write = |profile: Profile| {
                let written = files::write_changes(&files, &profile.folder, &wanted, &series)?;
                Ok((profile, written))
            };
            profiles
                .into_iter()
                .map(write)
                .collect::<Result<Vec<_>, Error>>()
        });
        let written = written.await?;
        self.db
            .write(Caller::of(ctx), move |tx, changes_log| {
                let mut before = Vec::new();
                for change in &changes {
                    let path = path_of(&player, change.kind, &change.target);
                    before.push((games_with(tx, &path)?, path));
                }
                for (profile, written) in &written {
                    for hearts in &written.after {
                        files::save_kind(tx, profile, hearts.kind, &hearts.targets)?;
                    }
                    for change in &written.moved {
                        files::insert_edit(tx, profile, change)?;
                    }
                }
                before.sort_by(|(_, one), (_, other)| one.cmp(other));
                before.dedup();
                for (before, path) in before {
                    let after = games_with(tx, &path)?;
                    if before == after {
                        continue;
                    }
                    if after == 0 {
                        changes_log.delete(&path, &path);
                        continue;
                    }
                    if before == 0 {
                        created::set(tx, &path)?;
                    }
                    let favorite = get(tx, &path)?;
                    let name = favorite.display_name.as_deref().unwrap_or(&path);
                    if before == 0 {
                        changes_log.create(&path, name);
                    } else {
                        changes_log.update(&path, name, vec!["games".to_owned()]);
                    }
                }
                Ok(())
            })
            .await?;
        Ok(())
    }
}

/// How many games have a heart.
fn games_with(conn: &Connection, path: &str) -> Result<usize, Error> {
    match get(conn, path) {
        Ok(favorite) => Ok(favorite.games.len()),
        Err(error) if error.missing_path().is_some() => Ok(0),
        Err(error) => Err(error),
    }
}

/// Finds the target that a favorite request names in the library.
fn change_for(conn: &Connection, favorite: &Favorite) -> Result<Change, Error> {
    let (kind, path) = match favorite.target.as_ref().expect("required") {
        Target::Chart(path) => (Type::CHART, path),
        Target::Pack(path) => (Type::PACK, path),
        Target::Series(path) => (Type::SERIES, path),
        _ => unreachable!("output-only fields are removed"),
    };
    let sql = "SELECT CASE ?1
            WHEN 'CHART' THEN (SELECT substr(path, 8) FROM chart WHERE path = ?2)
            WHEN 'PACK' THEN (SELECT folder_name FROM pack WHERE path = ?2)
            ELSE (SELECT series_display_name FROM pack WHERE series = ?2 LIMIT 1)
        END";
    let target = conn
        .query_row(sql, params![row::name(kind), path], |row| {
            row.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten()
        .ok_or_else(|| error::not_found(path))?;
    Ok(Change {
        kind,
        target,
        set: true,
    })
}

/// The path of one heart in the API.
fn path_of(player: &str, kind: Type, target: &str) -> String {
    format!("{player}/favorites/{}", name_of(kind, target))
}

/// The last part of that path.
fn name_of(kind: Type, target: &str) -> String {
    match kind {
        // Another game has a heart on a song, by its folder.
        Type::CHART if target.contains('/') => format!("chart-{}", id::from_name(target)),
        Type::CHART => format!("chart-{target}"),
        Type::PACK => format!("pack-{}", id::from_name(target)),
        Type::SERIES => format!("series-{}", id::from_name(target)),
        Type::TYPE_UNSPECIFIED => format!("unknown-{}", id::from_name(target)),
    }
}

/// One favorite as the API sends it.
fn from_row(row: &Row<'_>) -> rusqlite::Result<Favorite> {
    let kind = row::known::<Type>(row, "type")?;
    let raw = row.get::<_, String>("target")?;
    let target = match kind {
        Type::CHART | Type::TYPE_UNSPECIFIED => row
            .get::<_, Option<String>>("chart_path")?
            .map_or(Target::UnresolvedChart(raw), Target::Chart),
        Type::PACK => row
            .get::<_, Option<String>>("pack_path")?
            .map_or(Target::UnresolvedPack(raw), Target::Pack),
        Type::SERIES => row
            .get::<_, Option<String>>("series_path")?
            .map_or(Target::UnresolvedSeries(raw), Target::Series),
    };
    Ok(Favorite {
        path: row.get("path")?,
        player: row.get("player_path")?,
        games: row::json(row, "games")?.unwrap_or_default(),
        create_time: row::time(row, "create_time")?.into(),
        display_name: row.get("display_name")?,
        r#type: Some(kind.into()),
        target: Some(target),
        ..Favorite::default()
    })
}

/// Reads one heart.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Favorite, Error> {
    let sql = format!("{SELECT} {FROM} WHERE favorite.path = ?");
    let favorite = conn.query_row(&sql, [path], from_row).optional()?;
    favorite.ok_or_else(|| error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    parent: &str,
    filter: &str,
    page: &Page,
) -> Result<ListFavoritesResponse, Error> {
    if parent != "players/-" {
        player::get(conn, parent)?;
    }
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let mut values = Vec::new();
    let mut where_sql = String::new();
    if parent != "players/-" {
        where_sql.push_str("player.path = ? AND ");
        values.push(parent.to_owned().into());
    }
    where_sql.push_str(&condition.sql);
    values.extend(condition.values);
    let count = format!("SELECT count(*) {FROM} WHERE {where_sql}");
    let limit = page.limit();
    let sql = format!("{SELECT} {FROM} WHERE {where_sql} ORDER BY favorite.path {limit}");
    let found = page.read(conn, &count, &sql, &values, from_row)?;
    Ok(ListFavoritesResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListFavoritesResponse::default()
    })
}
