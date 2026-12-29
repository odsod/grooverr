//! `StepManiaOnline`. The answers and their shapes are those that DeadSync reads.

use std::collections::{HashMap, HashSet};

use buffa_types::google::protobuf::Timestamp;
use grooverr_proto::v1::{Release, Sync, release::Type};

use crate::{Client, Failure, Want};

pub(crate) const ID: &str = "stepmania-online";
const MAX_CATALOG_BYTES: usize = 8 * 1024 * 1024;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_CATALOG_ROWS: usize = 20_000;
const MAX_CATALOG_LINE_BYTES: usize = 2 * 1024;
const PAGE_LEN: usize = 200;

const HEADER: &str = "ID, Pack Name, Song Count, Size, Sync, PackType, Substyle, Min Version";

#[derive(Debug, Clone)]
struct Pack {
    id: u64,
    name: String,
    song_count: Option<i32>,
    size_bytes: Option<i64>,
    sync: Option<Sync>,
}

#[derive(Debug, Clone, Default)]
struct Detail {
    id: u64,
    name: Option<String>,
    song_count: Option<i32>,
    size_bytes: Option<i64>,
    date_added: Option<String>,
}

#[derive(Debug, Clone)]
struct SearchResult {
    id: u64,
    name: Option<String>,
    songs_count: usize,
    matching_songs: Vec<String>,
}

pub(crate) async fn list(
    client: &Client,
    base: &str,
    want: Want<'_>,
    cookie: Option<&str>,
) -> Result<Vec<Release>, Failure> {
    match want {
        Want::Newest => newest(client, base, cookie).await,
        Want::Search(words) => search(client, base, words, cookie).await,
    }
}

pub(crate) async fn get(
    client: &Client,
    base: &str,
    release_id: &str,
    cookie: Option<&str>,
) -> Result<Release, Failure> {
    let id = pack_id_of(release_id).ok_or(Failure::NotFound)?;
    let catalog = fetch_catalog(client, base, cookie).await?;
    let pack = catalog
        .into_iter()
        .find(|pack| pack.id == id)
        .ok_or(Failure::NotFound)?;
    Ok(release(base, &pack, None))
}

pub(crate) async fn test(client: &Client, base: &str, cookie: Option<&str>) -> Result<(), Failure> {
    fetch_catalog(client, base, cookie).await.map(|_| ())
}

pub(crate) async fn download(
    client: &Client,
    base: &str,
    release_id: &str,
    cookie: Option<&str>,
) -> Result<crate::Download, Failure> {
    let id = pack_id_of(release_id).ok_or(Failure::NotFound)?;
    let path = format!("/download/pack/{id}/");
    let response = client.get_response(base, &path, cookie, true).await?;
    Ok(crate::Download { response })
}

async fn newest(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<Release>, Failure> {
    let path = format!(
        "/api/packs/datatables?start=0&length={PAGE_LEN}&order%5B0%5D%5Bcolumn%5D=5&order%5B0%5D%5Bdir%5D=desc"
    );
    let text = client.get_text(base, &path, cookie, MAX_BODY_BYTES).await?;
    let details = parse_details(&text).map_err(Failure::Changed)?;
    let catalog = fetch_catalog(client, base, cookie).await?;
    let mut by_id = catalog
        .into_iter()
        .map(|pack| (pack.id, pack))
        .collect::<HashMap<_, _>>();
    let mut releases = Vec::with_capacity(details.len());
    let mut seen = HashSet::new();
    for detail in details {
        if !seen.insert(detail.id) {
            continue;
        }
        let pack = match by_id.remove(&detail.id) {
            Some(pack) => pack,
            None => match detail.name.clone() {
                Some(name) => Pack {
                    id: detail.id,
                    name,
                    song_count: detail.song_count,
                    size_bytes: detail.size_bytes,
                    sync: None,
                },
                None => continue,
            },
        };
        releases.push(release(base, &pack, detail.date_added.as_deref()));
    }
    Ok(releases)
}

async fn search(
    client: &Client,
    base: &str,
    words: &str,
    cookie: Option<&str>,
) -> Result<Vec<Release>, Failure> {
    let catalog = fetch_catalog(client, base, cookie).await?;
    let credit_text = client
        .get_text(
            base,
            &format!(
                "/api/search/?query={}&type=credit&exact=0",
                percent_encode(words)
            ),
            cookie,
            MAX_BODY_BYTES,
        )
        .await?;
    let credit = parse_search(&credit_text).map_err(Failure::Changed)?;
    let title_text = client
        .get_text(
            base,
            &format!(
                "/api/search/?query={}&type=title&exact=0",
                percent_encode(words)
            ),
            cookie,
            MAX_BODY_BYTES,
        )
        .await?;
    let title = parse_search(&title_text).map_err(Failure::Changed)?;

    let mut hits = HashMap::<u64, Hit>::new();
    let needle = words.trim().to_lowercase();
    for pack in &catalog {
        let name = pack.name.to_lowercase();
        let score = if name.starts_with(&needle) {
            100
        } else if name.contains(&needle) {
            80
        } else {
            continue;
        };
        add_hit(&mut hits, pack, score);
    }
    for result in credit {
        let matched = result.matching_songs.len();
        let total = result.songs_count;
        let bonus = if total > 0 && matched * 2 > total {
            100
        } else if total > 0 && matched > 0 {
            i32::try_from((matched.saturating_mul(100) / total).min(50)).unwrap_or(50)
        } else {
            0
        };
        let pack = catalog_for_result(&catalog, &result);
        add_hit_with(&mut hits, pack, result, 60 + bonus);
    }
    for result in title {
        let pack = catalog_for_result(&catalog, &result);
        add_hit_with(&mut hits, pack, result, 40);
    }
    let mut hits = hits.into_iter().collect::<Vec<_>>();
    hits.sort_by(|(a_id, a), (b_id, b)| b.score.cmp(&a.score).then_with(|| a_id.cmp(b_id)));
    Ok(hits
        .into_iter()
        .filter_map(|(id, hit)| {
            let pack = match hit.pack {
                Some(pack) => pack,
                None => Pack {
                    id,
                    name: hit.name?,
                    song_count: hit.song_count,
                    size_bytes: None,
                    sync: None,
                },
            };
            Some(release(base, &pack, None))
        })
        .collect())
}

struct Hit {
    score: i32,
    pack: Option<Pack>,
    name: Option<String>,
    song_count: Option<i32>,
}

fn add_hit(hits: &mut HashMap<u64, Hit>, pack: &Pack, score: i32) {
    add(
        hits,
        pack.id,
        Some(pack.clone()),
        Some(pack.name.clone()),
        pack.song_count,
        score,
    );
}

fn add_hit_with(
    hits: &mut HashMap<u64, Hit>,
    pack: Option<Pack>,
    result: SearchResult,
    score: i32,
) {
    let id = result.id;
    add(
        hits,
        id,
        pack,
        result.name,
        i32::try_from(result.songs_count).ok(),
        score,
    );
}

fn add(
    hits: &mut HashMap<u64, Hit>,
    id: u64,
    pack: Option<Pack>,
    name: Option<String>,
    song_count: Option<i32>,
    score: i32,
) {
    if let Some(hit) = hits.get_mut(&id) {
        hit.score = hit.score.max(score) + 5;
        if hit.name.is_none() {
            hit.name = name;
        }
        if hit.song_count.is_none() {
            hit.song_count = song_count;
        }
        if hit.pack.is_none() {
            hit.pack = pack;
        }
    } else {
        hits.insert(
            id,
            Hit {
                score,
                pack,
                name,
                song_count,
            },
        );
    }
}

fn catalog_for_result(catalog: &[Pack], result: &SearchResult) -> Option<Pack> {
    catalog.iter().find(|pack| pack.id == result.id).cloned()
}

async fn fetch_catalog(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<Pack>, Failure> {
    let text = client
        .get_text(base, "/api/packs", cookie, MAX_CATALOG_BYTES)
        .await?;
    parse_catalog(&text).map_err(Failure::Changed)
}

fn release(base: &str, pack: &Pack, date_added: Option<&str>) -> Release {
    let base = base.trim_end_matches('/');
    Release {
        path: Some(format!("indexers/{ID}/releases/pack-{}", pack.id)),
        display_name: Some(pack.name.clone()),
        r#type: Some(Type::PACK.into()),
        size_bytes: pack.size_bytes,
        steps_types: Vec::new(),
        published_sync: pack.sync.map(Into::into),
        publish_time: date_added.and_then(date_timestamp).into(),
        page_url: Some(format!("{base}/pack/{}", pack.id)),
        song_count: pack.song_count,
        ..Release::default()
    }
}

fn pack_id_of(release_id: &str) -> Option<u64> {
    release_id.strip_prefix("pack-")?.parse().ok()
}

fn parse_catalog(text: &str) -> Result<Vec<Pack>, String> {
    if text.len() > MAX_CATALOG_BYTES {
        return Err(format!(
            "the catalog is larger than {MAX_CATALOG_BYTES} bytes"
        ));
    }
    let mut lines = text.lines();
    let header = lines
        .next()
        .map(|line| line.trim_start_matches('\u{feff}').trim_end_matches('\r'))
        .ok_or_else(|| "the catalog is empty".to_owned())?;
    if header != HEADER {
        return Err("the catalog has another header than expected".to_owned());
    }
    let mut packs = Vec::new();
    let mut ids = HashSet::new();
    for (index, raw) in lines.enumerate() {
        let line_number = index + 2;
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if packs.len() == MAX_CATALOG_ROWS {
            return Err(format!(
                "the catalog has more than {MAX_CATALOG_ROWS} packs"
            ));
        }
        if line.len() > MAX_CATALOG_LINE_BYTES {
            return Err(format!("line {line_number} is too long"));
        }
        let pack =
            parse_catalog_line(line).map_err(|reason| format!("line {line_number}: {reason}"))?;
        if !ids.insert(pack.id) {
            return Err(format!("line {line_number}: duplicate pack ID"));
        }
        packs.push(pack);
    }
    if packs.is_empty() {
        return Err("the catalog has no packs".to_owned());
    }
    Ok(packs)
}

fn parse_catalog_line(line: &str) -> Result<Pack, String> {
    let mut fields = [""; 7];
    let mut split = line.rsplitn(fields.len(), ", ");
    for field in &mut fields {
        *field = split
            .next()
            .ok_or_else(|| "expected eight columns".to_owned())?;
    }
    let (id_text, quoted_name) = fields[6]
        .split_once(", ")
        .ok_or_else(|| "missing pack name".to_owned())?;
    let name = quoted_name
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .ok_or_else(|| "pack name is not quoted".to_owned())?;
    if name.trim().is_empty() {
        return Err("pack name is empty".to_owned());
    }
    let id = id_text
        .parse::<u64>()
        .map_err(|error| format!("invalid ID: {error}"))?;
    let song_count = fields[5]
        .parse::<i32>()
        .map_err(|error| format!("invalid song count: {error}"))?;
    if song_count < 0 {
        return Err("invalid song count".to_owned());
    }
    let size_bytes = fields[4]
        .parse::<u64>()
        .map_err(|error| format!("invalid size: {error}"))?;
    let size_bytes = i64::try_from(size_bytes).map_err(|error| format!("invalid size: {error}"))?;
    let sync = match fields[3].trim().to_ascii_lowercase().as_str() {
        "null" => Some(Sync::NULL_SYNC),
        "itg" => Some(Sync::ITG_SYNC),
        _ => None,
    };
    Ok(Pack {
        id,
        name: name.to_owned(),
        song_count: Some(song_count),
        size_bytes: Some(size_bytes),
        sync,
    })
}

fn parse_details(body: &str) -> Result<Vec<Detail>, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|error| format!("details response: {error}"))?;
    let rows = value
        .get("data")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "details response has no data array".to_owned())?;
    let mut details = Vec::new();
    for row in rows {
        let Some(cells) = row.as_array() else {
            continue;
        };
        if cells.len() < 7 {
            continue;
        }
        let cell = |index: usize| cells.get(index).and_then(serde_json::Value::as_str);
        let Some(name_cell) = cell(1) else {
            continue;
        };
        let Some(id) = pack_id(name_cell) else {
            continue;
        };
        details.push(Detail {
            id,
            name: link_text(name_cell).map(clean),
            song_count: cell(3)
                .and_then(inner_text)
                .and_then(|text| text.replace(',', "").trim().parse::<i32>().ok()),
            size_bytes: cell(2)
                .and_then(|cell| attribute(cell, "data-sort=\""))
                .and_then(|text| text.parse::<i64>().ok()),
            date_added: cell(5)
                .and_then(inner_text)
                .filter(|value| is_iso_date(value))
                .map(str::to_owned),
        });
    }
    Ok(details)
}

fn parse_search(body: &str) -> Result<Vec<SearchResult>, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|error| format!("search response: {error}"))?;
    if !value.is_object() {
        return Err("search response is not an object".to_owned());
    }
    let empty = Vec::new();
    let results = value
        .get("results")
        .and_then(serde_json::Value::as_array)
        .unwrap_or(&empty);
    let mut out = Vec::with_capacity(results.len());
    for result in results {
        let Some(object) = result.as_object() else {
            return Err("search result is not an object".to_owned());
        };
        let id = object
            .get("id")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| "search result has no ID".to_owned())?;
        let songs_count = object
            .get("songs_count")
            .and_then(serde_json::Value::as_u64)
            .and_then(|count| usize::try_from(count).ok())
            .unwrap_or(0);
        let matching_songs = object
            .get("matching_songs")
            .and_then(serde_json::Value::as_array)
            .map_or_else(Vec::new, |songs| {
                songs
                    .iter()
                    .filter_map(|song| song.as_str().map(ToOwned::to_owned))
                    .collect()
            });
        let name = object
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(ToOwned::to_owned);
        out.push(SearchResult {
            id,
            name,
            songs_count,
            matching_songs,
        });
    }
    Ok(out)
}

fn percent_encode(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push_str("%20"),
            _ => {
                out.push('%');
                out.push(HEX[usize::from(byte >> 4)] as char);
                out.push(HEX[usize::from(byte & 0x0f)] as char);
            }
        }
    }
    out
}

fn pack_id(cell: &str) -> Option<u64> {
    let start = cell.find("/pack/")? + "/pack/".len();
    let rest = &cell[start..];
    let end = rest
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn attribute<'a>(cell: &'a str, prefix: &str) -> Option<&'a str> {
    let start = cell.find(prefix)? + prefix.len();
    let rest = &cell[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn inner_text(cell: &str) -> Option<&str> {
    let start = cell.find('>')? + 1;
    let rest = &cell[start..];
    let end = rest.find('<')?;
    let text = rest[..end].trim();
    (!text.is_empty()).then_some(text)
}

fn link_text(cell: &str) -> Option<&str> {
    let at = cell.find('>')? + 1;
    let rest = &cell[at..];
    let end = rest.find("</a>")?;
    Some(&rest[..end])
}

fn clean(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_iso_date(value: &str) -> bool {
    value.len() == 10
        && value.as_bytes()[4] == b'-'
        && value.as_bytes()[7] == b'-'
        && value
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

fn date_timestamp(date: &str) -> Option<Timestamp> {
    if !is_iso_date(date) {
        return None;
    }
    let year = date[0..4].parse::<i64>().ok()?;
    let month = date[5..7].parse::<u32>().ok()?;
    let day = date[8..10].parse::<u32>().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(Timestamp::from_unix_secs(days.checked_mul(86_400)?))
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = i64::from(month) + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: &str = "ID, Pack Name, Song Count, Size, Sync, PackType, Substyle, Min Version\n\
        42, \"Alice's \"Mix\", Volume 2\", 17, 123456, null, pad, technical, Stepmania 5\n\
        7, \"Pack\", 1, 99, itg, None, None, Stepmania 3.9\n\
        8, \"Other\", 2, 100, n/a, pad, None, Stepmania 5\n";

    #[test]
    fn catalog_keeps_commas_and_quotes_in_names() {
        let packs = parse_catalog(CATALOG).unwrap();
        assert_eq!(packs.len(), 3);
        assert_eq!(packs[0].id, 42);
        assert_eq!(packs[0].name, "Alice's \"Mix\", Volume 2");
        assert_eq!(packs[0].song_count, Some(17));
        assert_eq!(packs[0].size_bytes, Some(123_456));
        assert_eq!(packs[0].sync, Some(Sync::NULL_SYNC));
        assert_eq!(packs[1].sync, Some(Sync::ITG_SYNC));
        assert_eq!(packs[2].sync, None);
    }

    #[test]
    fn details_are_read_in_order_with_dates() {
        let body = r#"{"data": [[
            "<span data-sort=\"194849003\">185.8 MB</span>",
            "<a href=\"/pack/5262\">#1 Extra-Terrestrial</a>",
            "<span data-sort=\"194849003\" class=\"small\">185.8 MB</span>",
            "<span class=\"small\">34</span>",
            "<span data-sort=\"[&#x27;dance&#x27;]\"></span>",
            "<span class=\"small\">2022-08-28</span>",
            "<a href=\"/download/pack/5262/\"></a>"
        ]]}"#;
        let details = parse_details(body).unwrap();
        assert_eq!(details.len(), 1);
        assert_eq!(details[0].id, 5262);
        assert_eq!(details[0].name.as_deref(), Some("#1 Extra-Terrestrial"));
        assert_eq!(details[0].song_count, Some(34));
        assert_eq!(details[0].size_bytes, Some(194_849_003));
        assert_eq!(details[0].date_added.as_deref(), Some("2022-08-28"));
        assert_eq!(date_timestamp("1970-01-01").unwrap().seconds, 0);
        assert_eq!(date_timestamp("2022-08-28").unwrap().seconds, 1_661_644_800);
    }

    #[test]
    fn search_reads_results_and_scores_them() {
        let body = r#"{"results":[{"id":8851,"name":"4 Arrows","songs_count":11,
            "type":["dance"],"matching_songs":["[11] RED Zone.","[12] Cowbell"]}]}"#;
        let parsed = parse_search(body).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, 8851);
        assert_eq!(parsed[0].name.as_deref(), Some("4 Arrows"));
        assert_eq!(parsed[0].songs_count, 11);
        assert_eq!(parsed[0].matching_songs.len(), 2);
        assert_eq!(percent_encode("a b"), "a%20b");
    }
}
