//! `ArrowCloud`. Its pack ranking comes from the same API as DeadSync.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    time::SystemTime,
};

use buffa_types::google::protobuf::Timestamp;
use grooverr_proto::v1::{
    Difficulty as DifficultySlot, LevelCount, Publication, Ranking, RankingEntry, StepsType,
    ranking_entry::Type,
};
use serde::{Deserialize, Serialize};

use async_trait::async_trait;

use crate::{
    Failure, Http, Indexer, Info, PackList, Provides, RankingList, SitePack, Want, number,
    parse_json, timestamp,
};

pub(crate) const ID: &str = "arrowcloud";
const SITE: &str = "https://arrowcloud.dance/";
const BASE: &str = "https://api.arrowcloud.dance/";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "ArrowCloud",
    site_url: SITE,
    base_url: BASE,
    provides: &[
        Provides::RANKINGS,
        Provides::LEVELS,
        Provides::PLAYS,
        Provides::CHARTS,
    ],
};

pub(crate) struct ArrowCloud(Http);

pub(crate) fn new(http: Http) -> Box<dyn Indexer> {
    Box::new(ArrowCloud(http))
}

#[async_trait]
impl Indexer for ArrowCloud {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        let http = &self.0;
        let path = "/packs?page=1&limit=1&orderBy=popularity&orderDirection=desc";
        let text = http.get_text(path, MAX_BODY_BYTES).await?;
        let response: Response = parse_json(&text, "ArrowCloud")?;
        if response.data.is_empty() {
            return Err(Failure::Changed(
                "ArrowCloud has no packs in its ranking.".to_owned(),
            ));
        }
        Ok(())
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        if want != Want::AllPacks {
            return Err(Failure::NotFound);
        }
        let packs = fetch_packs(&self.0).await?;
        Ok(PackList {
            packs: packs.iter().map(site_pack).collect(),
            ..PackList::default()
        })
    }

    async fn rankings(&self) -> Result<Vec<RankingList>, Failure> {
        let http = &self.0;
        let packs = fetch_packs(http).await?;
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
        let pack_updates = packs
            .iter()
            .filter_map(|pack| {
                let updated_at = pack.updated_at.as_deref()?;
                (!updated_at.is_empty()).then(|| (pack.id.to_string(), updated_at.to_owned()))
            })
            .collect::<HashMap<_, _>>();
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
            pack_updates,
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
            pack_updates: HashMap::new(),
        };
        Ok(vec![popular, week])
    }

    async fn charts(&self, pack_id: &str) -> Result<Vec<ChartSong>, Failure> {
        let http = &self.0;
        let mut seen = HashSet::new();
        let mut songs = Vec::new();
        for page in 1..=HASHES_MAX_PAGES {
            let path = format!("/simfiles?packId={pack_id}&page={page}&limit=100");
            let text = http.get_text(&path, MAX_BODY_BYTES).await?;
            let answer: Simfiles = parse_json(&text, "ArrowCloud")?;
            let count = answer.data.len();
            for simfile in answer.data {
                let charts = simfile
                    .charts
                    .into_iter()
                    .filter_map(|chart| {
                        let hash = chart.hash.trim();
                        if hash.is_empty() || !seen.insert(hash.to_owned()) {
                            return None;
                        }
                        let steps_type = grooverr_core::steps_type::from_simfile(&chart.steps_type);
                        let steps_type =
                            (steps_type != StepsType::STEPS_TYPE_UNKNOWN).then_some(steps_type);
                        Some(Chart {
                            hash: hash.to_owned(),
                            steps_type,
                            difficulty: difficulty_of(&chart.difficulty),
                            level: chart.meter.filter(|meter| *meter >= 0),
                        })
                    })
                    .collect::<Vec<_>>();
                if charts.is_empty() {
                    continue;
                }
                songs.push(ChartSong {
                    title: simfile.title.unwrap_or_default().trim().to_owned(),
                    artist: simfile
                        .artist
                        .map(|artist| artist.trim().to_owned())
                        .filter(|artist| !artist.is_empty()),
                    charts,
                });
            }
            if count == 0 || !answer.meta.has_next_page {
                break;
            }
        }
        Ok(songs)
    }

    async fn plays(
        &self,
        pack_id: &str,
        since: Timestamp,
        expected: i32,
    ) -> Result<Plays, Failure> {
        let http = &self.0;
        let since_time = jiff_time(&since).ok_or_else(unreadable_plays)?;
        let mut counts = HashMap::<String, Counts>::new();
        let mut players = HashSet::<(String, String)>::new();
        let mut total = 0_usize;
        let mut oldest: Option<Timestamp> = None;
        // Each play is some kB, so a page for all plays of a quiet pack would mostly be older ones.
        let limit = expected.saturating_add(expected / 4).clamp(10, PLAYS_PAGE);
        for page in 1..=PLAYS_MAX_PAGES {
            let path = format!("/pack/{pack_id}/recent-plays?page={page}&limit={limit}");
            let text = http.get_text(&path, MAX_BODY_BYTES).await?;
            let RecentPlays { data, meta } = parse_recent_plays(&text)?;
            if data.is_empty() {
                break;
            }
            let mut stop = false;
            for play in data {
                if total >= PLAYS_MAX {
                    stop = true;
                    break;
                }
                let created = play
                    .created_at
                    .parse::<jiff::Timestamp>()
                    .map_err(|_error| unreadable_plays())?;
                if created < since_time {
                    stop = true;
                    break;
                }
                let created_time = timestamp(created).ok_or_else(unreadable_plays)?;
                oldest = Some(match oldest {
                    Some(ref old)
                        if (old.seconds, old.nanos)
                            <= (created_time.seconds, created_time.nanos) =>
                    {
                        old.clone()
                    }
                    _ => created_time,
                });
                let hash = play.chart.hash;
                let level = play.chart.meter.filter(|meter| *meter >= 0);
                let entry = counts.entry(hash.clone()).or_insert_with(|| Counts {
                    title: play.chart.title.clone().unwrap_or_default(),
                    level,
                    plays: 0,
                });
                if entry.title.is_empty()
                    && let Some(title) = play.chart.title
                {
                    entry.title = title;
                }
                if entry.level.is_none() {
                    entry.level = level;
                }
                entry.plays += 1;
                players.insert((hash, play.user.id));
                total += 1;
            }
            if stop || total >= PLAYS_MAX || !meta.has_next_page {
                break;
            }
        }
        let mut player_counts = HashMap::<String, i32>::new();
        for (hash, _) in &players {
            *player_counts.entry(hash.clone()).or_default() += 1;
        }
        let mut charts = counts
            .into_iter()
            .map(|(hash, counts)| PlayCount {
                title: counts.title,
                level: counts.level,
                play_count: counts.plays,
                player_count: player_counts.get(&hash).copied().unwrap_or(0),
                hash,
            })
            .collect::<Vec<_>>();
        charts.sort_by(|a, b| {
            b.play_count
                .cmp(&a.play_count)
                .then_with(|| a.title.cmp(&b.title))
                .then_with(|| a.hash.cmp(&b.hash))
        });
        let start_time = if total >= PLAYS_MAX {
            oldest.unwrap_or_else(|| since.clone())
        } else {
            since
        };
        Ok(Plays {
            start_time: Some(start_time),
            end_time: Some(Timestamp::now()),
            charts,
        })
    }
}

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_PAGES: usize = 20;
const HASHES_MAX_PAGES: usize = 100;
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
struct Simfiles {
    #[serde(default)]
    data: Vec<Simfile>,
    #[serde(default)]
    meta: Meta,
}

#[derive(Deserialize)]
struct Simfile {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    charts: Vec<SimfileChart>,
}

#[derive(Deserialize)]
struct SimfileChart {
    hash: String,
    #[serde(default, rename = "stepsType")]
    steps_type: String,
    #[serde(default)]
    difficulty: String,
    #[serde(default)]
    meter: Option<i32>,
}

/// The songs and charts of one pack, as an answer of `charts:<id>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackCharts {
    /// The date that the pack had when its songs were read.
    pub updated_at: String,
    /// Its songs, with each chart hash once.
    pub songs: Vec<ChartSong>,
}

/// A song of a pack with its charts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartSong {
    /// Its title.
    pub title: String,
    /// Its artist. Not set if the site does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    /// Its charts.
    pub charts: Vec<Chart>,
}

/// One chart of a song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chart {
    /// Its hash.
    pub hash: String,
    /// Its steps type. Not set if the site does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps_type: Option<StepsType>,
    /// Its difficulty. Not set if the site does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<DifficultySlot>,
    /// Its level. Not set if the site does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: u64,
    name: String,
    #[serde(default)]
    simfile_count: Option<i32>,
    #[serde(default)]
    updated_at: Option<String>,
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

async fn fetch_packs(http: &Http) -> Result<Vec<Entry>, Failure> {
    let mut packs = Vec::new();
    for page in 1..=MAX_PAGES {
        let path = format!("/packs?page={page}&limit=100&orderBy=popularity&orderDirection=desc");
        let text = http.get_text(&path, MAX_BODY_BYTES).await?;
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

fn site_pack(pack: &Entry) -> SitePack {
    let weeks = |counts: &[u64]| {
        counts
            .iter()
            .map(|&count| number(count))
            .collect::<Vec<_>>()
    };
    let (plays, players) = match pack.popularity_trend.as_ref() {
        // The numbers go from oldest to newest.
        Some(trend) if trend.bucket_days == Some(7) => (weeks(&trend.plays), weeks(&trend.players)),
        _ => (Vec::new(), Vec::new()),
    };
    SitePack {
        id: pack.id.to_string(),
        updated_at: pack.updated_at.clone().filter(|time| !time.is_empty()),
        publication: Publication {
            display_name: Some(pack.name.clone()),
            song_count: pack.simfile_count.filter(|count| *count >= 0),
            levels: levels_of(pack),
            arrowcloud_popularity: Some(pack.popularity),
            arrowcloud_weekly_play_count: plays.last().copied(),
            arrowcloud_weekly_player_count: players.last().copied(),
            arrowcloud_weekly_play_counts: plays,
            arrowcloud_weekly_player_counts: players,
            ..Publication::default()
        },
    }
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

/// The counts of the recent plays of one pack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plays {
    /// Since when it counts.
    pub start_time: Option<Timestamp>,
    /// Until when it counts: when Grooverr asked the site.
    pub end_time: Option<Timestamp>,
    /// The charts that were played, the most played first.
    pub charts: Vec<PlayCount>,
}

/// The counts of the plays of one chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayCount {
    /// The hash of the chart.
    pub hash: String,
    /// The title of the song.
    pub title: String,
    /// The level. Not set if the site does not say.
    pub level: Option<i32>,
    /// How many plays.
    pub play_count: i32,
    /// How many people played it.
    pub player_count: i32,
}

const PLAYS_PAGE: i32 = 100;
const PLAYS_MAX: usize = 10_000;
const PLAYS_MAX_PAGES: usize = 1000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecentPlays {
    #[serde(default)]
    data: Vec<Play>,
    #[serde(default)]
    meta: PlaysMeta,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PlaysMeta {
    #[serde(default)]
    has_next_page: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Play {
    chart: PlayChart,
    user: PlayUser,
    created_at: String,
}

#[derive(Deserialize)]
struct PlayChart {
    hash: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    meter: Option<i32>,
}

#[derive(Deserialize)]
struct PlayUser {
    #[serde(deserialize_with = "player_id")]
    id: String,
}

/// Reads a player ID as text, without ever putting it in an error.
fn player_id<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    struct Id;
    impl serde::de::Visitor<'_> for Id {
        type Value = String;
        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a player ID")
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<String, E> {
            Ok(v.to_owned())
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<String, E> {
            Ok(v.to_string())
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<String, E> {
            Ok(v.to_string())
        }
    }
    deserializer.deserialize_any(Id)
}

fn unreadable_plays() -> Failure {
    Failure::Changed("The answer of ArrowCloud cannot be read.".to_owned())
}

fn parse_recent_plays(text: &str) -> Result<RecentPlays, Failure> {
    // Never put the error text in the failure: it can contain a value from the answer.
    serde_json::from_str(text).map_err(|_error| unreadable_plays())
}

fn jiff_time(time: &Timestamp) -> Option<jiff::Timestamp> {
    let system = SystemTime::try_from(time.clone()).ok()?;
    jiff::Timestamp::try_from(system).ok()
}

struct Counts {
    title: String,
    level: Option<i32>,
    plays: i32,
}

fn levels_of(pack: &Entry) -> Vec<LevelCount> {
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
            (bar.total > 0).then(|| LevelCount {
                steps_type: Some(steps_type.into()),
                level: Some(meter),
                chart_count: Some(bar.total),
                ..LevelCount::default()
            })
        })
        .collect()
}

fn difficulty_of(value: &str) -> Option<DifficultySlot> {
    match value.trim().to_ascii_lowercase().as_str() {
        "beginner" | "novice" => Some(DifficultySlot::BEGINNER),
        "easy" | "basic" | "light" => Some(DifficultySlot::EASY),
        "medium" | "difficult" | "standard" | "another" | "trick" => Some(DifficultySlot::MEDIUM),
        "hard" | "heavy" | "maniac" | "ssr" => Some(DifficultySlot::HARD),
        "challenge" | "expert" | "oni" | "smaniac" => Some(DifficultySlot::CHALLENGE),
        "edit" => Some(DifficultySlot::EDIT),
        _ => None,
    }
}
