//! What sites say is good (ADR-0030).

use std::{collections::HashMap, sync::Arc, time::Duration};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::text::fold;
use grooverr_indexers::{Info, RankingList};
use grooverr_proto::v1::{
    Difficulty, GetRankingEntryRequest, GetRankingRequest, ListRankingEntriesRequest,
    ListRankingEntriesResponse, ListRankingsRequest, ListRankingsResponse, Ranking, RankingEntry,
    RankingEntryService, RankingService, StepsType, ranking_entry::Type as EntryType,
    release::Type as ReleaseType,
};
use rusqlite::Connection;
use tokio::{sync::Mutex as AsyncMutex, time::Instant};

use crate::{
    app::App,
    indexer, release,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table, names},
        list,
        page::Page,
    },
};

/// What the sites answered a short time ago.
#[derive(Debug, Clone, Default)]
pub struct Cache {
    sites: Arc<AsyncMutex<Vec<Cached>>>,
}

#[derive(Debug)]
struct Cached {
    path: String,
    lists: Vec<RankingList>,
    at: Instant,
    kept: Duration,
}

macro_rules! json_field {
    ($name:literal, $path:literal, $kind:expr) => {
        Field {
            name: $name,
            sql: concat!("json_extract(value, '$.", $path, "')"),
            kind: $kind,
        }
    };
}

const fn order(name: &'static str, sql: &'static str) -> Order {
    (name, sql)
}

const RANKING_TABLE: Table = Table {
    fields: &[
        json_field!("display_name", "displayName", Kind::Text),
        json_field!("entry_type", "entryType", Kind::Name(names::<EntryType>)),
        Field {
            name: "update_time",
            sql: "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(value, '$.updateTime'))",
            kind: Kind::Time,
        },
        Field {
            name: "start_time",
            sql: "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(value, '$.startTime'))",
            kind: Kind::Time,
        },
        Field {
            name: "end_time",
            sql: "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(value, '$.endTime'))",
            kind: Kind::Time,
        },
    ],
    functions: &[],
    lists: &[],
};

const RANKING_ORDERS: [Order; 2] = [
    order(
        "display_name",
        "json_extract(value, '$.displayName') COLLATE NOCASE",
    ),
    order(
        "update_time",
        "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(value, '$.updateTime'))",
    ),
];

const ENTRY_TABLE: Table = Table {
    fields: &[
        json_field!("display_name", "displayName", Kind::Text),
        json_field!("artist", "artist", Kind::Text),
        json_field!("pack_display_name", "packDisplayName", Kind::Text),
        json_field!("unresolved_chart", "unresolvedChart", Kind::Text),
        json_field!("pack", "pack", Kind::Path(Some(("pack", "path")))),
        json_field!("song", "song", Kind::Path(Some(("song", "path")))),
        json_field!("chart", "chart", Kind::Path(Some(("chart", "path")))),
        Field {
            name: "releases",
            sql: "COALESCE(json_extract(value, '$.releases'), '[]')",
            kind: Kind::Texts,
        },
        Field {
            name: "releases.size()",
            sql: "json_array_length(COALESCE(json_extract(value, '$.releases'), '[]'))",
            kind: Kind::Number,
        },
        json_field!("steps_type", "stepsType", Kind::Name(names::<StepsType>)),
        json_field!("difficulty", "difficulty", Kind::Name(names::<Difficulty>)),
        json_field!("position", "position", Kind::Number),
        json_field!("score", "score", Kind::Number),
        json_field!("play_count", "playCount", Kind::Number),
        json_field!("player_count", "playerCount", Kind::Number),
        json_field!("song_count", "songCount", Kind::Number),
        json_field!("level", "level", Kind::Number),
    ],
    functions: &[],
    lists: &[],
};

const ENTRY_ORDERS: [Order; 6] = [
    order("position", "json_extract(value, '$.position')"),
    order("score", "json_extract(value, '$.score')"),
    order("play_count", "json_extract(value, '$.playCount')"),
    order("player_count", "json_extract(value, '$.playerCount')"),
    order("level", "json_extract(value, '$.level')"),
    order(
        "display_name",
        "json_extract(value, '$.displayName') COLLATE NOCASE",
    ),
];

fn ranking_parts(path: &str) -> Option<(&'static Info, String)> {
    let (indexer_path, ranking_id) = path.split_once("/rankings/")?;
    if ranking_id.is_empty() || ranking_id.contains('/') {
        return None;
    }
    Some((indexer::info_of(indexer_path)?, indexer_path.to_owned()))
}

fn entry_ranking(path: &str) -> Option<String> {
    let (ranking_path, entry_id) = path.split_once("/entries/")?;
    if entry_id.is_empty() || entry_id.contains('/') {
        return None;
    }
    ranking_parts(ranking_path)?;
    Some(ranking_path.to_owned())
}

async fn enabled(app: &App, indexer_path: &str) -> Result<bool, Error> {
    let wanted = indexer_path.to_owned();
    app.db
        .read(move |conn| Ok(indexer::get(conn, &wanted)?.enabled == Some(true)))
        .await
}

/// Reads all rankings of one site, from its cache or from the site.
async fn load(app: &App, path: &str, info: &Info) -> Result<Vec<RankingList>, release::FetchError> {
    let kept = info.rankings_kept.ok_or(release::FetchError::NotFound)?;
    let mut cache = app.rankings.sites.lock().await;
    cache.retain(|cached| cached.at.elapsed() < cached.kept);
    if let Some(found) = cache.iter().rev().find(|cached| cached.path == path) {
        return Ok(found.lists.clone());
    }
    let answer = indexer::ask(app, path, async |info, cookie| {
        app.indexers.rankings(info.id, cookie.as_deref()).await
    })
    .await?;
    match answer {
        Some(Ok(lists)) => {
            cache.push(Cached {
                path: path.to_owned(),
                lists: lists.clone(),
                at: Instant::now(),
                kept,
            });
            Ok(lists)
        }
        Some(Err(failure)) => Err(failure.into()),
        None => {
            let wanted = path.to_owned();
            let problem = app
                .db
                .read(move |conn| {
                    let indexer = indexer::get(conn, &wanted)?;
                    Ok(indexer.problems.into_iter().next())
                })
                .await?;
            Err(match problem {
                Some(problem) => release::FetchError::Site(Box::new(problem)),
                None => release::FetchError::NotFound,
            })
        }
    }
}

/// One ranking of one site, from its cache or from the site.
async fn ranking_list(app: &App, path: &str) -> Result<RankingList, Error> {
    let (info, indexer_path) = ranking_parts(path).ok_or_else(|| error::not_found(path))?;
    if !enabled(app, &indexer_path).await? {
        return Err(error::not_found(path));
    }
    let lists = load(app, &indexer_path, info)
        .await
        .map_err(|failure| failure.into_error(path))?;
    lists
        .into_iter()
        .find(|list| list.ranking.path.as_deref() == Some(path))
        .ok_or_else(|| error::not_found(path))
}

async fn ask_rankings(app: &App, targets: &[String]) -> Result<(Vec<Ranking>, Vec<String>), Error> {
    let mut rankings = Vec::new();
    let mut unreachable = Vec::new();
    for path in targets {
        let Some(info) = indexer::info_of(path) else {
            continue;
        };
        match load(app, path, info).await {
            Ok(lists) => rankings.extend(lists.into_iter().map(|list| list.ranking)),
            Err(release::FetchError::Fault(error)) => return Err(error),
            Err(_) => unreachable.push(path.clone()),
        }
    }
    unreachable.sort();
    Ok((rankings, unreachable))
}

async fn release_packs(app: &App) -> Result<(HashMap<String, Vec<String>>, Vec<String>), Error> {
    let targets = app
        .db
        .read(move |conn| {
            Ok(indexer::list(conn)?
                .into_iter()
                .filter_map(|indexer| release::release_parent(&indexer))
                .collect::<Vec<_>>())
        })
        .await?;
    let mut by_name = HashMap::<String, Vec<String>>::new();
    let mut unreachable = Vec::new();
    for path in &targets {
        match release::all_packs(app, path).await? {
            Some(releases) => {
                for release in releases {
                    let pack =
                        release.r#type.and_then(|kind| kind.as_known()) == Some(ReleaseType::PACK);
                    let (Some(name), Some(release_path)) =
                        (release.display_name.as_deref(), release.path)
                    else {
                        continue;
                    };
                    if pack {
                        by_name.entry(fold(name)).or_default().push(release_path);
                    }
                }
            }
            None => unreachable.push(path.clone()),
        }
    }
    for paths in by_name.values_mut() {
        paths.sort();
        paths.dedup();
    }
    unreachable.sort();
    Ok((by_name, unreachable))
}

fn link_entry(
    entry: &mut RankingEntry,
    catalog: &mut release::Catalog<'_>,
    packs: &HashMap<String, Vec<String>>,
) -> Result<(), Error> {
    let kind = entry.r#type.and_then(|value| value.as_known());
    match kind {
        Some(EntryType::PACK) => {
            entry.pack = entry
                .display_name
                .as_deref()
                .and_then(|name| catalog.pack_by_name(name, entry.song_count, false));
        }
        Some(EntryType::SONG) => {
            let pack = entry
                .pack_display_name
                .as_deref()
                .and_then(|name| catalog.pack_by_name(name, None, true));
            if let (Some(pack), Some(title)) = (pack.as_deref(), entry.display_name.as_deref()) {
                entry.song = catalog.song_by_name(pack, title, entry.artist.as_deref())?;
            }
        }
        Some(EntryType::CHART) => {
            let hash = entry.unresolved_chart.clone().or_else(|| {
                entry
                    .chart
                    .as_deref()
                    .and_then(|path| path.strip_prefix("charts/"))
                    .map(ToOwned::to_owned)
            });
            if let Some(hash) = hash {
                if let Some(chart) = catalog.chart_by_hash(&hash)? {
                    entry.chart = Some(chart);
                    entry.unresolved_chart = None;
                } else {
                    entry.chart = None;
                    entry.unresolved_chart = Some(hash);
                }
            }
        }
        _ => {}
    }
    let pack_name = match kind {
        Some(EntryType::PACK) => entry.display_name.as_deref(),
        Some(EntryType::SONG | EntryType::CHART) => entry.pack_display_name.as_deref(),
        _ => None,
    };
    entry.releases = pack_name
        .and_then(|name| packs.get(&fold(name)))
        .cloned()
        .unwrap_or_default();
    Ok(())
}

fn decorate_entries(
    conn: &Connection,
    entries: &mut [RankingEntry],
    packs: &HashMap<String, Vec<String>>,
) -> Result<(), Error> {
    let mut catalog = release::Catalog::new(conn)?;
    for entry in entries {
        link_entry(entry, &mut catalog, packs)?;
    }
    Ok(())
}

async fn link_entries(
    app: &App,
    mut entries: Vec<RankingEntry>,
) -> Result<(Vec<RankingEntry>, Vec<String>), Error> {
    let (packs, unreachable) = release_packs(app).await?;
    let entries = app
        .db
        .read(move |conn| {
            decorate_entries(conn, &mut entries, &packs)?;
            Ok(entries)
        })
        .await?;
    Ok((entries, unreachable))
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl RankingService for App {
    async fn get_ranking(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetRankingRequest>,
    ) -> ServiceResult<Ranking> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(ranking_list(self, &path).await?.ranking)
    }

    async fn list_rankings(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListRankingsRequest>,
    ) -> ServiceResult<ListRankingsResponse> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let filter = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let caller = Caller::of(&ctx).clone();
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
            let targets = indexers
                .into_iter()
                .filter(|indexer| indexer.enabled == Some(true))
                .filter_map(|indexer| indexer.path)
                .filter(|path| {
                    indexer::info_of(path).is_some_and(|info| info.rankings_kept.is_some())
                })
                .collect::<Vec<_>>();
            let condition = filter::compile(conn, &RANKING_TABLE, &caller, Some(&filter))?;
            Ok((targets, condition))
        };
        let (targets, condition) = self.db.read(read).await?;
        let (rankings, unreachable) = ask_rankings(self, &targets).await?;
        let read = move |conn: &Connection| {
            let found = list::read(
                conn,
                &rankings,
                &condition,
                &order_by,
                "display_name",
                &RANKING_ORDERS,
                &page,
            )?;
            Ok(ListRankingsResponse {
                results: found.results,
                next_page_token: found.next_token,
                total_size: found.total_size,
                unreachable,
                ..ListRankingsResponse::default()
            })
        };
        Response::ok(self.db.read(read).await?)
    }
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl RankingEntryService for App {
    async fn get_ranking_entry(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetRankingEntryRequest>,
    ) -> ServiceResult<RankingEntry> {
        let path = request.to_owned_message().path.expect("required");
        let ranking_path = entry_ranking(&path).ok_or_else(|| error::not_found(&path))?;
        let list = ranking_list(self, &ranking_path).await?;
        let entry = list
            .entries
            .into_iter()
            .find(|entry| entry.path.as_deref() == Some(path.as_str()))
            .ok_or_else(|| error::not_found(&path))?;
        let (mut entries, _) = link_entries(self, vec![entry]).await?;
        Response::ok(entries.remove(0))
    }

    async fn list_ranking_entries(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListRankingEntriesRequest>,
    ) -> ServiceResult<ListRankingEntriesResponse> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let filter = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let caller = Caller::of(&ctx).clone();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&parent, &filter, &order_by],
        )?;
        let condition = self
            .db
            .read(move |conn| filter::compile(conn, &ENTRY_TABLE, &caller, Some(&filter)))
            .await?;
        let list = ranking_list(self, &parent).await?;
        let (entries, unreachable) = link_entries(self, list.entries).await?;
        let read = move |conn: &Connection| {
            let found = list::read(
                conn,
                &entries,
                &condition,
                &order_by,
                "position",
                &ENTRY_ORDERS,
                &page,
            )?;
            Ok(ListRankingEntriesResponse {
                results: found.results,
                next_page_token: found.next_token,
                total_size: found.total_size,
                unreachable,
                ..ListRankingEntriesResponse::default()
            })
        };
        Response::ok(self.db.read(read).await?)
    }
}
