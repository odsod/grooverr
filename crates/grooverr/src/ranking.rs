//! What sites say is good (ADR-0030).

use std::collections::HashMap;

use buffa_types::google::protobuf::Timestamp;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::text::fold;
use grooverr_indexers::{Info, Packs, RankingList};
use grooverr_proto::v1::{
    GetRankingEntryRequest, GetRankingRequest, ListRankingEntriesRequest,
    ListRankingEntriesResponse, ListRankingsRequest, ListRankingsResponse, Ranking, RankingEntry,
    RankingEntryService, RankingService, indexer::State as IndexerState,
    ranking_entry::Type as EntryType, release::Type as ReleaseType,
};
use rusqlite::Connection;

use crate::{
    app::App,
    indexer::{
        self,
        answer::{self, Answer},
    },
    release,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table, names},
        list,
        page::Page,
    },
    step_artist,
};

macro_rules! json_field {
    ($name:literal, $path:literal, $kind:expr) => {
        Field {
            name: $name,
            sql: concat!("json_extract(value, '$.", $path, "')"),
            kind: $kind,
        }
    };
}

const RANKING_TABLE: Table = Table {
    fields: &[
        json_field!("display_name", "displayName", Kind::Text),
        json_field!("entry_type", "entryType", Kind::Name(names::<EntryType>)),
        json_field!("period_days", "periodDays", Kind::Number),
        Field {
            name: "update_time",
            sql: "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(value, '$.updateTime'))",
            kind: Kind::Time,
        },
    ],
    functions: &[],
    lists: &[],
};

const RANKING_ORDERS: &[Order] = &[
    (
        "display_name",
        "json_extract(value, '$.displayName') COLLATE NOCASE",
    ),
    (
        "update_time",
        "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(value, '$.updateTime'))",
    ),
];

const ENTRY_TABLE: Table = Table {
    fields: &[
        json_field!("display_name", "displayName", Kind::Text),
        json_field!("artist", "artist", Kind::Text),
        json_field!("pack_display_name", "packDisplayName", Kind::Text),
        json_field!("pack", "pack", Kind::Path(Some(("pack", "path")))),
        json_field!("song", "song", Kind::Path(Some(("song", "path")))),
        json_field!(
            "step_artist",
            "stepArtist",
            Kind::Path(Some(("step_artist", "path")))
        ),
        Field {
            name: "releases",
            sql: "COALESCE(json_extract(value, '$.releases'), '[]')",
            kind: Kind::Texts,
        },
        json_field!("position", "position", Kind::Number),
        json_field!("score", "score", Kind::Number),
        json_field!("play_count", "playCount", Kind::Number),
        json_field!("player_count", "playerCount", Kind::Number),
        json_field!("song_count", "songCount", Kind::Number),
        Field {
            name: "weekly_play_counts.size()",
            sql: "json_array_length(COALESCE(json_extract(value, '$.weeklyPlayCounts'), '[]'))",
            kind: Kind::Number,
        },
        Field {
            name: "weekly_player_counts.size()",
            sql: "json_array_length(COALESCE(json_extract(value, '$.weeklyPlayerCounts'), '[]'))",
            kind: Kind::Number,
        },
    ],
    functions: &[],
    lists: &[],
};

const ENTRY_ORDERS: &[Order] = &[
    ("position", "json_extract(value, '$.position')"),
    ("score", "json_extract(value, '$.score')"),
    ("play_count", "json_extract(value, '$.playCount')"),
    ("player_count", "json_extract(value, '$.playerCount')"),
    (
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

/// Reads all rankings of one site, saved or from the site.
pub(crate) async fn load(
    app: &App,
    path: &str,
    info: &Info,
) -> Result<Answer<Vec<RankingList>>, indexer::FetchError> {
    if !info.has_rankings {
        return Err(indexer::FetchError::NotFound);
    }
    answer::get(app, path, "rankings", async |info, cookie| {
        let mut lists = app.indexers.rankings(info.id, cookie.as_deref()).await?;
        let now = Timestamp::now();
        for list in &mut lists {
            list.ranking.read_time = now.clone().into();
        }
        Ok(lists)
    })
    .await
}

/// One ranking of one site, saved or from the site.
async fn ranking_list(app: &App, path: &str) -> Result<Answer<RankingList>, Error> {
    let (info, indexer_path) = ranking_parts(path).ok_or_else(|| error::not_found(path))?;
    if !enabled(app, &indexer_path).await? {
        return Err(error::not_found(path));
    }
    let Answer { value, old, .. } = load(app, &indexer_path, info)
        .await
        .map_err(|failure| failure.into_error(path))?;
    let value = value
        .into_iter()
        .find(|list| list.ranking.path.as_deref() == Some(path))
        .ok_or_else(|| error::not_found(path))?;
    Ok(Answer {
        value,
        old,
        fresh: false,
    })
}

async fn ask_rankings(app: &App, targets: &[String]) -> Result<(Vec<Ranking>, Vec<String>), Error> {
    let mut rankings = Vec::new();
    let mut unreachable = Vec::new();
    for path in targets {
        let Some(info) = indexer::info_of(path) else {
            continue;
        };
        match load(app, path, info).await {
            Ok(answer) => {
                rankings.extend(answer.value.into_iter().map(|list| list.ranking));
                if answer.old {
                    unreachable.push(path.clone());
                }
            }
            Err(indexer::FetchError::Fault(error)) => return Err(error),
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
                .filter(|indexer| {
                    indexer.state.and_then(|state| state.as_known()) == Some(IndexerState::ACTIVE)
                })
                .filter_map(|indexer| release::release_parent(&indexer))
                .filter(|path| indexer::info_of(path).is_some_and(|info| info.packs == Packs::All))
                .collect::<Vec<_>>())
        })
        .await?;
    let (releases, unreachable) = release::all_packs(app, &targets).await?;
    let mut by_name = HashMap::<String, Vec<String>>::new();
    for release in releases {
        let pack = release.r#type.and_then(|kind| kind.as_known()) == Some(ReleaseType::PACK);
        let (Some(name), Some(path)) = (release.display_name.as_deref(), release.path) else {
            continue;
        };
        if pack {
            let paths = by_name.entry(fold(name)).or_default();
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    Ok((by_name, unreachable))
}

fn link_entry(
    entry: &mut RankingEntry,
    library: &mut release::Library<'_>,
    packs: &HashMap<String, Vec<String>>,
) -> Result<(), Error> {
    let kind = entry.r#type.and_then(|value| value.as_known());
    match kind {
        Some(EntryType::PACK) => {
            entry.pack = entry
                .display_name
                .as_deref()
                .and_then(|name| library.pack_by_name(name, entry.song_count, false));
        }
        Some(EntryType::SONG) => {
            let pack = entry
                .pack_display_name
                .as_deref()
                .and_then(|name| library.pack_by_name(name, None, true));
            if let (Some(pack), Some(title)) = (pack.as_deref(), entry.display_name.as_deref()) {
                entry.song = library.song_by_name(pack, title, entry.artist.as_deref())?;
            }
        }
        _ => {}
    }
    if entry.releases.is_empty() {
        let pack_name = match kind {
            Some(EntryType::PACK) => entry.display_name.as_deref(),
            Some(EntryType::SONG) => entry.pack_display_name.as_deref(),
            _ => None,
        };
        entry.releases = pack_name
            .and_then(|name| packs.get(&fold(name)))
            .cloned()
            .unwrap_or_default();
    }
    Ok(())
}

fn decorate_entries(
    conn: &Connection,
    entries: &mut [RankingEntry],
    packs: &HashMap<String, Vec<String>>,
) -> Result<(), Error> {
    let mut library = release::Library::new(conn)?;
    for entry in entries {
        if entry.r#type.and_then(|kind| kind.as_known()) == Some(EntryType::STEP_ARTIST) {
            entry.step_artist = match entry.display_name.as_deref() {
                Some(name) => step_artist::path_for_name(conn, name)?,
                None => None,
            };
            continue;
        }
        link_entry(entry, &mut library, packs)?;
    }
    Ok(())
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
        Response::ok(ranking_list(self, &path).await?.value.ranking)
    }

    async fn list_rankings(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListRankingsRequest>,
    ) -> ServiceResult<ListRankingsResponse> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let filter = request.filter.unwrap_or_default();
        let order_by = request
            .order_by
            .filter(|order| !order.trim().is_empty())
            .unwrap_or_else(|| "display_name".to_owned());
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
                .filter(|path| indexer::info_of(path).is_some_and(|info| info.has_rankings))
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
                RANKING_ORDERS,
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
        let list = ranking_list(self, &ranking_path).await?.value;
        let mut entry = list
            .entries
            .into_iter()
            .find(|entry| entry.path.as_deref() == Some(path.as_str()))
            .ok_or_else(|| error::not_found(&path))?;
        let packs = if entry.releases.is_empty()
            && list.ranking.entry_type.and_then(|kind| kind.as_known())
                != Some(EntryType::STEP_ARTIST)
        {
            release_packs(self).await?.0
        } else {
            HashMap::new()
        };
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
        let condition = self
            .db
            .read(move |conn| filter::compile(conn, &ENTRY_TABLE, &caller, Some(&filter)))
            .await?;
        let Answer {
            value: list, old, ..
        } = ranking_list(self, &parent).await?;
        let step_artist = list.ranking.entry_type.and_then(|kind| kind.as_known())
            == Some(EntryType::STEP_ARTIST);
        let mut entries = list.entries;
        let needs_packs = !step_artist && entries.iter().any(|entry| entry.releases.is_empty());
        let (packs, mut unreachable) = if needs_packs {
            release_packs(self).await?
        } else {
            (HashMap::new(), Vec::new())
        };
        if old && let Some((_, indexer_path)) = ranking_parts(&parent) {
            unreachable.push(indexer_path);
        }
        unreachable.sort();
        unreachable.dedup();
        let read = move |conn: &Connection| {
            decorate_entries(conn, &mut entries, &packs)?;
            let found = list::read(conn, &entries, &condition, &order_by, ENTRY_ORDERS, &page)?;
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
