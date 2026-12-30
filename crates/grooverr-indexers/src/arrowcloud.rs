//! `ArrowCloud`. Its pack ranking comes from the same API as DeadSync.

use std::{cmp::Reverse, collections::HashMap};

use buffa_types::google::protobuf::Timestamp;
use grooverr_proto::v1::{
    Ranking, RankingEntry, StepsType, publication::Level, ranking_entry::Type,
};
use serde::Deserialize;

use crate::{Client, Failure, RankingList, number, parse_json, timestamp};

pub(crate) const ID: &str = "arrowcloud";
const SITE: &str = "https://arrowcloud.dance/";
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_PAGES: usize = 20;
const POPULAR: &str = "popular-packs";
const WEEK: &str = "popular-packs-week";

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    data: Vec<Entry>,
    #[serde(default)]
    meta: Meta,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Meta {
    #[serde(default)]
    has_next_page: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: u64,
    name: String,
    #[serde(default)]
    simfile_count: Option<i32>,
    popularity: f64,
    #[serde(default)]
    popularity_updated_at: Option<String>,
    #[serde(default)]
    popularity_trend: Option<Trend>,
    #[serde(default)]
    difficulty: Option<Difficulty>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Difficulty {
    #[serde(default)]
    steps_type: String,
    #[serde(default)]
    bars: Vec<Bar>,
}

#[derive(Deserialize)]
struct Bar {
    #[serde(default)]
    meter: Option<i32>,
    #[serde(default)]
    total: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trend {
    #[serde(default)]
    bucket_days: Option<i32>,
    #[serde(default)]
    plays: Vec<u64>,
    #[serde(default)]
    players: Vec<u64>,
}

pub(crate) async fn test(client: &Client, base: &str, cookie: Option<&str>) -> Result<(), Failure> {
    let path = "/packs?page=1&limit=1&orderBy=popularity&orderDirection=desc";
    let text = client.get_text(base, path, cookie, MAX_BODY_BYTES).await?;
    let response: Response = parse_json(&text, "ArrowCloud")?;
    if response.data.is_empty() {
        return Err(Failure::Changed(
            "ArrowCloud has no packs in its ranking.".to_owned(),
        ));
    }
    Ok(())
}

pub(crate) async fn rankings(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<RankingList>, Failure> {
    let packs = fetch_packs(client, base, cookie).await?;
    let update_time = newest_update(&packs);
    let popular = packs
        .iter()
        .enumerate()
        .map(|(index, pack)| entry(pack, POPULAR, index + 1, Some(pack.popularity), None))
        .collect::<Vec<_>>();
    let mut played = packs
        .iter()
        .filter_map(|pack| {
            let trend = pack.popularity_trend.as_ref()?;
            // The numbers go from oldest to newest.
            let plays = trend.plays.last().copied().unwrap_or(0);
            let players = trend.players.last().copied().unwrap_or(0);
            (plays > 0).then_some((pack, plays, players))
        })
        .collect::<Vec<_>>();
    played.sort_by_key(|pack| Reverse(pack.1));
    let week = played
        .iter()
        .enumerate()
        .map(|(index, (pack, plays, players))| {
            entry(
                pack,
                WEEK,
                index + 1,
                None,
                Some((number(*plays), number(*players))),
            )
        })
        .collect::<Vec<_>>();
    let levels = packs
        .iter()
        .zip(&popular)
        .filter_map(|(pack, entry)| {
            let levels = levels_of(pack);
            let path = entry.path.clone()?;
            (!levels.is_empty()).then_some((path, levels))
        })
        .collect::<HashMap<_, _>>();
    let popular = RankingList {
        ranking: ranking(
            POPULAR,
            "Popular packs",
            "Packs in the order of the ArrowCloud popularity ranking, the most popular first. The score is the popularity of the pack.",
            update_time.clone(),
            popular.len(),
        ),
        entries: popular,
        levels,
    };
    let week = RankingList {
        ranking: Ranking {
            period_days: Some(7),
            ..ranking(
                WEEK,
                "Popular packs this week",
                "Packs played in the last 7 days, the most played first. The play count and the player count are for those 7 days.",
                update_time,
                week.len(),
            )
        },
        entries: week,
        levels: HashMap::new(),
    };
    Ok(vec![popular, week])
}

async fn fetch_packs(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<Entry>, Failure> {
    let mut packs = Vec::new();
    for page in 1..=MAX_PAGES {
        let path = format!("/packs?page={page}&limit=100&orderBy=popularity&orderDirection=desc");
        let text = client.get_text(base, &path, cookie, MAX_BODY_BYTES).await?;
        let response: Response = parse_json(&text, "ArrowCloud")?;
        let count = response.data.len();
        packs.extend(response.data);
        if count == 0 || !response.meta.has_next_page {
            break;
        }
    }
    if packs.is_empty() {
        return Err(Failure::Changed(
            "ArrowCloud has no packs in its ranking.".to_owned(),
        ));
    }
    Ok(packs)
}

fn newest_update(packs: &[Entry]) -> Option<Timestamp> {
    let newest = packs
        .iter()
        .filter_map(|pack| pack.popularity_updated_at.as_deref())
        .filter_map(|text| text.parse::<jiff::Timestamp>().ok())
        .max()?;
    timestamp(newest)
}

fn ranking(
    id: &str,
    display_name: &str,
    description: &str,
    update_time: Option<Timestamp>,
    entries: usize,
) -> Ranking {
    Ranking {
        path: Some(format!("indexers/{ID}/rankings/{id}")),
        update_time: update_time.into(),
        display_name: Some(display_name.to_owned()),
        description: Some(description.to_owned()),
        entry_type: Some(Type::PACK.into()),
        entry_count: Some(number(entries)),
        page_url: Some(SITE.to_owned()),
        ..Ranking::default()
    }
}

fn entry(
    pack: &Entry,
    ranking: &str,
    position: usize,
    score: Option<f64>,
    counts: Option<(i32, i32)>,
) -> RankingEntry {
    let (weekly_play_counts, weekly_player_counts) = match pack.popularity_trend.as_ref() {
        Some(Trend {
            bucket_days: Some(7),
            plays,
            players,
        }) => (
            plays.iter().map(|&count| number(count)).collect(),
            players.iter().map(|&count| number(count)).collect(),
        ),
        _ => (Vec::new(), Vec::new()),
    };
    RankingEntry {
        path: Some(format!(
            "indexers/{ID}/rankings/{ranking}/entries/{}",
            pack.id
        )),
        display_name: Some(pack.name.clone()),
        r#type: Some(Type::PACK.into()),
        position: Some(number(position)),
        score,
        play_count: counts.map(|(plays, _)| plays),
        player_count: counts.map(|(_, players)| players),
        song_count: pack.simfile_count.filter(|count| *count >= 0),
        weekly_play_counts,
        weekly_player_counts,
        ..RankingEntry::default()
    }
}

fn levels_of(pack: &Entry) -> Vec<Level> {
    let Some(difficulty) = pack.difficulty.as_ref() else {
        return Vec::new();
    };
    let steps_type = grooverr_core::steps_type::from_simfile(&difficulty.steps_type);
    if steps_type == StepsType::STEPS_TYPE_UNKNOWN {
        return Vec::new();
    }
    difficulty
        .bars
        .iter()
        .filter_map(|bar| {
            let meter = bar.meter.filter(|meter| *meter >= 0)?;
            (bar.total > 0).then(|| Level {
                steps_type: Some(steps_type.into()),
                level: Some(meter),
                chart_count: Some(bar.total),
                ..Level::default()
            })
        })
        .collect()
}
