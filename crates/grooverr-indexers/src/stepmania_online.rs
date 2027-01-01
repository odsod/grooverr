//! `StepManiaOnline`. The answers and their shapes are those that DeadSync reads.

use std::collections::{HashMap, HashSet};

use buffa_types::google::protobuf::Timestamp;
use grooverr_core::steps_type::from_simfile;
use grooverr_proto::v1::{
    Difficulty, LevelCount, Release, StepsType, Sync,
    release::{Steps, Type},
};
use scraper::{ElementRef, Html};

use async_trait::async_trait;

use crate::{
    Failure, Http, Info, PackList, Provides, SiteReader, Want, element_text, fill_levels, href,
    id_after, numbers, pack_id_of, page_url, parse_bpm, percent_encode, release_path, selector,
    song_id_of, split_release,
};

pub(crate) const ID: &str = "stepmania-online";
const BASE: &str = "https://stepmaniaonline.net/";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "StepManiaOnline",
    site_url: BASE,
    base_url: BASE,
    provides: &[Provides::RELEASES, Provides::STEP_ARTISTS],
};

pub(crate) struct StepManiaOnline(Http);

pub(crate) fn new(http: Http) -> Box<dyn SiteReader> {
    Box::new(StepManiaOnline(http))
}

#[async_trait]
impl SiteReader for StepManiaOnline {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        let http = &self.0;
        fetch_packs(http).await.map(|_| ())
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        let http = &self.0;
        match want {
            Want::Newest => Ok(PackList::from(newest(http).await?)),
            Want::Search(words) => Ok(PackList::from(search(http, words).await?)),
            Want::Pack(release_id) => {
                let id = pack_id_of(release_id).ok_or(Failure::NotFound)?;
                let path = format!("/pack/{id}");
                let html = http.get_text(&path, MAX_PAGE_BYTES).await?;
                let releases = parse_pack_page(&html, http.base(), id).map_err(Failure::Changed)?;
                let levels = pack_levels(&html, &releases);
                Ok(PackList {
                    releases,
                    levels,
                    ..PackList::default()
                })
            }
            Want::AllPacks => {
                let packs = fetch_packs(http).await?;
                Ok(PackList::from(
                    packs
                        .iter()
                        .map(|pack| release(http.base(), pack, None))
                        .collect::<Vec<_>>(),
                ))
            }
        }
    }

    async fn get(&self, release_id: &str) -> Result<Release, Failure> {
        let http = &self.0;
        if let Some(id) = pack_id_of(release_id) {
            let packs = fetch_packs(http).await?;
            let pack = packs
                .into_iter()
                .find(|pack| pack.id == id)
                .ok_or(Failure::NotFound)?;
            return Ok(release(http.base(), &pack, None));
        }
        if let Some(id) = song_id_of(release_id) {
            let path = format!("/song/{id}");
            let html = http.get_text(&path, MAX_PAGE_BYTES).await?;
            return parse_song_page(&html, http.base(), id).map_err(Failure::Changed);
        }
        Err(Failure::NotFound)
    }

    async fn download(&self, release: &Release) -> Result<crate::Download, Failure> {
        let http = &self.0;
        let release_id = crate::release_id(release).ok_or(Failure::NotFound)?;
        if let Some(pack_id) = pack_id_of(release_id) {
            let url = http.page_url(&format!("/download/pack/{pack_id}/"));
            return http.download_url(&url).await;
        }
        let path = release.pack_release.as_deref().ok_or(Failure::NotFound)?;
        let (_, pack_release_id) = split_release(path).ok_or(Failure::NotFound)?;
        let pack_id = pack_id_of(pack_release_id).ok_or(Failure::NotFound)?;
        let title = release.display_name.as_deref().unwrap_or_default();
        let url = http.page_url(&format!("/download/pack/{pack_id}/"));
        http.song_archive(self, pack_release_id, &url, title).await
    }

    async fn credit(&self, name: &str) -> Result<Vec<String>, Failure> {
        let http = &self.0;
        let text = http
            .get_text(
                // Without `exact`, "Ele" also finds "Electro".
                &format!(
                    "/api/search/?query={}&type=credit&exact=1",
                    percent_encode(name)
                ),
                MAX_BODY_BYTES,
            )
            .await?;
        let found = parse_search(&text).map_err(Failure::Changed)?;
        Ok(found.into_iter().filter_map(|result| result.name).collect())
    }
}

const MAX_PACK_LIST_BYTES: usize = 8 * 1024 * 1024;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_PACK_ROWS: usize = 20_000;
const MAX_PACK_LINE_BYTES: usize = 2 * 1024;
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

async fn newest(http: &Http) -> Result<Vec<Release>, Failure> {
    let path = format!(
        "/api/packs/datatables?start=0&length={PAGE_LEN}&order%5B0%5D%5Bcolumn%5D=5&order%5B0%5D%5Bdir%5D=desc"
    );
    let text = http.get_text(&path, MAX_BODY_BYTES).await?;
    let details = parse_details(&text).map_err(Failure::Changed)?;
    let packs = fetch_packs(http).await?;
    let mut by_id = packs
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
        releases.push(release(http.base(), &pack, detail.date_added.as_deref()));
    }
    Ok(releases)
}

async fn search(http: &Http, words: &str) -> Result<Vec<Release>, Failure> {
    let packs = fetch_packs(http).await?;
    let credit_text = http
        .get_text(
            &format!(
                "/api/search/?query={}&type=credit&exact=0",
                percent_encode(words)
            ),
            MAX_BODY_BYTES,
        )
        .await?;
    let credit = parse_search(&credit_text).map_err(Failure::Changed)?;
    let title_text = http
        .get_text(
            &format!(
                "/api/search/?query={}&type=title&exact=0",
                percent_encode(words)
            ),
            MAX_BODY_BYTES,
        )
        .await?;
    let title = parse_search(&title_text).map_err(Failure::Changed)?;

    let mut hits = HashMap::<u64, Hit>::new();
    let needle = words.trim().to_lowercase();
    for pack in &packs {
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
        let pack = pack_for_result(&packs, &result);
        add_hit_with(&mut hits, pack, result, 60 + bonus);
    }
    for result in title {
        let pack = pack_for_result(&packs, &result);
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
            Some(release(http.base(), &pack, None))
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

fn pack_for_result(packs: &[Pack], result: &SearchResult) -> Option<Pack> {
    packs.iter().find(|pack| pack.id == result.id).cloned()
}

async fn fetch_packs(http: &Http) -> Result<Vec<Pack>, Failure> {
    let text = http.get_text("/api/packs", MAX_PACK_LIST_BYTES).await?;
    parse_packs(&text).map_err(Failure::Changed)
}

fn release(base: &str, pack: &Pack, date_added: Option<&str>) -> Release {
    let base = base.trim_end_matches('/');
    Release {
        path: Some(release_path(ID, format_args!("pack-{}", pack.id))),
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

fn parse_packs(text: &str) -> Result<Vec<Pack>, String> {
    if text.len() > MAX_PACK_LIST_BYTES {
        return Err(format!(
            "the pack list is larger than {MAX_PACK_LIST_BYTES} bytes"
        ));
    }
    let mut lines = text.lines();
    let header = lines
        .next()
        .map(|line| line.trim_start_matches('\u{feff}').trim_end_matches('\r'))
        .ok_or_else(|| "the pack list is empty".to_owned())?;
    if header != HEADER {
        return Err("the pack list has another header than expected".to_owned());
    }
    let mut packs = Vec::new();
    let mut ids = HashSet::new();
    for (index, raw) in lines.enumerate() {
        let line_number = index + 2;
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if packs.len() == MAX_PACK_ROWS {
            return Err(format!("the pack list has more than {MAX_PACK_ROWS} packs"));
        }
        if line.len() > MAX_PACK_LINE_BYTES {
            return Err(format!("line {line_number} is too long"));
        }
        let pack =
            parse_pack_line(line).map_err(|reason| format!("line {line_number}: {reason}"))?;
        if !ids.insert(pack.id) {
            return Err(format!("line {line_number}: duplicate pack ID"));
        }
        packs.push(pack);
    }
    if packs.is_empty() {
        return Err("the pack list has no packs".to_owned());
    }
    Ok(packs)
}

fn parse_pack_line(line: &str) -> Result<Pack, String> {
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

fn parse_length(text: &str) -> Option<i32> {
    let parts = text
        .trim()
        .split(':')
        .map(|part| part.trim().parse::<i32>().ok())
        .collect::<Option<Vec<_>>>()?;
    let seconds = match parts.as_slice() {
        [minutes, seconds] => minutes.checked_mul(60)?.checked_add(*seconds)?,
        [hours, minutes, seconds] => hours
            .checked_mul(3600)?
            .checked_add(minutes.checked_mul(60)?)?
            .checked_add(*seconds)?,
        _ => return None,
    };
    (seconds >= 0).then_some(seconds)
}

fn parse_meters(text: &str) -> Option<(i32, i32)> {
    let levels = numbers(text)
        .into_iter()
        .map(str::parse::<i32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    Some((*levels.iter().min()?, *levels.iter().max()?))
}

fn credit_text(cell: &ElementRef<'_>) -> Option<String> {
    let text = clean(&cell.text().collect::<Vec<_>>().join(", "));
    let text = text
        .trim_end_matches(|character: char| character == ',' || character.is_whitespace())
        .to_owned();
    (!text.is_empty()).then_some(text)
}

fn parse_pack_page(html: &str, base: &str, pack_id: u64) -> Result<Vec<Release>, String> {
    let document = Html::parse_document(html);
    let pack_name = document
        .select(&selector("h5.card-title.mb-0.text-truncate"))
        .next()
        .map(|heading| element_text(&heading))
        .filter(|text| !text.is_empty())
        .ok_or_else(|| "the pack page has no name".to_owned())?;
    let rows = selector("tr");
    let cells = selector("td");
    let links = selector("a[href]");
    let spans = selector("span");
    let mut releases = Vec::new();
    let mut seen = HashSet::new();
    for row in document.select(&rows) {
        let anchors = row.select(&links).collect::<Vec<_>>();
        let Some(anchor) = anchors
            .iter()
            .find(|anchor| href(anchor).contains("/song/"))
        else {
            continue;
        };
        let row_cells = row.select(&cells).collect::<Vec<_>>();
        if row_cells.len() < 8 {
            return Err("a song row has fewer than eight cells".to_owned());
        }
        let id = id_after(href(anchor), "/song/")
            .ok_or_else(|| "a song row has no song ID".to_owned())?;
        if !seen.insert(id) {
            continue;
        }
        let title = element_text(anchor);
        if title.is_empty() {
            return Err(format!("song {id} has no title"));
        }
        let title_cell = &row_cells[1];
        let artist = title_cell
            .select(&spans)
            .find(|span| span.value().classes().any(|class| class == "text-gray-400"))
            .map(|span| element_text(&span))
            .filter(|text| !text.is_empty());
        let bpm = parse_bpm(&element_text(&row_cells[4]));
        let levels = parse_meters(&element_text(&row_cells[7]));
        let mut steps_types = Vec::new();
        for style in row_cells[6]
            .value()
            .attr("data-sort")
            .unwrap_or_default()
            .split(|character: char| !(character.is_ascii_alphanumeric() || character == '-'))
        {
            let kind = from_simfile(style);
            if style.is_empty() || kind == StepsType::STEPS_TYPE_UNKNOWN {
                continue;
            }
            let kind = kind.into();
            if !steps_types.contains(&kind) {
                steps_types.push(kind);
            }
        }
        releases.push(Release {
            path: Some(release_path(ID, format_args!("song-{id}"))),
            display_name: Some(title),
            r#type: Some(Type::SONG.into()),
            steps_types,
            page_url: Some(page_url(base, &format!("/song/{id}"))),
            pack_release: Some(release_path(ID, format_args!("pack-{pack_id}"))),
            pack_display_name: Some(pack_name.clone()),
            artist,
            steps: Vec::new(),
            has_preview: Some(true),
            length_seconds: parse_length(&element_text(&row_cells[3])),
            min_bpm: bpm.map(|(min, _)| min),
            max_bpm: bpm.map(|(_, max)| max),
            min_level: levels.map(|(min, _)| min),
            max_level: levels.map(|(_, max)| max),
            credit: credit_text(&row_cells[5]),
            ..Release::default()
        });
    }
    if releases.is_empty() {
        return Err(format!("pack {pack_id} has no songs"));
    }
    Ok(releases)
}

fn pack_levels(html: &str, releases: &[Release]) -> Vec<LevelCount> {
    let Some(first) = releases.first() else {
        return Vec::new();
    };
    let Some(steps_type) = first.steps_types.first().copied() else {
        return Vec::new();
    };
    if releases
        .iter()
        .any(|release| release.steps_types.as_slice() != [steps_type])
    {
        return Vec::new();
    }
    let Some((labels, counts)) = diagram(html) else {
        return Vec::new();
    };
    labels
        .into_iter()
        .zip(counts)
        .map(|(level, count)| LevelCount {
            steps_type: Some(steps_type),
            level: Some(level),
            chart_count: Some(count),
            ..LevelCount::default()
        })
        .collect()
}

fn diagram(html: &str) -> Option<(Vec<i32>, Vec<i32>)> {
    let at = html.find("new Chart(")?;
    let tail = &html[at..];
    let labels_at = tail.find("labels:")? + "labels:".len();
    let (labels, after_labels) = number_array(tail, labels_at)?;
    let data_at = tail[after_labels..].find("data:")? + after_labels + "data:".len();
    let (counts, _) = number_array(tail, data_at)?;
    if labels.is_empty()
        || labels.len() != counts.len()
        || labels.iter().any(|level| *level < 0)
        || counts.iter().any(|count| *count < 1)
    {
        return None;
    }
    Some((labels, counts))
}

fn number_array(text: &str, from: usize) -> Option<(Vec<i32>, usize)> {
    let start = from + text.get(from..)?.find('[')?;
    let end = start + text.get(start..)?.find(']')?;
    let body = text.get(start + 1..end)?.trim();
    if body.is_empty() {
        return None;
    }
    let numbers = body
        .split(',')
        .map(|part| part.trim().parse::<i32>().ok())
        .collect::<Option<Vec<_>>>()?;
    Some((numbers, end + 1))
}

fn parse_step_label(text: &str) -> (String, Option<i32>) {
    if let Some((name, value)) = text.rsplit_once(' ')
        && let Ok(level) = value.parse::<i32>()
    {
        return (name.to_owned(), (level >= 0).then_some(level));
    }
    (text.to_owned(), None)
}

fn difficulty_of(value: &str) -> Option<Difficulty> {
    match value.trim().to_ascii_lowercase().as_str() {
        "beginner" | "novice" => Some(Difficulty::BEGINNER),
        "easy" | "basic" | "light" => Some(Difficulty::EASY),
        "medium" | "difficult" | "standard" | "another" | "trick" => Some(Difficulty::MEDIUM),
        "hard" | "heavy" | "maniac" | "ssr" => Some(Difficulty::HARD),
        "challenge" | "expert" | "oni" | "smaniac" => Some(Difficulty::CHALLENGE),
        "edit" => Some(Difficulty::EDIT),
        _ => None,
    }
}

fn parse_song_page(html: &str, base: &str, id: u64) -> Result<Release, String> {
    let document = Html::parse_document(html);
    let links = selector("a[href]");
    let mut steps = Vec::new();
    let mut steps_types = Vec::new();
    let mut found_tab = false;
    for pane in document.select(&selector("div.tab-pane[id]")) {
        let Some(style) = pane.value().attr("id") else {
            continue;
        };
        found_tab = true;
        let steps_type = from_simfile(style);
        if steps_type == StepsType::STEPS_TYPE_UNKNOWN {
            continue;
        }
        for label in pane.select(&selector("label")) {
            let text = element_text(&label);
            if text.is_empty() {
                continue;
            }
            let (name, level) = parse_step_label(&text);
            let Some(difficulty) = difficulty_of(&name) else {
                continue;
            };
            let kind = steps_type.into();
            if !steps_types.contains(&kind) {
                steps_types.push(kind);
            }
            steps.push(Steps {
                steps_type: Some(steps_type.into()),
                difficulty: Some(difficulty.into()),
                level,
                ..Steps::default()
            });
        }
    }
    if !found_tab {
        return Err(format!("song {id} has no charts"));
    }
    let heading = document
        .select(&selector("h5.card-title.d-flex"))
        .next()
        .map(|heading| element_text(&heading))
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("song {id} has no title"))?;
    let (title, artist) = match heading.rsplit_once(" - ") {
        Some((title, artist)) => {
            let title = title.trim();
            let artist = artist.trim();
            (
                title.to_owned(),
                (!artist.is_empty()).then(|| artist.to_owned()),
            )
        }
        None => (heading, None),
    };
    if title.is_empty() {
        return Err(format!("song {id} has no title"));
    }
    let pack_link = document
        .select(&links)
        .find(|anchor| {
            let value = href(anchor);
            !value.contains("/download/") && id_after(value, "/pack/").is_some()
        })
        .ok_or_else(|| format!("song {id} has no pack"))?;
    let pack_id =
        id_after(href(&pack_link), "/pack/").ok_or_else(|| format!("song {id} has no pack ID"))?;
    let raw_name = element_text(&pack_link).replace('←', "");
    let raw_name = raw_name.trim();
    let pack_name = raw_name
        .strip_prefix("Back to ")
        .unwrap_or(raw_name)
        .trim()
        .to_owned();
    if pack_name.is_empty() {
        return Err(format!("song {id} has no pack name"));
    }
    let mut release = Release {
        path: Some(release_path(ID, format_args!("song-{id}"))),
        display_name: Some(title),
        r#type: Some(Type::SONG.into()),
        steps_types,
        page_url: Some(page_url(base, &format!("/song/{id}"))),
        pack_release: Some(release_path(ID, format_args!("pack-{pack_id}"))),
        pack_display_name: Some(pack_name),
        artist,
        steps,
        has_preview: Some(true),
        ..Release::default()
    };
    fill_levels(&mut release);
    Ok(release)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACK_LIST: &str = "ID, Pack Name, Song Count, Size, Sync, PackType, Substyle, Min Version\n\
        42, \"Alice's \"Mix\", Volume 2\", 17, 123456, null, pad, technical, Stepmania 5\n\
        7, \"Pack\", 1, 99, itg, None, None, Stepmania 3.9\n\
        8, \"Other\", 2, 100, n/a, pad, None, Stepmania 5\n";

    #[test]
    fn pack_list_keeps_commas_and_quotes_in_names() {
        let packs = parse_packs(PACK_LIST).unwrap();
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

    const PACK_PAGE: &str = r#"
        <h5 class="card-title mb-0 text-truncate">Vertex Pack</h5>
        <h5 class="card-title">2026-12-29</h5>
        <table>
        <tr><th>Art</th><th>Song</th><th>Subtitle</th><th>Length</th><th>BPM</th><th>Credit</th><th>Styles</th><th>Meters</th></tr>
        <tr>
          <td><img src="/media/images/songs/12.png"></td>
          <td><a href="/song/91">Vertex &amp; Beta</a>
              <span class="small translatable text-gray-400">Kyzentun</span></td>
          <td>subtitle</td><td>3:03</td><td>150-190</td>
          <td>Alice<br>Bob,</td>
          <td data-sort="[&#x27;dance-double&#x27;, &#x27;dance-single&#x27;]"></td>
          <td>3,
            6,
            9,
            12</td>
        </tr>
        <tr>
          <td><img src="/media/images/nobanner.png"></td>
          <td><a href="/song/92">Second</a></td>
          <td></td><td>2:00</td><td>170</td><td></td>
          <td data-sort="[&#x27;dance-single&#x27;]"></td><td>4, 17</td>
        </tr>
        </table>"#;

    const SONG_PAGE: &str = r#"
        <a class="btn btn-link btn-sm" href="/pack/10"><span class="me-2">←</span>Back to Vertex Pack</a>
        <a href="/download/pack/10/">Download Pack</a>
        <h5 class="card-title mb-0 d-flex align-items-center">Vertex &amp; Beta - Kyzentun</h5>
        <label>Outside 99</label>
        <div class="tab-content" id="dance-singleStyleContent">
          <div class="tab-pane p-0 fade show active" id="dance-single" role="tablist">
            <label class="
             btn btn-sm btn-outline-primary
             " for="button-1">
             Beginner 1
            </label>
            <label class="
             btn btn-sm btn-outline-primary
             " for="button-2">
             Challenge 10
            </label>
          </div>
        </div>
        <div class="tab-content" id="dance-doubleStyleContent">
          <div class="tab-pane p-0 fade show" id="dance-double" role="tablist">
            <label class="
             btn btn-sm btn-outline-primary
             " for="button-3">
             Hard 12
            </label>
          </div>
        </div>"#;

    #[test]
    fn pack_page_reads_songs_with_their_fields() {
        let releases = parse_pack_page(PACK_PAGE, "http://example.test", 10).unwrap();
        assert_eq!(releases.len(), 2);
        let first = &releases[0];
        assert_eq!(
            first.path.as_deref(),
            Some("indexers/stepmania-online/releases/song-91")
        );
        assert_eq!(first.display_name.as_deref(), Some("Vertex & Beta"));
        assert_eq!(first.artist.as_deref(), Some("Kyzentun"));
        assert_eq!(first.length_seconds, Some(183));
        assert_eq!(first.min_bpm, Some(150.0));
        assert_eq!(first.max_bpm, Some(190.0));
        assert_eq!(first.credit.as_deref(), Some("Alice, Bob"));
        assert_eq!(first.min_level, Some(3));
        assert_eq!(first.max_level, Some(12));
        assert_eq!(first.pack_display_name.as_deref(), Some("Vertex Pack"));
        assert_eq!(
            first.pack_release.as_deref(),
            Some("indexers/stepmania-online/releases/pack-10")
        );
        assert_eq!(
            first.page_url.as_deref(),
            Some("http://example.test/song/91")
        );
        assert_eq!(first.has_preview, Some(true));
        assert_eq!(first.steps.len(), 0);
        let mut kinds = Vec::new();
        for kind in &first.steps_types {
            kinds.push(kind.as_known());
        }
        assert_eq!(
            kinds,
            vec![Some(StepsType::DANCE_DOUBLE), Some(StepsType::DANCE_SINGLE)]
        );
        let second = &releases[1];
        assert_eq!(second.min_bpm, Some(170.0));
        assert_eq!(second.max_bpm, Some(170.0));
        assert_eq!(second.length_seconds, Some(120));
        assert_eq!(second.credit, None);
        assert_eq!(second.artist, None);
    }

    #[test]
    fn a_song_whose_charts_nobody_knows_has_no_steps() {
        for (known, other) in [("Medium 6", "Nightmare 6"), ("id=\"dance-", "id=\"other-")] {
            let page = r#"
                <a href="/pack/10">Back to Pack</a>
                <h5 class="card-title d-flex">Song - Artist</h5>
                <div class="tab-pane" id="dance-single"><label>Medium 6</label></div>"#;
            let song = parse_song_page(page, "http://x", 1).unwrap();
            assert_eq!(song.steps.len(), 1);
            let song = parse_song_page(&page.replace(known, other), "http://x", 1).unwrap();
            assert_eq!(song.steps, []);
        }
    }

    #[test]
    fn song_page_reads_steps_and_pack() {
        let release = parse_song_page(SONG_PAGE, "http://example.test", 91).unwrap();
        assert_eq!(release.display_name.as_deref(), Some("Vertex & Beta"));
        assert_eq!(release.artist.as_deref(), Some("Kyzentun"));
        assert_eq!(release.steps.len(), 3);
        assert_eq!(release.min_level, Some(1));
        assert_eq!(release.max_level, Some(12));
        assert_eq!(release.pack_display_name.as_deref(), Some("Vertex Pack"));
        assert_eq!(
            release.pack_release.as_deref(),
            Some("indexers/stepmania-online/releases/pack-10")
        );
        assert_eq!(
            release.page_url.as_deref(),
            Some("http://example.test/song/91")
        );
        assert_eq!(release.has_preview, Some(true));
        let mut kinds = Vec::new();
        for kind in &release.steps_types {
            kinds.push(kind.as_known());
        }
        assert_eq!(
            kinds,
            vec![Some(StepsType::DANCE_SINGLE), Some(StepsType::DANCE_DOUBLE)]
        );
    }

    #[test]
    fn a_step_without_a_level_has_no_level() {
        let html = r#"
            <a class="btn btn-link" href="/pack/1"><span>←</span>Back to Pack</a>
            <h5 class="card-title mb-0 d-flex align-items-center">Song - Artist</h5>
            <div class="tab-pane" id="dance-single">
            <label>Challenge</label><label>Easy 4</label></div>"#;
        let release = parse_song_page(html, "http://x", 1).unwrap();
        assert_eq!(release.steps.len(), 2);
        assert_eq!(release.steps[0].level, None);
        assert_eq!(release.steps[1].level, Some(4));
        assert_eq!(release.min_level, Some(4));
        assert_eq!(release.max_level, Some(4));
    }

    #[test]
    fn pages_without_markers_are_changed() {
        let _ = parse_pack_page("<html><body>gone</body></html>", "http://x", 1).unwrap_err();
        let _ = parse_song_page("<html><body>gone</body></html>", "http://x", 1).unwrap_err();
        let _ = parse_pack_page(
            r#"<h5 class="card-title">2026-12-29</h5><table></table>"#,
            "http://x",
            1,
        )
        .unwrap_err();
        let without_title = SONG_PAGE.replace(
            r#"<h5 class="card-title mb-0 d-flex align-items-center">Vertex &amp; Beta - Kyzentun</h5>"#,
            "",
        );
        let _ = parse_song_page(&without_title, "http://x", 91).unwrap_err();
        let without_pack = SONG_PAGE.replace(
            r#"<a class="btn btn-link btn-sm" href="/pack/10"><span class="me-2">←</span>Back to Vertex Pack</a>"#,
            "",
        );
        let _ = parse_song_page(&without_pack, "http://x", 91).unwrap_err();
        assert_eq!(parse_length("3:03"), Some(183));
        assert_eq!(parse_length("bad"), None);
        assert_eq!(parse_bpm("150-190"), Some((150.0, 190.0)));
        assert_eq!(parse_bpm("131"), Some((131.0, 131.0)));
    }

    #[test]
    fn a_missing_or_strange_diagram_is_not_known() {
        let html = r#"
            <h5 class="card-title mb-0 text-truncate">Alpha</h5>
            <table><tr>
              <td><a href="/song/91">Song</a></td><td></td><td></td>
              <td>1:00</td><td>120</td><td></td>
              <td data-sort="[&#x27;dance-single&#x27;]"></td><td>1, 9</td>
            </tr></table>"#;
        let releases = parse_pack_page(html, "http://x", 1).unwrap();
        assert_eq!(pack_levels(html, &releases), Vec::<LevelCount>::new());
        for script in [
            r"<script>new Chart(ctx, { data: { labels: [1, x], datasets: [{ data: [1] }] } });</script>",
            r"<script>new Chart(ctx, { data: { labels: [1], datasets: [{ data: [1, 2] }] } });</script>",
            r"<script>new Chart(ctx, { data: { labels: [1, -2], datasets: [{ data: [1, 0] }] } });</script>",
        ] {
            let page = format!("{html}{script}");
            assert_eq!(
                pack_levels(&page, &releases),
                Vec::<LevelCount>::new(),
                "{script}"
            );
        }
        let page = format!(
            r"{html}<script>new Chart(ctx, {{ data: {{
                labels: [1, 9], datasets: [{{ data: [2, 3] }}]
            }} }});</script>"
        );
        let levels = pack_levels(&page, &releases);
        assert_eq!(levels.len(), 2);
        assert_eq!(levels[0].level, Some(1));
        assert_eq!(levels[0].chart_count, Some(2));
        assert_eq!(levels[1].level, Some(9));
        assert_eq!(levels[1].chart_count, Some(3));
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
