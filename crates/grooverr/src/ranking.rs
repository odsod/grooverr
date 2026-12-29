//! What sites say is good (ADR-0030).

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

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
use tokio::sync::Mutex as AsyncMutex;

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

const RANKING_TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "json_extract(item.value, '$.displayName')",
            kind: Kind::Text,
        },
        Field {
            name: "entry_type",
            sql: "json_extract(item.value, '$.entryType')",
            kind: Kind::Name(names::<EntryType>),
        },
        Field {
            name: "update_time",
            sql: "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(item.value, '$.updateTime'))",
            kind: Kind::Time,
        },
        Field {
            name: "start_time",
            sql: "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(item.value, '$.startTime'))",
            kind: Kind::Time,
        },
        Field {
            name: "end_time",
            sql: "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(item.value, '$.endTime'))",
            kind: Kind::Time,
        },
    ],
    functions: &[],
    lists: &[],
};

const RANKING_ORDERS: [Order; 2] = [
    (
        "display_name",
        "json_extract(item.value, '$.displayName') COLLATE NOCASE",
    ),
    (
        "update_time",
        "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(item.value, '$.updateTime'))",
    ),
];

const ENTRY_TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "json_extract(item.value, '$.displayName')",
            kind: Kind::Text,
        },
        Field {
            name: "artist",
            sql: "json_extract(item.value, '$.artist')",
            kind: Kind::Text,
        },
        Field {
            name: "pack_display_name",
            sql: "json_extract(item.value, '$.packDisplayName')",
            kind: Kind::Text,
        },
        Field {
            name: "unresolved_chart",
            sql: "json_extract(item.value, '$.unresolvedChart')",
            kind: Kind::Text,
        },
        Field {
            name: "pack",
            sql: "json_extract(item.value, '$.pack')",
            kind: Kind::Path(Some(("pack", "path"))),
        },
        Field {
            name: "song",
            sql: "json_extract(item.value, '$.song')",
            kind: Kind::Path(Some(("song", "path"))),
        },
        Field {
            name: "chart",
            sql: "json_extract(item.value, '$.chart')",
            kind: Kind::Path(Some(("chart", "path"))),
        },
        Field {
            name: "releases",
            sql: "COALESCE(json_extract(item.value, '$.releases'), '[]')",
            kind: Kind::Texts,
        },
        Field {
            name: "releases.size()",
            sql: "json_array_length(COALESCE(json_extract(item.value, '$.releases'), '[]'))",
            kind: Kind::Number,
        },
        Field {
            name: "steps_type",
            sql: "json_extract(item.value, '$.stepsType')",
            kind: Kind::Name(names::<StepsType>),
        },
        Field {
            name: "difficulty",
            sql: "json_extract(item.value, '$.difficulty')",
            kind: Kind::Name(names::<Difficulty>),
        },
        Field {
            name: "position",
            sql: "json_extract(item.value, '$.position')",
            kind: Kind::Number,
        },
        Field {
            name: "score",
            sql: "json_extract(item.value, '$.score')",
            kind: Kind::Number,
        },
        Field {
            name: "play_count",
            sql: "json_extract(item.value, '$.playCount')",
            kind: Kind::Number,
        },
        Field {
            name: "player_count",
            sql: "json_extract(item.value, '$.playerCount')",
            kind: Kind::Number,
        },
        Field {
            name: "song_count",
            sql: "json_extract(item.value, '$.songCount')",
            kind: Kind::Number,
        },
        Field {
            name: "level",
            sql: "json_extract(item.value, '$.level')",
            kind: Kind::Number,
        },
    ],
    functions: &[],
    lists: &[],
};

const ENTRY_ORDERS: [Order; 6] = [
    ("position", "json_extract(item.value, '$.position')"),
    ("score", "json_extract(item.value, '$.score')"),
    ("play_count", "json_extract(item.value, '$.playCount')"),
    ("player_count", "json_extract(item.value, '$.playerCount')"),
    ("level", "json_extract(item.value, '$.level')"),
    (
        "display_name",
        "json_extract(item.value, '$.displayName') COLLATE NOCASE",
    ),
];

struct RankingParts {
    indexer: String,
    info: &'static Info,
}

fn ranking_parts(path: &str) -> Option<RankingParts> {
    let (indexer_path, ranking_id) = path.split_once("/rankings/")?;
    if ranking_id.is_empty() || ranking_id.contains('/') {
        return None;
    }
    let info = indexer::info_of(indexer_path)?;
    Some(RankingParts {
        indexer: indexer_path.to_owned(),
        info,
    })
}

fn entry_parts(path: &str) -> Option<(String, RankingParts)> {
    let (ranking_path, entry_id) = path.split_once("/entries/")?;
    if entry_id.is_empty() || entry_id.contains('/') {
        return None;
    }
    let parts = ranking_parts(ranking_path)?;
    Some((ranking_path.to_owned(), parts))
}

async fn require_enabled(app: &App, indexer_path: &str, missing: &str) -> Result<(), Error> {
    let wanted = indexer_path.to_owned();
    let enabled = app
        .db
        .read(move |conn| {
            let indexer = indexer::get(conn, &wanted)?;
            Ok(indexer.enabled == Some(true))
        })
        .await?;
    if enabled {
        Ok(())
    } else {
        Err(error::not_found(missing))
    }
}

/// Reads all rankings of one site, from its cache or from the site.
async fn load(
    app: &App,
    path: &str,
    info: &Info,
) -> Result<Result<Vec<RankingList>, Error>, Error> {
    let Some(kept) = info.rankings_kept else {
        return Ok(Err(error::not_found(path)));
    };
    let mut cache = app.rankings.sites.lock().await;
    cache.retain(|cached| cached.at.elapsed() < cached.kept);
    if let Some(found) = cache.iter().rev().find(|cached| cached.path == path) {
        return Ok(Ok(found.lists.clone()));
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
            Ok(Ok(lists))
        }
        Some(Err(failure)) => Ok(Err(error::blocked_by_problem(indexer::problem(&failure)))),
        None => {
            let wanted = path.to_owned();
            let problem = app
                .db
                .read(move |conn| {
                    let indexer = indexer::get(conn, &wanted)?;
                    Ok(indexer.problems.into_iter().next())
                })
                .await?;
            Ok(Err(problem.map_or_else(
                || error::not_found(path),
                error::blocked_by_problem,
            )))
        }
    }
}

async fn ask_rankings(app: &App, targets: &[String]) -> Result<(Vec<Ranking>, Vec<String>), Error> {
    let mut rankings = Vec::new();
    let mut unreachable = Vec::new();
    for path in targets {
        let Some(info) = indexer::info_of(path) else {
            continue;
        };
        match load(app, path, info).await? {
            Ok(lists) => rankings.extend(lists.into_iter().map(|list| list.ranking)),
            Err(_) => unreachable.push(path.clone()),
        }
    }
    unreachable.sort();
    Ok((rankings, unreachable))
}

async fn release_packs(
    app: &App,
    targets: &[String],
) -> Result<(HashMap<String, Vec<String>>, Vec<String>), Error> {
    let mut by_name = HashMap::<String, Vec<String>>::new();
    let mut unreachable = Vec::new();
    for path in targets {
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
) {
    let kind = entry.r#type.and_then(|value| value.as_known());
    if kind == Some(EntryType::PACK) {
        entry.pack = entry
            .display_name
            .as_deref()
            .and_then(|name| catalog.pack_by_name(name, entry.song_count, false));
    }
    // The links to songs and charts come with their readers.
    let pack_name = match kind {
        Some(EntryType::PACK) => entry.display_name.as_deref(),
        Some(EntryType::SONG | EntryType::CHART) => entry.pack_display_name.as_deref(),
        _ => None,
    };
    entry.releases = pack_name
        .and_then(|name| packs.get(&fold(name)))
        .cloned()
        .unwrap_or_default();
}

fn decorate_entries(
    conn: &Connection,
    entries: &mut [RankingEntry],
    packs: &HashMap<String, Vec<String>>,
) -> Result<(), Error> {
    let mut catalog = release::Catalog::new(conn)?;
    for entry in entries {
        link_entry(entry, &mut catalog, packs);
    }
    Ok(())
}

async fn release_targets(app: &App) -> Result<Vec<String>, Error> {
    app.db
        .read(move |conn| {
            Ok(indexer::list(conn)?
                .into_iter()
                .filter_map(|indexer| release::release_parent(&indexer))
                .collect())
        })
        .await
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
        let parts = ranking_parts(&path).ok_or_else(|| error::not_found(&path))?;
        if parts.info.rankings_kept.is_none() {
            return Err(error::not_found(&path).into());
        }
        require_enabled(self, &parts.indexer, &path).await?;
        let lists = load(self, &parts.indexer, parts.info).await??;
        let ranking = lists
            .into_iter()
            .find(|list| list.ranking.path.as_deref() == Some(path.as_str()))
            .map(|list| list.ranking)
            .ok_or_else(|| error::not_found(&path))?;
        Response::ok(ranking)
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
        let (ranking_path, parts) = entry_parts(&path).ok_or_else(|| error::not_found(&path))?;
        if parts.info.rankings_kept.is_none() {
            return Err(error::not_found(&path).into());
        }
        require_enabled(self, &parts.indexer, &path).await?;
        let lists = load(self, &parts.indexer, parts.info).await??;
        let list = lists
            .into_iter()
            .find(|list| list.ranking.path.as_deref() == Some(ranking_path.as_str()))
            .ok_or_else(|| error::not_found(&path))?;
        let mut entry = list
            .entries
            .into_iter()
            .find(|entry| entry.path.as_deref() == Some(path.as_str()))
            .ok_or_else(|| error::not_found(&path))?;
        let targets = release_targets(self).await?;
        let (packs, _) = release_packs(self, &targets).await?;
        let read = move |conn: &Connection| {
            decorate_entries(conn, std::slice::from_mut(&mut entry), &packs)?;
            Ok(entry)
        };
        Response::ok(self.db.read(read).await?)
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
        let parts = ranking_parts(&parent).ok_or_else(|| error::not_found(&parent))?;
        let read = move |conn: &Connection| {
            let condition = filter::compile(conn, &ENTRY_TABLE, &caller, Some(&filter))?;
            let targets = indexer::list(conn)?
                .into_iter()
                .filter_map(|indexer| release::release_parent(&indexer))
                .collect::<Vec<_>>();
            Ok((condition, targets))
        };
        let (condition, targets) = self.db.read(read).await?;
        if parts.info.rankings_kept.is_none() {
            return Err(error::not_found(&parent).into());
        }
        require_enabled(self, &parts.indexer, &parent).await?;
        let lists = load(self, &parts.indexer, parts.info).await??;
        let list = lists
            .into_iter()
            .find(|list| list.ranking.path.as_deref() == Some(parent.as_str()))
            .ok_or_else(|| error::not_found(&parent))?;
        let mut entries = list.entries;
        let (packs, unreachable) = release_packs(self, &targets).await?;
        let read = move |conn: &Connection| {
            decorate_entries(conn, &mut entries, &packs)?;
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
