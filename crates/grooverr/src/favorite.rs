//! `FavoriteService`: hearts on charts, packs and series. The truth is in the three favorite files of each profile, which
//! DeadSync reads and the game also writes (ADR-0005).

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_deadsync::favorite::{file_name, parse_favorites, read_favorites, render_favorites};
use grooverr_proto::v1::{
    BatchCreateFavoritesRequest, BatchCreateFavoritesResponse, BatchDeleteFavoritesRequest,
    CreateFavoriteRequest, DeleteFavoriteRequest, Favorite, FavoriteService, GetFavoriteRequest,
    ListFavoritesRequest, ListFavoritesResponse, Problem,
    favorite::{Target, Type},
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params, params_from_iter};

use crate::{
    app::App,
    server::{
        caller::Caller,
        created,
        database::Changes,
        error::{self, Error},
        files::FilesLock,
        filter::{self, Field, Kind, Table},
        page::{self, Page},
        problems, row,
        small_files::Found,
        time,
        work::blocking,
    },
};

const SELECT: &str = "SELECT favorite.path, favorite.type, favorite.target, created.create_time,
    chart.path AS chart_path, song.display_name AS chart_display_name,
    pack.path AS pack_path, pack.display_name AS pack_display_name,
    fav_series.series AS series_path, fav_series.series_display_name AS series_display_name";

/// `fav_series` has one row for each series that a pack names, so a heart on a series finds it one time.
const FROM: &str = "FROM favorite
    LEFT JOIN player ON player.id = favorite.player
    LEFT JOIN chart ON favorite.type = 'CHART' AND chart.path = 'charts/' || favorite.target
    LEFT JOIN song ON song.id = chart.song
    LEFT JOIN pack ON favorite.type = 'PACK' AND pack.folder_name = favorite.target
    LEFT JOIN (SELECT DISTINCT series, series_display_name FROM pack WHERE series IS NOT NULL) fav_series
        ON favorite.type = 'SERIES' AND fav_series.series_display_name = favorite.target
    LEFT JOIN created ON created.path = favorite.path";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "type",
            sql: "favorite.type",
            kind: Kind::Name(filter::names::<Type>),
        },
        Field {
            name: "chart",
            sql: "chart.path",
            kind: Kind::Path(Some(("chart", "path"))),
        },
        Field {
            name: "pack",
            sql: "pack.path",
            kind: Kind::Path(Some(("pack", "path"))),
        },
        Field {
            name: "series",
            sql: "fav_series.series",
            kind: Kind::Path(Some(("pack", "series"))),
        },
        Field {
            name: "unresolved_chart",
            sql: "CASE WHEN favorite.type = 'CHART' AND chart.path IS NULL THEN favorite.target END",
            kind: Kind::Text,
        },
        Field {
            name: "unresolved_pack",
            sql: "CASE WHEN favorite.type = 'PACK' AND pack.path IS NULL THEN favorite.target END",
            kind: Kind::Text,
        },
        Field {
            name: "unresolved_series",
            sql: "CASE WHEN favorite.type = 'SERIES' AND fav_series.series IS NULL THEN favorite.target END",
            kind: Kind::Text,
        },
    ],
    functions: &[],
    lists: &[],
};

/// The three files, as they are read together.
const KINDS: [Type; 3] = [Type::CHART, Type::PACK, Type::SERIES];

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
        let mut results = self.create_favorites(&ctx, parent, vec![favorite]).await?;
        Response::ok(results.remove(0))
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
        self.delete_favorites(&ctx, None, vec![path]).await?;
        Response::ok(Empty::default())
    }

    async fn batch_delete_favorites(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchDeleteFavoritesRequest>,
    ) -> ServiceResult<Empty> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        self.delete_favorites(&ctx, Some(parent), request.paths)
            .await?;
        Response::ok(Empty::default())
    }
}

/// A player, and where their profile is.
#[derive(Debug, Clone)]
struct PlayerFolder {
    id: i64,
    path: String,
    folder: PathBuf,
}

/// One heart that a call sets or clears.
#[derive(Debug, Clone)]
struct Change {
    kind: Type,
    target: String,
    set: bool,
}

/// What a write to the files did.
struct Applied {
    /// The hearts of each file that was read, after the write.
    after: Vec<(Type, BTreeSet<String>)>,
    /// The hearts that changed in the file, and what they are now.
    changed: Vec<(Type, String, bool)>,
}

impl App {
    async fn create_favorites(
        &self,
        ctx: &RequestContext,
        parent: String,
        favorites: Vec<Favorite>,
    ) -> Result<Vec<Favorite>, Error> {
        let files = self.files.lock().await;
        let wanted_parent = parent.clone();
        let read = self.db.read(move |conn| {
            let player = player_of(conn, &wanted_parent)?;
            let changes = favorites
                .iter()
                .map(|favorite| change_for(conn, favorite))
                .collect::<Result<Vec<_>, _>>()?;
            Ok((player, changes))
        });
        let (player, wanted) = read.await?;
        let folder = player.folder.clone();
        let for_files = wanted.clone();
        let files_for_write = files.clone();
        let applied =
            blocking(move || write_changes(&files_for_write, &folder, &for_files)).await?;
        let paths = wanted
            .iter()
            .map(|change| path_of(&player.path, change.kind, &change.target))
            .collect::<Vec<_>>();
        let write = move |tx: &Transaction<'_>, changes: &mut Changes| {
            let existed = paths
                .iter()
                .map(|path| {
                    let sql = "SELECT EXISTS (SELECT 1 FROM favorite WHERE path = ?)";
                    Ok((
                        path.clone(),
                        tx.query_row(sql, [path], |row| row.get::<_, bool>(0))?,
                    ))
                })
                .collect::<Result<HashMap<_, _>, rusqlite::Error>>()?;
            for (kind, targets) in &applied.after {
                save_kind(tx, &player, *kind, targets)?;
            }
            let mut seen = HashSet::new();
            for path in &paths {
                if !seen.insert(path.clone()) || existed[path] {
                    continue;
                }
                created::set(tx, path)?;
                let favorite = get(tx, path)?;
                changes.create(
                    path,
                    favorite.display_name.as_deref().unwrap_or(path.as_str()),
                );
            }
            for (kind, target, set) in &applied.changed {
                record_edit(tx, &player.path, *kind, target, *set)?;
            }
            paths.iter().map(|path| get(tx, path)).collect()
        };
        let results = self.db.write(Caller::of(ctx), write).await?;
        self.signals.projections.wake();
        Ok(results)
    }

    async fn delete_favorites(
        &self,
        ctx: &RequestContext,
        parent: Option<String>,
        paths: Vec<String>,
    ) -> Result<(), Error> {
        let files = self.files.lock().await;
        let wanted_paths = paths.clone();
        let read = self.db.read(move |conn| {
            if let Some(parent) = &parent
                && parent != "players/-"
            {
                check_parent(conn, parent)?;
            }
            let mut player: Option<PlayerFolder> = None;
            let mut rows = Vec::new();
            for path in &wanted_paths {
                let sql = "SELECT favorite.type, favorite.target, player.id, player.path, player.folder
                    FROM favorite JOIN player ON player.id = favorite.player WHERE favorite.path = ?";
                let found = conn
                    .query_row(sql, [path], |row| {
                        let kind = row::known::<Type>(row, "type")?;
                        Ok((
                            kind,
                            row.get::<_, String>("target")?,
                            PlayerFolder {
                                id: row.get("id")?,
                                path: row.get("path")?,
                                folder: PathBuf::from(row.get::<_, String>("folder")?),
                            },
                        ))
                    })
                    .optional()?;
                let Some((kind, target, owner)) = found else {
                    return Err(error::not_found(path));
                };
                if parent.as_deref().is_some_and(|parent| parent != "players/-" && parent != owner.path)
                {
                    let why = format!("`{path}` does not belong to the player in `parent`.");
                    return Err(error::invalid_field("paths", &why));
                }
                match &player {
                    Some(first) if first.path != owner.path => {
                        let why = "All paths must belong to one player.";
                        return Err(error::invalid_field("paths", why));
                    }
                    Some(_) => {}
                    None => player = Some(owner),
                }
                rows.push((path.clone(), kind, target));
            }
            Ok((player, rows))
        });
        let (player, rows) = read.await?;
        let Some(player) = player else {
            self.db.write(Caller::of(ctx), |_, _| Ok(())).await?;
            return Ok(());
        };
        let changes = rows
            .iter()
            .map(|(_, kind, target)| Change {
                kind: *kind,
                target: target.clone(),
                set: false,
            })
            .collect::<Vec<_>>();
        let files_for_write = files.clone();
        let folder = player.folder.clone();
        let applied = blocking(move || write_changes(&files_for_write, &folder, &changes)).await?;
        let wanted_paths = paths;
        let write = move |tx: &Transaction<'_>, changes: &mut Changes| {
            let old = wanted_paths
                .iter()
                .map(|path| Ok((path.clone(), get(tx, path)?)))
                .collect::<Result<Vec<_>, Error>>()?;
            for (kind, targets) in &applied.after {
                save_kind(tx, &player, *kind, targets)?;
            }
            for (kind, target, set) in &applied.changed {
                record_edit(tx, &player.path, *kind, target, *set)?;
            }
            for (path, favorite) in old {
                changes.delete(
                    &path,
                    favorite.display_name.as_deref().unwrap_or(path.as_str()),
                );
            }
            Ok(())
        };
        self.db.write(Caller::of(ctx), write).await?;
        self.signals.projections.wake();
        Ok(())
    }
}

fn player_of(conn: &Connection, path: &str) -> Result<PlayerFolder, Error> {
    let sql = "SELECT id, path, folder FROM player WHERE path = ?";
    let player = conn
        .query_row(sql, [path], |row| {
            Ok(PlayerFolder {
                id: row.get(0)?,
                path: row.get(1)?,
                folder: PathBuf::from(row.get::<_, String>(2)?),
            })
        })
        .optional()?;
    player.ok_or_else(|| error::not_found(path))
}

fn check_parent(conn: &Connection, parent: &str) -> Result<(), Error> {
    if parent == "players/-" {
        return Ok(());
    }
    let sql = "SELECT EXISTS (SELECT 1 FROM player WHERE path = ?)";
    if conn.query_row(sql, [parent], |row| row.get::<_, bool>(0))? {
        Ok(())
    } else {
        Err(error::not_found(parent))
    }
}

fn change_for(conn: &Connection, favorite: &Favorite) -> Result<Change, Error> {
    let wrong = || {
        error::invalid_field(
            "favorite",
            "It needs a `chart`, a `pack` or a `series` from the catalog.",
        )
    };
    let (kind, target) = match favorite.target.as_ref().ok_or_else(wrong)? {
        Target::Chart(path) => {
            let sql = "SELECT EXISTS (SELECT 1 FROM chart WHERE path = ?)";
            if !conn.query_row(sql, [path], |row| row.get::<_, bool>(0))? {
                return Err(error::not_found(path));
            }
            let hash = path
                .strip_prefix("charts/")
                .ok_or_else(|| error::invalid_field("favorite.chart", "It is not a chart path."))?;
            (Type::CHART, hash.to_owned())
        }
        Target::Pack(path) => {
            let sql = "SELECT folder_name FROM pack WHERE path = ?";
            let found = conn
                .query_row(sql, [path], |row| row.get::<_, String>(0))
                .optional()?;
            (Type::PACK, found.ok_or_else(|| error::not_found(path))?)
        }
        Target::Series(path) => {
            let sql = "SELECT series_display_name FROM pack WHERE series = ? LIMIT 1";
            let found = conn
                .query_row(sql, [path], |row| row.get::<_, Option<String>>(0))
                .optional()?;
            let name = found.flatten().ok_or_else(|| error::not_found(path))?;
            (Type::SERIES, name)
        }
        Target::UnresolvedChart(_) | Target::UnresolvedPack(_) | Target::UnresolvedSeries(_) => {
            return Err(wrong());
        }
    };
    Ok(Change {
        kind,
        target,
        set: true,
    })
}

/// Reads the files a call changes, applies the changes, and writes them. Puts the old bytes back if a later write fails.
fn write_changes(files: &FilesLock, folder: &Path, changes: &[Change]) -> Result<Applied, Error> {
    let kinds = KINDS
        .into_iter()
        .filter(|kind| changes.iter().any(|change| change.kind == *kind))
        .collect::<Vec<_>>();
    let mut originals = HashMap::<Type, Option<Vec<u8>>>::new();
    let mut writes = Vec::<(PathBuf, Vec<u8>)>::new();
    let mut moved = Vec::<(Type, String, bool)>::new();
    let mut after = Vec::<(Type, BTreeSet<String>)>::new();
    for kind in kinds {
        let file = file_path(folder, kind);
        let original = match fs::read(&file) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error::storage_failed(folder, &error)),
        };
        let before = match &original {
            Some(bytes) => {
                let text = std::str::from_utf8(bytes).map_err(|_error| {
                    let why = "cannot be read: it is not UTF-8";
                    error::blocked_by_problem(problems::invalid_file(
                        &file.display().to_string(),
                        why,
                    ))
                })?;
                parse_favorites(kind, text)
            }
            None => BTreeSet::new(),
        };
        let mut changed_here = BTreeSet::new();
        let mut sets = before.clone();
        for change in changes.iter().filter(|change| change.kind == kind) {
            if change.set {
                sets.insert(change.target.clone());
            } else {
                sets.remove(&change.target);
            }
            changed_here.insert(change.target.clone());
        }
        for target in changed_here {
            let now = sets.contains(&target);
            if before.contains(&target) != now {
                moved.push((kind, target, now));
            }
        }
        if sets != before {
            writes.push((file, render_favorites(kind, &sets)));
        }
        originals.insert(kind, original);
        after.push((kind, sets));
    }
    let mut written = Vec::new();
    for (file, bytes) in &writes {
        match files.replace(file, bytes) {
            Ok(()) => written.push(file.clone()),
            Err(error) => {
                for file in written.iter().rev() {
                    let kind = kind_of_file(file).expect("only our files are written");
                    let old = originals.get(&kind).and_then(Option::as_ref);
                    if let Some(bytes) = old {
                        let _: std::io::Result<()> = files.replace(file, bytes);
                    } else {
                        let _: std::io::Result<()> = files.delete(file);
                    }
                }
                return Err(error::storage_failed(folder, &error));
            }
        }
    }
    Ok(Applied {
        after,
        changed: moved,
    })
}

fn file_path(folder: &Path, kind: Type) -> PathBuf {
    folder.join(file_name(kind))
}

fn kind_of_file(file: &Path) -> Option<Type> {
    let name = file.file_name()?.to_str()?;
    KINDS.into_iter().find(|kind| file_name(*kind) == name)
}

fn path_of(player: &str, kind: Type, target: &str) -> String {
    let favorite = match kind {
        Type::CHART => format!("chart-{target}"),
        Type::PACK => format!("pack-{}", id::from_name(target)),
        Type::SERIES => format!("series-{}", id::from_name(target)),
        Type::TYPE_UNSPECIFIED => format!("unknown-{}", id::from_name(target)),
    };
    format!("{player}/favorites/{favorite}")
}

/// Writes what the files say about the hearts of a player, kind by kind, into the index.
fn save_kind(
    conn: &Connection,
    player: &PlayerFolder,
    kind: Type,
    targets: &BTreeSet<String>,
) -> Result<(), Error> {
    let sql = "SELECT target, path FROM favorite WHERE player = ? AND type = ?";
    let mut old = conn.prepare_cached(sql)?;
    let old = old.query_map(params![player.id, row::name(kind)], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let old = old.collect::<Result<HashMap<_, _>, _>>()?;
    for (target, path) in &old {
        if !targets.contains(target) {
            let sql = "DELETE FROM favorite WHERE player = ? AND type = ? AND target = ?";
            conn.execute(sql, params![player.id, row::name(kind), target])?;
            created::remove(conn, path)?;
        }
    }
    let sql = "INSERT INTO favorite (player, type, target, path) VALUES (?, ?, ?, ?)";
    let mut insert = conn.prepare_cached(sql)?;
    for target in targets {
        if !old.contains_key(target) {
            let path = path_of(&player.path, kind, target);
            insert.execute(params![player.id, row::name(kind), target, path])?;
        }
    }
    Ok(())
}

fn record_edit(
    conn: &Connection,
    player: &str,
    kind: Type,
    target: &str,
    set: bool,
) -> Result<(), Error> {
    let sql = "INSERT INTO player_edit (player, type, target, value, old_value, update_time)
        VALUES (?, ?, ?, ?, NULL, ?)
        ON CONFLICT (player, type, target) DO UPDATE SET value = excluded.value, old_value = NULL,
            update_time = excluded.update_time";
    conn.execute(
        sql,
        params![
            player,
            row::name(kind),
            target,
            if set { "SET" } else { "CLEAR" },
            time::now()
        ],
    )?;
    Ok(())
}

/// One heart as the API sends it.
fn from_row(row: &Row<'_>) -> rusqlite::Result<Favorite> {
    let kind = row::known::<Type>(row, "type")?;
    let raw = row.get::<_, String>("target")?;
    let target = match kind {
        Type::CHART => match row.get::<_, Option<String>>("chart_path")? {
            Some(path) => Target::Chart(path),
            None => Target::UnresolvedChart(raw),
        },
        Type::PACK => match row.get::<_, Option<String>>("pack_path")? {
            Some(path) => Target::Pack(path),
            None => Target::UnresolvedPack(raw),
        },
        Type::SERIES => match row.get::<_, Option<String>>("series_path")? {
            Some(path) => Target::Series(path),
            None => Target::UnresolvedSeries(raw),
        },
        Type::TYPE_UNSPECIFIED => Target::UnresolvedChart(raw),
    };
    let display_name = match kind {
        Type::CHART => row.get("chart_display_name")?,
        Type::PACK => row.get("pack_display_name")?,
        Type::SERIES => row.get("series_display_name")?,
        Type::TYPE_UNSPECIFIED => None,
    };
    Ok(Favorite {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        display_name,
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
    check_parent(conn, parent)?;
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let mut values = Vec::new();
    let mut where_sql = String::new();
    if parent != "players/-" {
        where_sql.push_str("player.path = ? AND ");
        values.push(parent.to_owned().into());
    }
    where_sql.push_str(&condition.sql);
    values.extend(condition.values);
    let sql = format!("SELECT count(*) {FROM} WHERE {where_sql}");
    let total = conn.query_row(&sql, params_from_iter(&values), |row| row.get(0))?;
    let sql = format!(
        "{SELECT} {FROM} WHERE {where_sql} ORDER BY favorite.path LIMIT {} OFFSET {}",
        page.size, page.offset
    );
    let mut favorites = conn.prepare(&sql)?;
    let favorites = favorites.query_map(params_from_iter(&values), from_row)?;
    Ok(ListFavoritesResponse {
        results: favorites.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListFavoritesResponse::default()
    })
}

/// What the index has of the hearts of all players.
#[derive(Default)]
struct Known {
    players: Vec<PlayerFolder>,
    favorites: HashMap<(String, Type), BTreeSet<String>>,
    /// The edits of ours that the game may not have yet, with what they set.
    edits: HashMap<(String, Type), Vec<(String, bool)>>,
}

impl Known {
    fn hearts(&self, player: &str, kind: Type) -> BTreeSet<String> {
        self.favorites
            .get(&(player.to_owned(), kind))
            .cloned()
            .unwrap_or_default()
    }
}

/// The hearts after one round of reading the files.
struct Plan {
    players: Vec<(PlayerFolder, Vec<KindPlan>)>,
    player_problems: Vec<(String, Problem)>,
    changed: bool,
}

struct KindPlan {
    kind: Type,
    targets: BTreeSet<String>,
    edits_done: Vec<String>,
}

/// Reads the favorite files of all players under the file lock, repairs lost edits, and writes the index.
///
/// Without `players_there`, the folder of the players is gone. Then nothing changes.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(app: &App, files: &FilesLock, players_there: bool) -> Result<Found, Error> {
    if !players_there {
        return Ok(Found::default());
    }
    let known = app.db.read(known).await?;
    let files = files.clone();
    let plan = blocking(move || Ok(read_all(&files, &known))).await?;
    let Plan {
        players,
        player_problems,
        changed,
    } = plan;
    let write = move |tx: &Transaction<'_>, _: &mut Changes| {
        for (player, kinds) in &players {
            for kind in kinds {
                save_kind(tx, player, kind.kind, &kind.targets)?;
                for target in &kind.edits_done {
                    let sql =
                        "DELETE FROM player_edit WHERE player = ? AND type = ? AND target = ?";
                    tx.execute(sql, params![player.path, row::name(kind.kind), target])?;
                }
            }
        }
        Ok(changed)
    };
    let changed = app.db.write(&Caller::server(), write).await?;
    Ok(Found {
        changed,
        player_problems,
    })
}

fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known = Known::default();
    let sql = "SELECT id, path, folder FROM player ORDER BY path";
    let mut players = conn.prepare_cached(sql)?;
    let players = players.query_map([], |row| {
        Ok(PlayerFolder {
            id: row.get(0)?,
            path: row.get(1)?,
            folder: PathBuf::from(row.get::<_, String>(2)?),
        })
    })?;
    known.players = players.collect::<Result<_, _>>()?;
    let sql = "SELECT player.path, favorite.type, favorite.target FROM favorite
        JOIN player ON player.id = favorite.player";
    let mut favorites = conn.prepare_cached(sql)?;
    let favorites = favorites.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row::known::<Type>(row, "type")?,
            row.get::<_, String>(2)?,
        ))
    })?;
    for favorite in favorites {
        let (player, kind, target) = favorite?;
        known
            .favorites
            .entry((player, kind))
            .or_default()
            .insert(target);
    }
    let sql = "SELECT player, type, target, value FROM player_edit WHERE type IN ('CHART', 'PACK', 'SERIES')";
    let mut edits = conn.prepare_cached(sql)?;
    let mut edits = edits.query([])?;
    while let Some(edit) = edits.next()? {
        let kind = match edit.get::<_, String>(1)?.as_str() {
            "CHART" => Type::CHART,
            "PACK" => Type::PACK,
            "SERIES" => Type::SERIES,
            _ => continue,
        };
        let player: String = edit.get(0)?;
        let target: String = edit.get(2)?;
        let set: String = edit.get(3)?;
        known
            .edits
            .entry((player, kind))
            .or_default()
            .push((target, set == "SET"));
    }
    Ok(known)
}

fn read_all(files: &FilesLock, known: &Known) -> Plan {
    let mut plan = Plan {
        players: Vec::new(),
        player_problems: Vec::new(),
        changed: false,
    };
    for player in &known.players {
        let (read, problems) = read_favorites(&player.folder);
        for problem in &problems {
            plan.player_problems
                .push((player.path.clone(), problem.clone()));
        }
        let mut kinds = Vec::new();
        for kind in KINDS {
            let file = file_path(&player.folder, kind);
            let file_name = file.display().to_string();
            let unreadable = problems
                .iter()
                .any(|problem| problem.file.as_deref() == Some(file_name.as_str()));
            let before = known.hearts(&player.path, kind);
            if unreadable {
                if !before.is_empty() {
                    plan.changed = true;
                }
                kinds.push(KindPlan {
                    kind,
                    targets: BTreeSet::new(),
                    edits_done: Vec::new(),
                });
                continue;
            }
            let file_set = match kind {
                Type::CHART => read.charts.clone(),
                Type::PACK => read.packs.clone(),
                Type::SERIES => read.series.clone(),
                Type::TYPE_UNSPECIFIED => BTreeSet::new(),
            };
            let mut targets = file_set.clone();
            let mut edits_done = Vec::new();
            let edits = known
                .edits
                .get(&(player.path.clone(), kind))
                .cloned()
                .unwrap_or_default();
            if file_set != before {
                let diff = before
                    .symmetric_difference(&file_set)
                    .cloned()
                    .collect::<BTreeSet<_>>();
                for (target, set) in edits {
                    let has = if set {
                        file_set.contains(&target)
                    } else {
                        !file_set.contains(&target)
                    };
                    if has {
                        // The game wrote the file. It has our edit now, or the player chose it there.
                        edits_done.push(target);
                    } else if diff.iter().any(|other| other != &target) {
                        // Something else changed too, so the game overwrote our edit.
                        if set {
                            targets.insert(target);
                        } else {
                            targets.remove(&target);
                        }
                    } else {
                        // Only our edit is missing, so the player took it back.
                        edits_done.push(target);
                    }
                }
            }
            if targets != file_set {
                let content = render_favorites(kind, &targets);
                if let Err(error) = files.replace(&file, &content) {
                    let what = format!("cannot be written: {error}");
                    let problem = problems::storage_failed(&file_name, &what);
                    plan.player_problems.push((player.path.clone(), problem));
                    targets.clone_from(&before);
                    edits_done.clear();
                }
            }
            if targets != before {
                plan.changed = true;
            }
            kinds.push(KindPlan {
                kind,
                targets,
                edits_done,
            });
        }
        plan.players.push((player.clone(), kinds));
    }
    plan
}
