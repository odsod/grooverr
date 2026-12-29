//! `ReleaseService`: search indexers, and get one release that an indexer offers.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use buffa::Enumeration;
use cel::{
    common::ast::{Expr, IdedExpr, LiteralValue, SourceInfo, operators},
    parser::Parser,
};
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::text::fold;
use grooverr_indexers::{Failure, Info, Want};
use grooverr_proto::v1::{
    GetReleasePreviewRequest, GetReleaseRequest, ListReleasesRequest, ListReleasesResponse,
    Problem, Release, ReleasePreview, ReleaseService, Sync, indexer::State, problem::Reason,
    release::Type,
};
use rusqlite::{Connection, params_from_iter, types::Value};
use serde_json::{Value as Json, json};

use crate::{
    app::App,
    indexer::{self, Outcome},
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Argument, Condition, Field, Function, Kind, Order, Table, names},
        page::{self, Page},
        prepare::to_snake_case,
        time,
    },
};

const CACHE_TIME: Duration = Duration::from_mins(10);
const CACHE_MAX: usize = 1000;

/// The releases that searches and gets gave, kept for a short time in memory.
#[derive(Debug, Clone, Default)]
pub struct Cache {
    entries: Arc<Mutex<Vec<Cached>>>,
}

#[derive(Debug, Clone)]
struct Cached {
    release: Release,
    at: Instant,
}

impl Cache {
    /// A release that is still remembered.
    pub(crate) fn get(&self, path: &str) -> Option<Release> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|entry| entry.at.elapsed() < CACHE_TIME);
        entries
            .iter()
            .rev()
            .find(|entry| entry.release.path.as_deref() == Some(path))
            .map(|entry| entry.release.clone())
    }

    /// Remembers a release, and forgets the oldest when there are too many.
    pub(crate) fn put(&self, release: Release) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|entry| entry.at.elapsed() < CACHE_TIME);
        let path = release.path.clone();
        entries.retain(|entry| entry.release.path != path);
        entries.push(Cached {
            release,
            at: Instant::now(),
        });
        if entries.len() > CACHE_MAX {
            let extra = entries.len() - CACHE_MAX;
            entries.drain(..extra);
        }
    }
}

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "type",
            sql: "json_extract(release.value, '$.type')",
            kind: Kind::Name(names::<Type>),
        },
        Field {
            name: "published_sync",
            sql: "json_extract(release.value, '$.publishedSync')",
            kind: Kind::Name(names::<Sync>),
        },
        Field {
            name: "song_count",
            sql: "CAST(json_extract(release.value, '$.songCount') AS INTEGER)",
            kind: Kind::Number,
        },
        Field {
            name: "size_bytes",
            sql: "CAST(json_extract(release.value, '$.sizeBytes') AS INTEGER)",
            kind: Kind::Number,
        },
        Field {
            name: "publish_time",
            sql: "json_extract(release.value, '$.publishTime')",
            kind: Kind::Time,
        },
        Field {
            name: "steps_types",
            sql: "COALESCE(json_extract(release.value, '$.stepsTypes'), '[]')",
            kind: Kind::Texts,
        },
        Field {
            name: "steps_types.size()",
            sql: "json_array_length(COALESCE(json_extract(release.value, '$.stepsTypes'), '[]'))",
            kind: Kind::Number,
        },
        Field {
            name: "has_preview",
            sql: "json_extract(release.value, '$.hasPreview')",
            kind: Kind::Flag,
        },
        Field {
            name: "pack_release",
            sql: "json_extract(release.value, '$.packRelease')",
            kind: Kind::Path(None),
        },
        Field {
            name: "pack",
            sql: "json_extract(release.value, '$.pack')",
            kind: Kind::Path(Some(("pack", "path"))),
        },
        Field {
            name: "song",
            sql: "json_extract(release.value, '$.song')",
            kind: Kind::Path(Some(("song", "path"))),
        },
    ],
    functions: &[Function {
        name: "search",
        argument: Argument::Words,
        sql: "? IS NOT NULL",
    }],
    lists: &[],
};

const ORDERS: [Order; 4] = [
    (
        "display_name",
        "json_extract(release.value, '$.displayName') COLLATE NOCASE",
    ),
    (
        "song_count",
        "CAST(json_extract(release.value, '$.songCount') AS INTEGER)",
    ),
    (
        "size_bytes",
        "CAST(json_extract(release.value, '$.sizeBytes') AS INTEGER)",
    ),
    (
        "publish_time",
        "json_extract(release.value, '$.publishTime')",
    ),
];

/// Why a release could not be got from an indexer.
pub(crate) enum FetchError {
    /// The site does not have it any more.
    NotFound,
    /// A site failure, as a problem for a download or an error for a call.
    Site(Box<Problem>),
    /// A fault of ours or of the database.
    Fault(Error),
}

impl From<Error> for FetchError {
    fn from(error: Error) -> Self {
        Self::Fault(error)
    }
}

pub(crate) fn failure_problem(failure: &Failure) -> Problem {
    let (reason, message) = match failure {
        Failure::NotFound => (
            Reason::SITE_DOWN,
            "The site does not have this release any more.".to_owned(),
        ),
        Failure::Down { message, .. } => (Reason::SITE_DOWN, message.clone()),
        Failure::NeedsCookie => (
            Reason::INDEXER_NEEDS_COOKIE,
            "The site needs a login. Log in there in a browser, and set its cookie.".to_owned(),
        ),
        Failure::Changed(message) => (Reason::INDEXER_CHANGED, message.clone()),
    };
    Problem {
        reason: Some(reason.into()),
        message: Some(message),
        ..Problem::default()
    }
}

/// The path of the indexer that a release path belongs to.
pub(crate) fn indexer_path(path: &str) -> Option<String> {
    let rest = path.strip_prefix("indexers/")?;
    let (id, release_id) = rest.split_once("/releases/")?;
    if release_id.is_empty() || release_id.contains('/') {
        return None;
    }
    grooverr_indexers::info(id)?;
    Some(format!("indexers/{id}"))
}

fn parts(path: &str) -> Option<(&'static Info, String, String)> {
    let rest = path.strip_prefix("indexers/")?;
    let (id, release_id) = rest.split_once("/releases/")?;
    if release_id.is_empty() || release_id.contains('/') {
        return None;
    }
    let info = grooverr_indexers::info(id)?;
    Some((info, format!("indexers/{}", info.id), release_id.to_owned()))
}

async fn note(
    app: &App,
    indexer_path: &str,
    current: &grooverr_proto::v1::Indexer,
    outcome: Outcome,
) -> Result<(), Error> {
    let quiet = matches!(outcome, Outcome::Ok)
        && current.state.and_then(|state| state.as_known()) == Some(State::ACTIVE)
        && current.problems.is_empty()
        && !current.retry_time.is_set();
    if quiet {
        app.retries.reset(indexer_path);
        return Ok(());
    }
    let recorded = indexer::plan(app, indexer_path, outcome);
    indexer::save(app, indexer_path, recorded).await?;
    Ok(())
}

async fn decorate_one(app: &App, mut release: Release) -> Result<Release, Error> {
    app.db
        .read(move |conn| {
            decorate_all(conn, std::slice::from_mut(&mut release))?;
            Ok(release)
        })
        .await
}

async fn fetch_core(app: &App, path: &str) -> Result<Release, FetchError> {
    let (info, indexer_path, release_id) = parts(path).ok_or(FetchError::NotFound)?;
    if let Some(release) = app.releases.get(path) {
        return Ok(decorate_one(app, release).await?);
    }
    let read_path = indexer_path.clone();
    let (current, cookie) = app
        .db
        .read(move |conn| {
            Ok((
                indexer::get(conn, &read_path)?,
                indexer::cookie(conn, &read_path)?,
            ))
        })
        .await?;
    match app
        .indexers
        .get(info.id, &release_id, cookie.as_deref())
        .await
    {
        Ok(release) => {
            note(app, &indexer_path, &current, Outcome::Ok).await?;
            app.releases.put(release.clone());
            Ok(decorate_one(app, release).await?)
        }
        Err(failure) => {
            let outcome = Outcome::from(failure.clone());
            note(app, &indexer_path, &current, outcome).await?;
            match failure {
                Failure::NotFound => Err(FetchError::NotFound),
                _ => Err(FetchError::Site(Box::new(failure_problem(&failure)))),
            }
        }
    }
}

/// Gets one release, from the cache or from its indexer.
///
/// # Errors
///
/// `NOT_FOUND` if the indexer or release is not there, or `BLOCKED_BY_PROBLEM`.
pub(crate) async fn get_release(app: &App, path: &str) -> Result<Release, Error> {
    match fetch_core(app, path).await {
        Ok(release) => Ok(release),
        Err(FetchError::NotFound) => Err(error::not_found(path)),
        Err(FetchError::Site(problem)) => Err(error::blocked_by_problem(*problem)),
        Err(FetchError::Fault(error)) => Err(error),
    }
}

/// Gets one release for the download worker.
pub(crate) async fn get_for_download(app: &App, path: &str) -> Result<Release, FetchError> {
    fetch_core(app, path).await
}

/// Starts the download of one release for the worker, and records what the site did.
pub(crate) async fn download_for_worker(
    app: &App,
    path: &str,
) -> Result<grooverr_indexers::Download, FetchError> {
    let (info, indexer_path, release_id) = parts(path).ok_or(FetchError::NotFound)?;
    let read_path = indexer_path.clone();
    let (current, cookie) = app
        .db
        .read(move |conn| {
            Ok((
                indexer::get(conn, &read_path)?,
                indexer::cookie(conn, &read_path)?,
            ))
        })
        .await?;
    match app
        .indexers
        .download(info.id, &release_id, cookie.as_deref())
        .await
    {
        Ok(download) => {
            note(app, &indexer_path, &current, Outcome::Ok).await?;
            Ok(download)
        }
        Err(failure) => {
            let outcome = Outcome::from(failure.clone());
            note(app, &indexer_path, &current, outcome).await?;
            match failure {
                Failure::NotFound => Err(FetchError::NotFound),
                _ => Err(FetchError::Site(Box::new(failure_problem(&failure)))),
            }
        }
    }
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl ReleaseService for App {
    async fn get_release(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetReleaseRequest>,
    ) -> ServiceResult<Release> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(get_release(self, &path).await?)
    }

    async fn list_releases(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListReleasesRequest>,
    ) -> ServiceResult<ListReleasesResponse> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&parent, &filter, &order_by],
        )?;
        let parent_for_read = parent.clone();
        let filter_for_read = filter.clone();
        let caller_for_read = caller.clone();
        let (targets, condition) = self
            .db
            .read(move |conn| {
                let all = if parent_for_read == "indexers/-" {
                    let all = indexer::list(conn)?;
                    all.into_iter()
                        .filter(|indexer| indexer.enabled == Some(true))
                        .collect::<Vec<_>>()
                } else {
                    vec![indexer::get(conn, &parent_for_read)?]
                };
                let condition =
                    filter::compile(conn, &TABLE, &caller_for_read, Some(&filter_for_read))?;
                let mut targets = Vec::new();
                for indexer in all {
                    let path = indexer.path.as_deref().unwrap_or_default().to_owned();
                    let Some(id) = indexer::id_of(&path) else {
                        continue;
                    };
                    let cookie = indexer::cookie(conn, &path)?;
                    targets.push(Target {
                        indexer,
                        id,
                        path,
                        cookie,
                    });
                }
                Ok((targets, condition))
            })
            .await?;
        let (search, pack_release) = search_and_pack(&filter)?;
        let want = if let Some(words) = search.as_deref() {
            Want::Search(words)
        } else if let Some(path) = pack_release.as_deref() {
            Want::PackSongs(path.rsplit('/').next().unwrap_or(path))
        } else {
            Want::Newest
        };
        let (mut releases, mut unreachable) = ask_all(self, &targets, want).await?;
        unreachable.sort();
        unreachable.dedup();
        let response = self
            .db
            .read(move |conn| {
                decorate_all(conn, &mut releases)?;
                list(conn, &releases, &condition, &order_by, &page, unreachable)
            })
            .await?;
        Response::ok(response)
    }

    #[expect(
        clippy::unused_async_trait_impl,
        reason = "the method is not built yet"
    )]
    async fn get_release_preview(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetReleasePreviewRequest>,
    ) -> ServiceResult<ReleasePreview> {
        Err(error::not_built())
    }
}

struct Target {
    indexer: grooverr_proto::v1::Indexer,
    id: &'static str,
    path: String,
    cookie: Option<String>,
}

async fn ask_all(
    app: &App,
    targets: &[Target],
    want: Want<'_>,
) -> Result<(Vec<Release>, Vec<String>), Error> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
        });
    let mut releases = Vec::new();
    let mut unreachable = Vec::new();
    for target in targets {
        if target.indexer.enabled != Some(true) {
            continue;
        }
        let state = target.indexer.state.and_then(|state| state.as_known());
        let due = target
            .indexer
            .retry_time
            .as_option()
            .is_none_or(|retry| retry.seconds <= now);
        match state {
            Some(State::FAILED) => {
                unreachable.push(target.path.clone());
                continue;
            }
            Some(State::SUSPENDED) if !due => {
                unreachable.push(target.path.clone());
                continue;
            }
            _ => {}
        }
        match app
            .indexers
            .list(target.id, want, target.cookie.as_deref())
            .await
        {
            Ok(found) => {
                note(app, &target.path, &target.indexer, Outcome::Ok).await?;
                for release in found {
                    app.releases.put(release.clone());
                    releases.push(release);
                }
            }
            Err(failure) => {
                let outcome = Outcome::from(failure);
                note(app, &target.path, &target.indexer, outcome).await?;
                unreachable.push(target.path.clone());
            }
        }
    }
    Ok((releases, unreachable))
}

fn list(
    conn: &Connection,
    releases: &[Release],
    condition: &Condition,
    order_by: &str,
    page: &Page,
    unreachable: Vec<String>,
) -> Result<ListReleasesResponse, Error> {
    let values = releases.iter().map(release_json).collect::<Vec<_>>();
    let json = serde_json::to_string(&values).map_err(|error| error::internal(&error))?;
    let count_sql = format!(
        "WITH release AS (SELECT value FROM json_each(?)) SELECT count(*) FROM release WHERE {}",
        condition.sql
    );
    let mut count_values = Vec::with_capacity(condition.values.len() + 1);
    count_values.push(Value::Text(json.clone()));
    count_values.extend(condition.values.iter().cloned());
    let total = conn.query_row(&count_sql, params_from_iter(count_values), |row| {
        row.get::<_, i64>(0)
    })?;
    let order = if order_by.trim().is_empty() {
        "CAST(release.key AS INTEGER)".to_owned()
    } else {
        filter::order(
            Some(order_by),
            "display_name",
            &ORDERS,
            "",
            "CAST(release.key AS INTEGER)",
        )
    };
    let sql = format!(
        "WITH release AS (SELECT key, value FROM json_each(?))
            SELECT CAST(key AS INTEGER) FROM release WHERE {} ORDER BY {} LIMIT {} OFFSET {}",
        condition.sql, order, page.size, page.offset
    );
    let mut select_values = Vec::with_capacity(condition.values.len() + 1);
    select_values.push(Value::Text(json));
    select_values.extend(condition.values.iter().cloned());
    let mut statement = conn.prepare(&sql)?;
    let indices = statement
        .query_map(params_from_iter(select_values), |row| row.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let results = indices
        .into_iter()
        .filter_map(|index| usize::try_from(index).ok())
        .filter_map(|index| releases.get(index).cloned())
        .collect();
    Ok(ListReleasesResponse {
        results,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        unreachable,
        ..ListReleasesResponse::default()
    })
}

fn release_json(release: &Release) -> Json {
    let type_name = release
        .r#type
        .and_then(|value| value.as_known())
        .map(|value| value.proto_name());
    let sync = release
        .published_sync
        .and_then(|value| value.as_known())
        .map(|value| value.proto_name());
    let steps_types = release
        .steps_types
        .iter()
        .filter_map(buffa::EnumValue::as_known)
        .map(|value| value.proto_name())
        .collect::<Vec<_>>();
    let publish_time = release
        .publish_time
        .as_option()
        .and_then(|time| jiff::Timestamp::from_second(time.seconds).ok())
        .map(time::text);
    json!({
        "displayName": release.display_name,
        "type": type_name,
        "sizeBytes": release.size_bytes,
        "stepsTypes": steps_types,
        "publishedSync": sync,
        "publishTime": publish_time,
        "pack": release.pack,
        "copyReleases": release.copy_releases,
        "songCount": release.song_count,
        "packRelease": release.pack_release,
        "artist": release.artist,
        "hasPreview": release.has_preview.unwrap_or(false),
        "song": release.song,
        "path": release.path,
    })
}

#[derive(Debug, Clone)]
struct PackRow {
    path: String,
    folder_name: String,
    display_name: String,
    song_count: i64,
    incomplete: Option<bool>,
}

#[derive(Debug, Clone)]
struct OriginRow {
    pack_path: String,
    song_folder: Option<String>,
    page_url: String,
}

fn decorate_all(conn: &Connection, releases: &mut [Release]) -> Result<(), Error> {
    if releases.is_empty() {
        return Ok(());
    }
    let packs = load_packs(conn)?;
    let origins = load_origins(conn)?;
    for release in releases {
        decorate(&packs, &origins, conn, release)?;
    }
    Ok(())
}

fn decorate(
    packs: &[PackRow],
    origins: &[OriginRow],
    conn: &Connection,
    release: &mut Release,
) -> Result<(), Error> {
    let known_type = release.r#type.and_then(|value| value.as_known());
    match known_type {
        Some(Type::PACK) => {
            release.pack = matched_pack(
                packs,
                origins,
                release.page_url.as_deref(),
                release.display_name.as_deref(),
                release.song_count,
            );
        }
        Some(Type::SONG) => {
            let origin = release.page_url.as_deref().and_then(|url| {
                origins
                    .iter()
                    .find(|origin| origin.song_folder.is_some() && origin.page_url == url)
            });
            let pack_path = origin.map(|origin| origin.pack_path.clone());
            let Some(pack_path) = pack_path else {
                return Ok(());
            };
            let pack = packs.iter().find(|pack| pack.path == pack_path);
            if let Some(pack) = pack {
                release.pack = Some(pack.path.clone());
                release.song = matching_song(conn, &pack.folder_name, release)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn matched_pack(
    packs: &[PackRow],
    origins: &[OriginRow],
    page_url: Option<&str>,
    display_name: Option<&str>,
    song_count: Option<i32>,
) -> Option<String> {
    if let Some(url) = page_url
        && let Some(origin) = origins
            .iter()
            .find(|origin| origin.song_folder.is_none() && origin.page_url == url)
    {
        return Some(origin.pack_path.clone());
    }
    let name = fold(display_name?);
    packs.iter().find_map(|pack| {
        if fold(&pack.display_name) != name {
            return None;
        }
        let incomplete = pack.incomplete == Some(true);
        let same_count = song_count.is_some_and(|count| i64::from(count) == pack.song_count);
        (incomplete || same_count).then(|| pack.path.clone())
    })
}

fn load_packs(conn: &Connection) -> Result<Vec<PackRow>, Error> {
    let sql = "SELECT pack.path, pack.folder_name, pack.display_name, pack.incomplete,
            (SELECT count(*) FROM song WHERE song.pack = pack.id) AS song_count
        FROM pack ORDER BY pack.path";
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok(PackRow {
            path: row.get("path")?,
            folder_name: row.get("folder_name")?,
            display_name: row.get("display_name")?,
            song_count: row.get("song_count")?,
            incomplete: row.get("incomplete")?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn load_origins(conn: &Connection) -> Result<Vec<OriginRow>, Error> {
    let sql = "SELECT pack.path, origin.song_folder, origin.page_url
        FROM origin JOIN pack ON pack.folder_name = origin.pack_folder
        WHERE origin.page_url IS NOT NULL ORDER BY pack.path";
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok(OriginRow {
            pack_path: row.get(0)?,
            song_folder: row.get(1)?,
            page_url: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn matching_song(
    conn: &Connection,
    pack_folder: &str,
    release: &Release,
) -> Result<Option<String>, Error> {
    let title = fold(release.display_name.as_deref().unwrap_or_default());
    let artist = fold(release.artist.as_deref().unwrap_or_default());
    let sql = "SELECT song.path, song.display_name, song.artist
        FROM song JOIN pack ON pack.id = song.pack
        WHERE pack.folder_name = ? ORDER BY song.path";
    let mut statement = conn.prepare(sql)?;
    let mut rows = statement.query([pack_folder])?;
    while let Some(row) = rows.next()? {
        let path = row.get::<_, String>(0)?;
        let song_title = row.get::<_, Option<String>>(1)?.unwrap_or_default();
        let song_artist = row.get::<_, Option<String>>(2)?.unwrap_or_default();
        if fold(&song_title) == title && fold(&song_artist) == artist {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

#[derive(Default)]
struct Extract {
    search: Option<String>,
    pack: Option<String>,
}

fn search_and_pack(filter_text: &str) -> Result<(Option<String>, Option<String>), Error> {
    if filter_text.trim().is_empty() {
        return Ok((None, None));
    }
    let (expression, source) =
        Parser::new()
            .parse_with_source_info(filter_text)
            .map_err(|error| {
                error::invalid_filter(
                    "filter",
                    0,
                    &format!("It cannot be read: {error}."),
                    &filter::supported(&TABLE),
                )
            })?;
    let mut extract = Extract::default();
    walk_extract(&expression, &source, false, &mut extract)?;
    Ok((extract.search, extract.pack))
}

fn walk_extract(
    expression: &IdedExpr,
    source: &SourceInfo,
    bad: bool,
    extract: &mut Extract,
) -> Result<(), Error> {
    match &expression.expr {
        Expr::Call(call) => {
            if call.target.is_none() && call.func_name == "search" {
                if bad {
                    return Err(extract_error(
                        expression,
                        source,
                        "`search()` cannot be inside `||` or `!`.",
                    ));
                }
                if extract.search.is_some() {
                    return Err(extract_error(
                        expression,
                        source,
                        "`search()` can be used only once.",
                    ));
                }
                if let Some(Expr::Literal(LiteralValue::String(text))) =
                    call.args.first().map(|argument| &argument.expr)
                {
                    extract.search = Some(text.inner().to_owned());
                }
            }
            if call.func_name == operators::EQUALS
                && call.args.len() == 2
                && !bad
                && extract.pack.is_none()
            {
                let left = &call.args[0];
                let right = &call.args[1];
                let text_of = |argument: &IdedExpr| match &argument.expr {
                    Expr::Literal(LiteralValue::String(text)) => Some(text.inner().to_owned()),
                    _ => None,
                };
                let pack = field_of(left)
                    .filter(|field| field == "pack_release")
                    .and_then(|_| text_of(right))
                    .or_else(|| {
                        field_of(right)
                            .filter(|field| field == "pack_release")
                            .and_then(|_| text_of(left))
                    });
                if let Some(path) = pack {
                    extract.pack = Some(path);
                }
            }
            let child_bad = bad
                || matches!(
                    call.func_name.as_str(),
                    operators::LOGICAL_OR | operators::LOGICAL_NOT
                );
            for argument in &call.args {
                walk_extract(argument, source, child_bad, extract)?;
            }
            if let Some(target) = &call.target {
                walk_extract(target, source, child_bad, extract)?;
            }
        }
        Expr::List(list) => {
            for element in &list.elements {
                walk_extract(element, source, bad, extract)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn field_of(expression: &IdedExpr) -> Option<String> {
    match &expression.expr {
        Expr::Ident(name) => Some(to_snake_case(name)),
        _ => None,
    }
}

fn extract_error(expression: &IdedExpr, source: &SourceInfo, description: &str) -> Error {
    let byte = source
        .offset_for(expression.id)
        .map_or(0, |(start, _)| start as usize);
    let position = source
        .source
        .char_indices()
        .take_while(|(start, _)| *start < byte)
        .count();
    error::invalid_filter("filter", position, description, &filter::supported(&TABLE))
}
