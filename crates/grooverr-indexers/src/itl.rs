//! `ITL Online 2025`. The charts of the event and their points.

use grooverr_proto::v1::{Difficulty, Ranking, RankingEntry, StepsType, ranking_entry::Type};
use serde::Deserialize;

use crate::{Client, Failure, RankingList, number, parse_json, timestamp};

pub(crate) const ID: &str = "itl-online-2025";
const SITE: &str = "https://itl2025.groovestats.com/";
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const CHARTS: &str = "charts";

#[derive(Deserialize)]
struct Response {
    success: bool,
    #[serde(default)]
    message: String,
    data: Vec<ChartRow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChartRow {
    last_updated: String,
    hash: String,
    playstyle: i32,
    points: f64,
    title: String,
    #[serde(default)]
    title_romaji: String,
    artist: String,
    pack: String,
    difficulty: String,
    meter: i32,
}

pub(crate) async fn test(client: &Client, base: &str, cookie: Option<&str>) -> Result<(), Failure> {
    let _ = fetch(client, base, cookie).await?;
    Ok(())
}

pub(crate) async fn rankings(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<RankingList>, Failure> {
    let mut rows = fetch(client, base, cookie).await?;
    rows.sort_by(|a, b| b.points.total_cmp(&a.points));
    let newest = rows
        .iter()
        .filter_map(|row| row.last_updated.parse::<jiff::Timestamp>().ok())
        .max();
    let update_time = newest.and_then(timestamp);
    let entries = rows
        .iter()
        .enumerate()
        .map(|(index, row)| entry(row, index + 1))
        .collect::<Vec<_>>();
    let ranking = Ranking {
        path: Some(format!("indexers/{ID}/rankings/{CHARTS}")),
        update_time: update_time.into(),
        display_name: Some("ITL Online 2025 charts".to_owned()),
        description: Some(
            "Charts in the event ITL Online 2025, the most points first. The score is the points of the chart."
                .to_owned(),
        ),
        entry_type: Some(Type::CHART.into()),
        entry_count: Some(number(entries.len())),
        page_url: Some(SITE.to_owned()),
        ..Ranking::default()
    };
    Ok(vec![RankingList { ranking, entries }])
}

async fn fetch(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<ChartRow>, Failure> {
    let text = client
        .get_text(base, "/api/chart/list", cookie, MAX_BODY_BYTES)
        .await?;
    let response: Response = parse_json(&text, "ITL Online 2025")?;
    if !response.success {
        return Err(Failure::Changed(format!(
            "ITL Online 2025 answered with an error: {}.",
            response.message
        )));
    }
    Ok(response.data)
}

fn entry(row: &ChartRow, position: usize) -> RankingEntry {
    let title = if row.title.is_empty() {
        &row.title_romaji
    } else {
        &row.title
    };
    RankingEntry {
        path: Some(format!(
            "indexers/{ID}/rankings/{CHARTS}/entries/{}",
            row.hash
        )),
        display_name: (!title.is_empty()).then(|| title.clone()),
        r#type: Some(Type::CHART.into()),
        position: Some(number(position)),
        score: Some(row.points),
        unresolved_chart: Some(row.hash.clone()),
        steps_type: match row.playstyle {
            1 => Some(StepsType::DANCE_SINGLE.into()),
            2 => Some(StepsType::DANCE_DOUBLE.into()),
            _ => None,
        },
        difficulty: match row.difficulty.to_ascii_lowercase().as_str() {
            "beginner" => Some(Difficulty::BEGINNER.into()),
            "easy" => Some(Difficulty::EASY.into()),
            "medium" => Some(Difficulty::MEDIUM.into()),
            "hard" => Some(Difficulty::HARD.into()),
            "challenge" => Some(Difficulty::CHALLENGE.into()),
            "edit" => Some(Difficulty::EDIT.into()),
            _ => None,
        },
        level: (row.meter >= 0).then_some(row.meter),
        artist: (!row.artist.is_empty()).then(|| row.artist.clone()),
        pack_display_name: (!row.pack.is_empty()).then(|| row.pack.clone()),
        ..RankingEntry::default()
    }
}
