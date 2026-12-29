//! `ReleaseService`: search indexers, and get one release that an indexer offers.

use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::text::fold;
use grooverr_indexers::{Failure, Info, Want};
use grooverr_proto::v1::{
    GetReleasePreviewRequest, GetReleaseRequest, ListReleasesRequest, ListReleasesResponse,
    Problem, Release, ReleasePreview, ReleaseService, Sync, indexer::State, release::Type,
};
use rusqlite::{Connection, Row};

use crate::{
    app::App,
    indexer,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Argument, Condition, Field, Function, Kind, Order, Table, names},
        page::Page,
    },
};

const CACHE_TIME: Duration = Duration::from_mins(10);

/// What the sites answered a short time ago. So the next page of a search asks no site, and a release that was found can be
/// downloaded. It needs no limit, because the wait between requests is one.
#[derive(Debug, Clone, Default)]
pub struct Cache {
    answers: Arc<Mutex<Vec<Answer>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Query {
    Newest,
    Search(String),
    Pack(String),
}

impl Query {
    fn want(&self) -> Want<'_> {
        match self {
            Self::Newest => Want::Newest,
            Self::Search(words) => Want::Search(words),
            Self::Pack(id) => Want::Pack(id),
        }
    }
}

#[derive(Debug)]
struct Answer {
    /// The path of the indexer, or of the one release that was asked for.
    asked: String,
    query: Query,
    releases: Vec<Release>,
    at: Instant,
}

impl Cache {
    /// The answers that are still new, the newest last.
    fn answers(&self) -> MutexGuard<'_, Vec<Answer>> {
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.retain(|answer| answer.at.elapsed() < CACHE_TIME);
        answers
    }

    /// What an indexer answered to the same search.
    fn list(&self, indexer: &str, query: &Query) -> Option<Vec<Release>> {
        let answers = self.answers();
        let mut answers = answers.iter().rev();
        let same = answers.find(|answer| answer.asked == indexer && &answer.query == query);
        same.map(|answer| answer.releases.clone())
    }

    /// A release that is in any answer.
    pub(crate) fn get(&self, path: &str) -> Option<Release> {
        let answers = self.answers();
        let mut releases = answers.iter().rev().flat_map(|answer| &answer.releases);
        let same = releases.find(|release| release.path.as_deref() == Some(path));
        same.cloned()
    }

    fn put(&self, asked: &str, query: Query, releases: Vec<Release>) {
        self.answers().push(Answer {
            asked: asked.to_owned(),
            query,
            releases,
            at: Instant::now(),
        });
    }
}

const PUBLISH_TIME: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(release.value, '$.publishTime'))";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "json_extract(release.value, '$.displayName')",
            kind: Kind::Text,
        },
        Field {
            name: "artist",
            sql: "json_extract(release.value, '$.artist')",
            kind: Kind::Text,
        },
        Field {
            name: "credit",
            sql: "json_extract(release.value, '$.credit')",
            kind: Kind::Text,
        },
        Field {
            name: "length_seconds",
            sql: "json_extract(release.value, '$.lengthSeconds')",
            kind: Kind::Number,
        },
        Field {
            name: "min_bpm",
            sql: "json_extract(release.value, '$.minBpm')",
            kind: Kind::Number,
        },
        Field {
            name: "max_bpm",
            sql: "json_extract(release.value, '$.maxBpm')",
            kind: Kind::Number,
        },
        Field {
            name: "min_level",
            sql: "json_extract(release.value, '$.minLevel')",
            kind: Kind::Number,
        },
        Field {
            name: "max_level",
            sql: "json_extract(release.value, '$.maxLevel')",
            kind: Kind::Number,
        },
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
    let (indexer, release_id) = path.split_once("/releases/")?;
    if release_id.is_empty() || release_id.contains('/') {
        return None;
    }
    let info = indexer::info_of(indexer)?;
    Some((info, indexer.to_owned(), release_id.to_owned()))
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

/// Gets one release, from the cache or from its indexer.
pub(crate) async fn fetch(app: &App, path: &str) -> Result<Release, FetchError> {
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
    app.releases.put(path, Query::Newest, vec![release.clone()]);
    Ok(decorate_one(app, release).await?)
}

/// Gets one release for a call.
///
/// # Errors
///
/// `NOT_FOUND` if the indexer or release is not there, or `BLOCKED_BY_PROBLEM`.
pub(crate) async fn get_release(app: &App, path: &str) -> Result<Release, Error> {
    match fetch(app, path).await {
        Ok(release) => Ok(release),
        Err(FetchError::NotFound) => Err(error::not_found(path)),
        Err(FetchError::Site(problem)) => Err(error::blocked_by_problem(*problem)),
        Err(FetchError::Fault(error)) => Err(error),
    }
}

/// Starts the download of one release for the worker.
pub(crate) async fn download(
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
        let read = move |conn: &Connection| {
            let mut indexers = if parent == "indexers/-" {
                indexer::list(conn)?
            } else {
                vec![indexer::get(conn, &parent)?]
            };
            indexers.retain(|indexer| indexer.enabled == Some(true));
            let targets = indexers.into_iter().map(|indexer| {
                let path = indexer.path.clone().unwrap_or_default();
                let cookie = indexer::cookie(conn, &path)?;
                Ok(Target {
                    indexer,
                    path,
                    cookie,
                })
            });
            let targets = targets.collect::<Result<Vec<_>, Error>>()?;
            let condition = filter::compile(conn, &TABLE, &caller, Some(&filter))?;
            Ok((targets, condition))
        };
        let (targets, condition) = self.db.read(read).await?;
        let pack_path = condition
            .exact_paths
            .iter()
            .find(|(name, _)| *name == "pack_release")
            .map(|(_, path)| path.clone());
        let (targets, query) = if let Some(path) = pack_path {
            match parts(&path) {
                Some((_, owner, release_id)) => (
                    targets
                        .into_iter()
                        .filter(|target| target.path == owner)
                        .collect(),
                    Query::Pack(release_id),
                ),
                None => (Vec::new(), Query::Newest),
            }
        } else if let Some(words) = condition.search.clone() {
            (targets, Query::Search(words))
        } else {
            (targets, Query::Newest)
        };
        let (mut releases, unreachable) = ask_all(self, &targets, &query).await?;
        let read = move |conn: &Connection| {
            decorate_all(conn, &mut releases)?;
            list(conn, &releases, &condition, &order_by, &page, unreachable)
        };
        Response::ok(self.db.read(read).await?)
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
    path: String,
    cookie: Option<String>,
}

/// Asks each site that has not answered the same a short time ago, one after the other. Gives the releases, and the indexers that did not answer or must not be asked now.
async fn ask_all(
    app: &App,
    targets: &[Target],
    query: &Query,
) -> Result<(Vec<Release>, Vec<String>), Error> {
    let want = query.want();
    let now = jiff::Timestamp::now().as_second();
    let mut releases = Vec::new();
    let mut unreachable = Vec::new();
    for Target {
        indexer,
        path,
        cookie,
    } in targets
    {
        if let Some(found) = app.releases.list(path, query) {
            releases.extend(found);
            continue;
        }
        let retry = indexer.retry_time.as_option();
        let can_ask = match indexer.state.and_then(|state| state.as_known()) {
            Some(State::FAILED) => false,
            Some(State::SUSPENDED) => retry.is_none_or(|retry| retry.seconds <= now),
            _ => true,
        };
        let info = indexer::info_of(path).filter(|_| can_ask);
        let Some(info) = info else {
            unreachable.push(path.clone());
            continue;
        };
        let found = app.indexers.list(info.id, want, cookie.as_deref()).await;
        indexer::record(app, path, found.as_ref().err()).await?;
        match found {
            Ok(found) => {
                app.releases.put(path, query.clone(), found.clone());
                releases.extend(found);
            }
            Err(_) => unreachable.push(path.clone()),
        }
    }
    unreachable.sort();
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
    let mut values = vec![json.into()];
    values.extend(condition.values.iter().cloned());
    let count = format!(
        "WITH release AS (SELECT value FROM json_each(?)) SELECT count(*) FROM release WHERE {}",
        condition.sql
    );
    let order = if order_by.trim().is_empty() {
        "key".to_owned()
    } else {
        filter::order(Some(order_by), "display_name", &ORDERS, "", "key")
    };
    let limit = page.limit();
    let sql = format!(
        "WITH release AS (SELECT key, value FROM json_each(?)) SELECT key FROM release WHERE {} ORDER BY {order} {limit}",
        condition.sql
    );
    let release = |row: &Row<'_>| Ok(releases[row.get::<_, u32>(0)? as usize].clone());
    let found = page.read(conn, &count, &sql, &values, release)?;
    Ok(ListReleasesResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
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
