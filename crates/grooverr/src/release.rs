//! `ReleaseService`: search indexers, and get one release that an indexer offers.

pub(crate) mod preview;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use buffa::Message;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::text::fold;
use grooverr_indexers::{Failure, Info, Want};
use grooverr_proto::v1::{
    GetReleasePreviewRequest, GetReleaseRequest, ListReleasesRequest, ListReleasesResponse,
    Problem, Release, ReleasePreview, ReleaseService, Sync, release::Type,
};
use rusqlite::Connection;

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
const ALL_PACKS_TIME: Duration = Duration::from_hours(6);

/// What the sites answered a short time ago. So the next page of a search asks no site, and a release that was found can be
/// downloaded. It needs no limit, because the limiter slows requests to each site.
#[derive(Debug, Clone, Default)]
pub struct Cache {
    answers: Arc<Mutex<Vec<Answer>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Query {
    Newest,
    Search(String),
    Pack(String),
    AllPacks,
}

impl Query {
    fn want(&self) -> Want<'_> {
        match self {
            Self::Newest => Want::Newest,
            Self::Search(words) => Want::Search(words),
            Self::Pack(id) => Want::Pack(id),
            Self::AllPacks => Want::AllPacks,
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
    kept: Duration,
}

impl Cache {
    /// The answers that are still new, the newest last.
    fn answers(&self) -> MutexGuard<'_, Vec<Answer>> {
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.retain(|answer| answer.at.elapsed() < answer.kept);
        answers
    }

    /// What an indexer answered to the same search.
    fn list(&self, indexer: &str, query: &Query) -> Option<Vec<Release>> {
        let answers = self.answers();
        let mut answers = answers.iter().rev();
        let same = answers.find(|answer| answer.asked == indexer && &answer.query == query);
        same.map(|answer| answer.releases.clone())
    }

    /// A release that is in any answer, but not in the list of all packs.
    pub(crate) fn get(&self, path: &str) -> Option<Release> {
        let answers = self.answers();
        let mut releases = answers
            .iter()
            .rev()
            .filter(|answer| answer.query != Query::AllPacks)
            .flat_map(|answer| &answer.releases);
        let same = releases.find(|release| release.path.as_deref() == Some(path));
        same.cloned()
    }

    fn put(&self, asked: &str, query: Query, releases: Vec<Release>) {
        let kept = if query == Query::AllPacks {
            ALL_PACKS_TIME
        } else {
            CACHE_TIME
        };
        self.answers().push(Answer {
            asked: asked.to_owned(),
            query,
            releases,
            at: Instant::now(),
            kept,
        });
    }
}

const PUBLISH_TIME: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(value, '$.publishTime'))";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "json_extract(value, '$.displayName')",
            kind: Kind::Text,
        },
        Field {
            name: "artist",
            sql: "json_extract(value, '$.artist')",
            kind: Kind::Text,
        },
        Field {
            name: "credit",
            sql: "json_extract(value, '$.credit')",
            kind: Kind::Text,
        },
        Field {
            name: "length_seconds",
            sql: "json_extract(value, '$.lengthSeconds')",
            kind: Kind::Number,
        },
        Field {
            name: "min_bpm",
            sql: "json_extract(value, '$.minBpm')",
            kind: Kind::Number,
        },
        Field {
            name: "max_bpm",
            sql: "json_extract(value, '$.maxBpm')",
            kind: Kind::Number,
        },
        Field {
            name: "min_level",
            sql: "json_extract(value, '$.minLevel')",
            kind: Kind::Number,
        },
        Field {
            name: "max_level",
            sql: "json_extract(value, '$.maxLevel')",
            kind: Kind::Number,
        },
        Field {
            name: "type",
            sql: "json_extract(value, '$.type')",
            kind: Kind::Name(names::<Type>),
        },
        Field {
            name: "published_sync",
            sql: "json_extract(value, '$.publishedSync')",
            kind: Kind::Name(names::<Sync>),
        },
        Field {
            name: "song_count",
            sql: "CAST(json_extract(value, '$.songCount') AS INTEGER)",
            kind: Kind::Number,
        },
        Field {
            name: "size_bytes",
            sql: "CAST(json_extract(value, '$.sizeBytes') AS INTEGER)",
            kind: Kind::Number,
        },
        Field {
            name: "publish_time",
            sql: PUBLISH_TIME,
            kind: Kind::Time,
        },
        Field {
            name: "steps_types",
            sql: "COALESCE(json_extract(value, '$.stepsTypes'), '[]')",
            kind: Kind::Texts,
        },
        Field {
            name: "steps_types.size()",
            sql: "json_array_length(COALESCE(json_extract(value, '$.stepsTypes'), '[]'))",
            kind: Kind::Number,
        },
        Field {
            name: "has_preview",
            sql: "ifnull(json_extract(value, '$.hasPreview'), FALSE)",
            kind: Kind::Flag,
        },
        Field {
            name: "pack_release",
            sql: "json_extract(value, '$.packRelease')",
            kind: Kind::Path(None),
        },
        Field {
            name: "pack",
            sql: "json_extract(value, '$.pack')",
            kind: Kind::Path(Some(("pack", "path"))),
        },
        Field {
            name: "song",
            sql: "json_extract(value, '$.song')",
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
        "json_extract(value, '$.displayName') COLLATE NOCASE",
    ),
    (
        "song_count",
        "CAST(json_extract(value, '$.songCount') AS INTEGER)",
    ),
    (
        "size_bytes",
        "CAST(json_extract(value, '$.sizeBytes') AS INTEGER)",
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

impl FetchError {
    pub(crate) fn into_error(self, path: &str) -> Error {
        match self {
            Self::NotFound => error::not_found(path),
            Self::Site(problem) => error::blocked_by_problem(*problem),
            Self::Fault(error) => error,
        }
    }
}

impl From<Error> for FetchError {
    fn from(error: Error) -> Self {
        Self::Fault(error)
    }
}

impl From<Failure> for FetchError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::NotFound => Self::NotFound,
            _ => Self::Site(Box::new(indexer::problem(&failure))),
        }
    }
}

/// The path of an indexer that is on and has releases.
pub(crate) fn release_parent(indexer: &grooverr_proto::v1::Indexer) -> Option<String> {
    if indexer.enabled != Some(true) {
        return None;
    }
    let path = indexer.path.clone()?;
    indexer::info_of(&path)
        .is_some_and(|info| info.has_releases)
        .then_some(path)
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

/// Gets every pack of an indexer that has releases, kept for 6 hours.
pub(crate) async fn all_packs(app: &App, path: &str) -> Result<Option<Vec<Release>>, Error> {
    if let Some(found) = app.releases.list(path, &Query::AllPacks) {
        return Ok(Some(found));
    }
    let answer = indexer::ask(app, path, async |info, cookie| {
        app.indexers
            .list(info.id, Want::AllPacks, cookie.as_deref())
            .await
    })
    .await?;
    match answer {
        Some(Ok(found)) => {
            app.releases.put(path, Query::AllPacks, found.clone());
            Ok(Some(found))
        }
        Some(Err(_)) | None => Ok(None),
    }
}

/// Gets one release, from the cache or from its indexer.
pub(crate) async fn fetch(app: &App, path: &str) -> Result<Release, FetchError> {
    fetch_with(app, path, false).await
}

async fn fetch_with(app: &App, path: &str, details: bool) -> Result<Release, FetchError> {
    let (info, indexer_path, release_id) = parts(path).ok_or(FetchError::NotFound)?;
    if let Some(release) = app.releases.get(path) {
        if !details || !needs_details(&release) {
            return Ok(decorate_one(app, release).await?);
        }
        let detail = get_from_site(app, info, &indexer_path, &release_id).await?;
        let merged = merge_details(release, &detail);
        app.releases.put(path, Query::Newest, vec![merged.clone()]);
        return Ok(decorate_one(app, merged).await?);
    }
    let release = get_from_site(app, info, &indexer_path, &release_id).await?;
    app.releases.put(path, Query::Newest, vec![release.clone()]);
    Ok(decorate_one(app, release).await?)
}

fn needs_details(release: &Release) -> bool {
    release.r#type.and_then(|kind| kind.as_known()) == Some(Type::SONG) && release.steps.is_empty()
}

fn merge_details(mut cached: Release, detail: &Release) -> Release {
    let display_name = cached.display_name.take();
    let artist = cached.artist.take();
    cached.steps_types.clear();
    cached.steps.clear();
    cached
        .merge_from_slice(&detail.encode_to_vec())
        .expect("a release encodes and merges");
    if display_name.is_some() {
        cached.display_name = display_name;
    }
    if artist.is_some() {
        cached.artist = artist;
    }
    cached
}

async fn get_from_site(
    app: &App,
    info: &Info,
    indexer_path: &str,
    release_id: &str,
) -> Result<Release, FetchError> {
    let cookie = cookie(app, indexer_path).await?;
    let result = app
        .indexers
        .get(info.id, release_id, cookie.as_deref())
        .await;
    indexer::record(app, indexer_path, result.as_ref().err()).await?;
    result.map_err(FetchError::from)
}

/// Gets one release for a call.
///
/// # Errors
///
/// `NOT_FOUND` if the indexer or release is not there, or `BLOCKED_BY_PROBLEM`.
pub(crate) async fn get_release(app: &App, path: &str) -> Result<Release, Error> {
    fetch_with(app, path, true)
        .await
        .map_err(|failure| failure.into_error(path))
}

/// Starts the download of one release for the worker.
pub(crate) async fn download(
    app: &App,
    path: &str,
    release: &Release,
) -> Result<grooverr_indexers::Download, FetchError> {
    let (_, indexer_path, _) = parts(path).ok_or(FetchError::NotFound)?;
    let cookie = cookie(app, &indexer_path).await?;
    let result = app.indexers.download(release, cookie.as_deref()).await;
    indexer::record(app, &indexer_path, result.as_ref().err()).await?;
    result.map_err(FetchError::from)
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
            let indexers = if parent == "indexers/-" {
                indexer::list(conn)?
            } else {
                vec![indexer::get(conn, &parent)?]
            };
            let targets: Vec<String> = indexers
                .into_iter()
                .filter_map(|indexer| release_parent(&indexer))
                .collect();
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
                        .filter(|target| *target == owner)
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
            merge_copies(&mut releases);
            decorate_all(conn, &mut releases)?;
            list(conn, &releases, &condition, &order_by, &page, unreachable)
        };
        Response::ok(self.db.read(read).await?)
    }

    async fn get_release_preview(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetReleasePreviewRequest>,
    ) -> ServiceResult<ReleasePreview> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(preview::get(self, path).await?)
    }
}

/// Asks each site that has not answered the same a short time ago, one after the other. Gives the releases, and the indexers that did not answer or must not be asked now.
async fn ask_all(
    app: &App,
    targets: &[String],
    query: &Query,
) -> Result<(Vec<Release>, Vec<String>), Error> {
    let want = query.want();
    let mut releases = Vec::new();
    let mut unreachable = Vec::new();
    for path in targets {
        if let Some(found) = app.releases.list(path, query) {
            releases.extend(found);
            continue;
        }
        let answer = indexer::ask(app, path, async |info, cookie| {
            app.indexers.list(info.id, want, cookie.as_deref()).await
        })
        .await?;
        match answer {
            Some(Ok(found)) => {
                app.releases.put(path, query.clone(), found.clone());
                releases.extend(found);
            }
            Some(Err(_)) | None => unreachable.push(path.clone()),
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
    let found = crate::server::list::read(
        conn,
        releases,
        condition,
        order_by,
        "display_name",
        &ORDERS,
        page,
    )?;
    Ok(ListReleasesResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        unreachable,
        ..ListReleasesResponse::default()
    })
}

fn pack_owner(release: &Release) -> Option<&str> {
    let (owner, _) = release.path.as_deref()?.split_once("/releases/")?;
    Some(owner)
}

fn merge_copies(releases: &mut Vec<Release>) {
    let mut out: Vec<Release> = Vec::with_capacity(releases.len());
    let mut by_name = HashMap::<String, Vec<usize>>::new();
    for release in releases.drain(..) {
        if release.r#type.and_then(|kind| kind.as_known()) != Some(Type::PACK) {
            out.push(release);
            continue;
        }
        let folded = release.display_name.as_deref().map(fold);
        let index = folded
            .as_ref()
            .and_then(|name| by_name.get(name))
            .and_then(|places| {
                places.iter().copied().find(|&index| {
                    let first = &out[index];
                    let (Some(a), Some(b)) = (pack_owner(first), pack_owner(&release)) else {
                        return false;
                    };
                    let count = match (first.song_count, release.song_count) {
                        (Some(a), Some(b)) => a == b,
                        _ => true,
                    };
                    a != b && count
                })
            });
        if let Some(index) = index {
            if let Some(path) = release.path
                && !out[index].copy_releases.contains(&path)
            {
                out[index].copy_releases.push(path);
            }
            continue;
        }
        let index = out.len();
        if let Some(name) = folded {
            by_name.entry(name).or_default().push(index);
        }
        out.push(release);
    }
    *releases = out;
}

#[derive(Debug, Clone)]
struct PackRow {
    id: i64,
    path: String,
    display_name: String,
    song_count: i64,
    incomplete: Option<bool>,
}

#[derive(Debug, Clone)]
struct SongRow {
    path: String,
    display_name: Option<String>,
    translit_title: Option<String>,
    artist: Option<String>,
    translit_artist: Option<String>,
}

pub(crate) struct Catalog<'a> {
    conn: &'a Connection,
    packs: HashMap<String, Vec<PackRow>>,
    pack_ids: HashMap<String, i64>,
    pack_pages: HashMap<String, String>,
    song_pages: HashMap<String, (String, Option<String>)>,
    songs: HashMap<String, Vec<SongRow>>,
}

impl<'a> Catalog<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Result<Self, Error> {
        let mut packs = HashMap::<String, Vec<PackRow>>::new();
        let mut pack_ids = HashMap::new();
        for pack in load_packs(conn)? {
            pack_ids.insert(pack.path.clone(), pack.id);
            packs
                .entry(fold(&pack.display_name))
                .or_default()
                .push(pack);
        }
        Ok(Self {
            conn,
            packs,
            pack_ids,
            pack_pages: load_pack_pages(conn)?,
            song_pages: load_song_pages(conn)?,
            songs: HashMap::new(),
        })
    }

    pub(crate) fn pack_by_name(
        &self,
        display_name: &str,
        song_count: Option<i32>,
        any_count: bool,
    ) -> Option<String> {
        let name = fold(display_name);
        self.packs.get(&name)?.iter().find_map(|pack| {
            let fits = any_count
                || pack.incomplete == Some(true)
                || song_count.is_some_and(|count| i64::from(count) == pack.song_count);
            fits.then(|| pack.path.clone())
        })
    }

    pub(crate) fn song_by_name(
        &mut self,
        pack_path: &str,
        title: &str,
        artist: Option<&str>,
    ) -> Result<Option<String>, Error> {
        if !self.songs.contains_key(pack_path) {
            let Some(id) = self.pack_ids.get(pack_path).copied() else {
                return Ok(None);
            };
            self.songs
                .insert(pack_path.to_owned(), load_songs(self.conn, id)?);
        }
        Ok(song_match(&self.songs[pack_path], title, artist))
    }

    pub(crate) fn chart_by_hash(&self, hash: &str) -> Result<Option<String>, Error> {
        let path = format!("charts/{hash}");
        let found = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM chart WHERE path = ?)",
            [&path],
            |row| row.get::<_, bool>(0),
        )?;
        Ok(found.then_some(path))
    }

    fn decorate(&mut self, release: &mut Release) -> Result<(), Error> {
        match release.r#type.and_then(|value| value.as_known()) {
            Some(Type::PACK) => {
                release.pack = release
                    .page_url
                    .as_deref()
                    .and_then(|url| self.pack_pages.get(url).cloned())
                    .or_else(|| {
                        release
                            .display_name
                            .as_deref()
                            .and_then(|name| self.pack_by_name(name, release.song_count, false))
                    });
            }
            Some(Type::SONG) => {
                if let Some((pack, song)) = release
                    .page_url
                    .as_deref()
                    .and_then(|url| self.song_pages.get(url).cloned())
                {
                    release.pack = Some(pack);
                    release.song = song;
                    return Ok(());
                }
                let pack = release
                    .pack_display_name
                    .as_deref()
                    .and_then(|name| self.pack_by_name(name, None, true));
                let song = match (pack.as_deref(), release.display_name.as_deref()) {
                    (Some(pack_path), Some(title)) => {
                        self.song_by_name(pack_path, title, release.artist.as_deref())?
                    }
                    _ => None,
                };
                release.pack = pack;
                release.song = song;
            }
            _ => {}
        }
        Ok(())
    }
}

fn decorate_all(conn: &Connection, releases: &mut [Release]) -> Result<(), Error> {
    let mut catalog = Catalog::new(conn)?;
    for release in releases {
        catalog.decorate(release)?;
    }
    Ok(())
}

fn name_matches(value: Option<&str>, folded: &str) -> bool {
    value.is_some_and(|value| fold(value) == folded)
}

fn song_match(songs: &[SongRow], title: &str, artist: Option<&str>) -> Option<String> {
    let title = fold(title);
    if title.is_empty() {
        return None;
    }
    let mut found = songs
        .iter()
        .filter(|song| {
            name_matches(song.display_name.as_deref(), &title)
                || name_matches(song.translit_title.as_deref(), &title)
        })
        .collect::<Vec<_>>();
    if found.len() > 1 {
        let artist = artist.map(fold).filter(|value| !value.is_empty())?;
        found.retain(|song| {
            name_matches(song.artist.as_deref(), &artist)
                || name_matches(song.translit_artist.as_deref(), &artist)
        });
    }
    match found.as_slice() {
        [song] => Some(song.path.clone()),
        _ => None,
    }
}

fn load_packs(conn: &Connection) -> Result<Vec<PackRow>, Error> {
    let sql = "SELECT pack.id, pack.path, pack.display_name, pack.incomplete,
            (SELECT count(*) FROM song WHERE song.pack = pack.id) AS song_count
        FROM pack ORDER BY pack.path";
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok(PackRow {
            id: row.get(0)?,
            path: row.get(1)?,
            display_name: row.get(2)?,
            incomplete: row.get(3)?,
            song_count: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn load_pack_pages(conn: &Connection) -> Result<HashMap<String, String>, Error> {
    let sql = "SELECT origin.page_url, pack.path
        FROM origin JOIN pack ON pack.folder_name = origin.pack_folder
        WHERE origin.song_folder IS NULL AND origin.page_url IS NOT NULL ORDER BY pack.path DESC";
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    Ok(rows.collect::<Result<HashMap<_, _>, _>>()?)
}

fn load_song_pages(conn: &Connection) -> Result<HashMap<String, (String, Option<String>)>, Error> {
    let sql = "SELECT origin.page_url, pack.path, song.path
        FROM origin JOIN pack ON pack.folder_name = origin.pack_folder
        LEFT JOIN song ON song.pack = pack.id AND song.folder_name = origin.song_folder
        WHERE origin.song_folder IS NOT NULL AND origin.page_url IS NOT NULL
        ORDER BY pack.path DESC, song.path DESC";
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            (row.get::<_, String>(1)?, row.get::<_, Option<String>>(2)?),
        ))
    })?;
    Ok(rows.collect::<Result<HashMap<_, _>, _>>()?)
}

fn load_songs(conn: &Connection, pack: i64) -> Result<Vec<SongRow>, Error> {
    let sql = "SELECT song.path, song.display_name, song.translit_title, song.artist, song.translit_artist
        FROM song WHERE song.pack = ? ORDER BY song.path";
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map([pack], |row| {
        Ok(SongRow {
            path: row.get(0)?,
            display_name: row.get(1)?,
            translit_title: row.get(2)?,
            artist: row.get(3)?,
            translit_artist: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(indexer: &str, name: &str, song_count: Option<i32>) -> Release {
        Release {
            path: Some(format!("indexers/{indexer}/releases/pack-1")),
            display_name: Some(name.to_owned()),
            r#type: Some(Type::PACK.into()),
            song_count,
            ..Release::default()
        }
    }

    #[test]
    fn get_leaves_out_all_packs_answers() {
        let cache = Cache::default();
        let mut full = pack("zenius-i-vanisher", "Pack", Some(3));
        full.size_bytes = Some(123);
        let mut bare = full.clone();
        bare.song_count = None;
        bare.size_bytes = None;
        let path = full.path.clone().unwrap();
        cache.put("indexers/zenius-i-vanisher", Query::Newest, vec![full]);
        cache.put("indexers/zenius-i-vanisher", Query::AllPacks, vec![bare]);
        let got = cache.get(&path).unwrap();
        assert_eq!((got.song_count, got.size_bytes), (Some(3), Some(123)));

        let only = Cache::default();
        only.put("indexers/zenius-i-vanisher", Query::AllPacks, vec![got]);
        assert!(only.get(&path).is_none());
    }

    #[test]
    fn copies_merge_when_the_names_match_and_the_counts_agree() {
        let mut releases = vec![
            pack("one", "Pack", Some(2)),
            pack("two", "pack", Some(2)),
            pack("three", "PACK", None),
        ];
        merge_copies(&mut releases);
        assert_eq!(releases.len(), 1);
        assert_eq!(
            releases[0].copy_releases,
            vec![
                "indexers/two/releases/pack-1".to_owned(),
                "indexers/three/releases/pack-1".to_owned()
            ]
        );

        let mut releases = vec![pack("one", "Pack", Some(2)), pack("two", "Pack", Some(3))];
        merge_copies(&mut releases);
        assert_eq!(releases.len(), 2);

        let mut releases = vec![pack("one", "Pack", Some(2)), pack("one", "Pack", Some(2))];
        merge_copies(&mut releases);
        assert_eq!(releases.len(), 2);
    }
}
