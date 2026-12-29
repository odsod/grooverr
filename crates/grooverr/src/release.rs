//! `ReleaseService`: search indexers, and get one release that an indexer offers.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::text::fold;
use grooverr_indexers::{Failure, Info, Want};
use grooverr_proto::v1::{
    GetReleasePreviewRequest, GetReleaseRequest, ListReleasesRequest, ListReleasesResponse,
    Problem, Release, ReleasePreview, ReleaseService, Sync, indexer::State, release::Type,
};
use rusqlite::{Connection, params_from_iter, types::Value};

use crate::{
    app::App,
    indexer,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Argument, Condition, Field, Function, Kind, Order, Table, names},
        page::{self, Page},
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

const PUBLISH_TIME: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(release.value, '$.publishTime'))";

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
            sql: PUBLISH_TIME,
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
            sql: "ifnull(json_extract(release.value, '$.hasPreview'), FALSE)",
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
    ("publish_time", PUBLISH_TIME),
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

/// The path of the indexer that a release path belongs to.
pub(crate) fn indexer_path(path: &str) -> Option<String> {
    parts(path).map(|(_, indexer_path, _)| indexer_path)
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

fn failure_error(failure: &Failure) -> FetchError {
    match failure {
        Failure::NotFound => FetchError::NotFound,
        _ => FetchError::Site(Box::new(indexer::problem(failure))),
    }
}

async fn decorate_one(app: &App, mut release: Release) -> Result<Release, Error> {
    app.db
        .read(move |conn| {
            decorate_all(conn, std::slice::from_mut(&mut release))?;
            Ok(release)
        })
        .await
}

async fn cookie(app: &App, path: &str) -> Result<Option<String>, Error> {
    let path = path.to_owned();
    app.db.read(move |conn| indexer::cookie(conn, &path)).await
}

async fn fetch_core(app: &App, path: &str) -> Result<Release, FetchError> {
    let (info, indexer_path, release_id) = parts(path).ok_or(FetchError::NotFound)?;
    if let Some(release) = app.releases.get(path) {
        return Ok(decorate_one(app, release).await?);
    }
    let cookie = cookie(app, &indexer_path).await?;
    let result = app
        .indexers
        .get(info.id, &release_id, cookie.as_deref())
        .await;
    indexer::record(app, &indexer_path, result.as_ref().err()).await?;
    let release = result.map_err(|failure| failure_error(&failure))?;
    app.releases.put(release.clone());
    Ok(decorate_one(app, release).await?)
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

/// Starts the download of one release for the worker.
pub(crate) async fn download_for_worker(
    app: &App,
    path: &str,
) -> Result<grooverr_indexers::Download, FetchError> {
    let (info, indexer_path, release_id) = parts(path).ok_or(FetchError::NotFound)?;
    let cookie = cookie(app, &indexer_path).await?;
    let result = app
        .indexers
        .download(info.id, &release_id, cookie.as_deref())
        .await;
    indexer::record(app, &indexer_path, result.as_ref().err()).await?;
    result.map_err(|failure| failure_error(&failure))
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
        let want = condition
            .search
            .as_deref()
            .map_or(Want::Newest, Want::Search);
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
        let result = app
            .indexers
            .list(target.id, want, target.cookie.as_deref())
            .await;
        indexer::record(app, &target.path, result.as_ref().err()).await?;
        match result {
            Ok(found) => {
                for release in found {
                    app.releases.put(release.clone());
                    releases.push(release);
                }
            }
            Err(_) => unreachable.push(target.path.clone()),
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
    let json = serde_json::to_string(releases).map_err(|error| error::internal(&error))?;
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

#[derive(Debug, Clone)]
struct PackRow {
    path: String,
    display_name: String,
    song_count: i64,
    incomplete: Option<bool>,
}

#[derive(Debug, Clone)]
struct OriginRow {
    pack_path: String,
    page_url: String,
}

fn decorate_all(conn: &Connection, releases: &mut [Release]) -> Result<(), Error> {
    if releases.is_empty() {
        return Ok(());
    }
    let packs = load_packs(conn)?;
    let origins = load_origins(conn)?;
    for release in releases {
        decorate(&packs, &origins, release);
    }
    Ok(())
}

fn decorate(packs: &[PackRow], origins: &[OriginRow], release: &mut Release) {
    if release.r#type.and_then(|value| value.as_known()) == Some(Type::PACK) {
        release.pack = matched_pack(
            packs,
            origins,
            release.page_url.as_deref(),
            release.display_name.as_deref(),
            release.song_count,
        );
    }
}

fn matched_pack(
    packs: &[PackRow],
    origins: &[OriginRow],
    page_url: Option<&str>,
    display_name: Option<&str>,
    song_count: Option<i32>,
) -> Option<String> {
    if let Some(url) = page_url
        && let Some(origin) = origins.iter().find(|origin| origin.page_url == url)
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
    let sql = "SELECT pack.path, pack.display_name, pack.incomplete,
            (SELECT count(*) FROM song WHERE song.pack = pack.id) AS song_count
        FROM pack ORDER BY pack.path";
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok(PackRow {
            path: row.get("path")?,
            display_name: row.get("display_name")?,
            song_count: row.get("song_count")?,
            incomplete: row.get("incomplete")?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn load_origins(conn: &Connection) -> Result<Vec<OriginRow>, Error> {
    let sql = "SELECT pack.path, origin.page_url
        FROM origin JOIN pack ON pack.folder_name = origin.pack_folder
        WHERE origin.song_folder IS NULL AND origin.page_url IS NOT NULL ORDER BY pack.path";
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok(OriginRow {
            pack_path: row.get(0)?,
            page_url: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
