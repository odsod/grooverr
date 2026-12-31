//! `ITGdb`. It has HTML pages and links to files on other hosts.

use std::collections::{HashMap, HashSet};

use buffa_types::google::protobuf::Timestamp;
use grooverr_proto::v1::{
    Difficulty, Release, StepsType,
    release::{Steps, Type},
};
use scraper::{ElementRef, Html};

use async_trait::async_trait;

use crate::{
    Failure, Http, Indexer, Info, PackList, Provides, Want, element_text, fill_levels, href,
    id_after, link, pack_id_of, page_url, parse_bpm, percent_encode, rounded, selector, song_ref,
    timestamp,
};

pub(crate) const ID: &str = "itgdb";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "ITGdb",
    site_url: "https://itgdb.net/",
    base_url: "https://itgdb.net/",
    provides: &[Provides::RELEASES, Provides::TAGS],
    song_archives: false,
};

pub(crate) struct Itgdb(Http);

pub(crate) fn new(http: Http) -> Box<dyn Indexer> {
    Box::new(Itgdb(http))
}

#[async_trait]
impl Indexer for Itgdb {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        let http = &self.0;
        newest(http).await.map(|_| ())
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        let http = &self.0;
        match want {
            Want::Newest => newest(http).await,
            Want::Search(words) => {
                let path = format!("/pack_search/?q={}&search_by=name", percent_encode(words));
                let html = http.get_text(&path, MAX_BODY_BYTES).await?;
                parse_list(&html, http.base()).map_err(Failure::Changed)
            }
            Want::Pack(release_id) => {
                let id = pack_id_of(release_id).ok_or(Failure::NotFound)?;
                Ok(fetch_pack_page(http, id).await?.songs.into())
            }
            Want::AllPacks => all_packs(http).await,
        }
    }

    async fn get(&self, release_id: &str) -> Result<Release, Failure> {
        let http = &self.0;
        if let Some(id) = pack_id_of(release_id) {
            return Ok(fetch_pack_page(http, id).await?.pack);
        }
        let (pack_id, song_id) = song_ref(release_id).ok_or(Failure::NotFound)?;
        let path = format!("indexers/{ID}/releases/song-{pack_id}-{song_id}");
        fetch_pack_page(http, pack_id)
            .await?
            .songs
            .into_iter()
            .find(|song| song.path.as_deref() == Some(path.as_str()))
            .ok_or(Failure::NotFound)
    }

    async fn download(&self, release: &Release) -> Result<crate::Download, Failure> {
        let http = &self.0;
        let release_id = crate::release_id(release).ok_or(Failure::NotFound)?;
        if let Some(pack_id) = pack_id_of(release_id) {
            let page = fetch_pack_page(http, pack_id).await?;
            let link = choose_link(http, &page.links)?;
            return http.download_url(&link).await;
        }
        let (pack_id, _) = song_ref(release_id).ok_or(Failure::NotFound)?;
        let page = fetch_pack_page(http, pack_id).await?;
        let link = choose_link(http, &page.links)?;
        let title = release.display_name.as_deref().unwrap_or_default();
        let pack_release_id = format!("pack-{pack_id}");
        http.song_archive(self, &pack_release_id, &link, title)
            .await
    }
}

const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const NEWEST: &str = "/pack_search/?q=&search_by=name&order_by=upload_date&order_dir=desc";

/// The columns with levels, in the order of the page.
const STEP_COLUMNS: &[(StepsType, Difficulty)] = &[
    (StepsType::DANCE_SINGLE, Difficulty::BEGINNER),
    (StepsType::DANCE_SINGLE, Difficulty::EASY),
    (StepsType::DANCE_SINGLE, Difficulty::MEDIUM),
    (StepsType::DANCE_SINGLE, Difficulty::HARD),
    (StepsType::DANCE_SINGLE, Difficulty::CHALLENGE),
    (StepsType::DANCE_SINGLE, Difficulty::EDIT),
    (StepsType::DANCE_DOUBLE, Difficulty::EASY),
    (StepsType::DANCE_DOUBLE, Difficulty::MEDIUM),
    (StepsType::DANCE_DOUBLE, Difficulty::HARD),
    (StepsType::DANCE_DOUBLE, Difficulty::CHALLENGE),
    (StepsType::DANCE_DOUBLE, Difficulty::EDIT),
];

struct PackPage {
    pack: Release,
    links: Vec<String>,
    songs: Vec<Release>,
}

/// Reads the pages of the pack list, to the last one that the site links to.
async fn all_packs(http: &Http) -> Result<PackList, Failure> {
    let mut seen = HashSet::new();
    let mut found = PackList::default();
    for page in 1.. {
        let path = format!("/pack_search/?q=&search_by=name&page={page}");
        let html = http.get_text(&path, MAX_BODY_BYTES).await?;
        let page_list = parse_list(&html, http.base()).map_err(Failure::Changed)?;
        found.tags.extend(page_list.tags);
        for release in page_list.releases {
            if seen.insert(release.path.clone()) {
                found.releases.push(release);
            }
        }
        // A page after the last is an error of the site.
        if !html.contains(&format!("page={}\"", page + 1)) {
            break;
        }
    }
    if found.releases.is_empty() {
        return Err(Failure::Changed("ITGdb has no packs.".to_owned()));
    }
    Ok(found)
}

async fn newest(http: &Http) -> Result<PackList, Failure> {
    let html = http.get_text(NEWEST, MAX_BODY_BYTES).await?;
    let found = parse_list(&html, http.base()).map_err(Failure::Changed)?;
    if found.releases.is_empty() {
        return Err(Failure::Changed("ITGdb has no packs.".to_owned()));
    }
    Ok(found)
}

async fn fetch_pack_page(http: &Http, pack_id: u64) -> Result<PackPage, Failure> {
    let path = format!("/packs/{pack_id}/");
    let response = http.get_response(&path, true, None).await?;
    let html = crate::read_text(response, MAX_BODY_BYTES).await?;
    let mut page = parse_pack_page(&html, http.base(), pack_id).map_err(Failure::Changed)?;
    let has_preview = choose_link(http, &page.links).is_ok();
    for song in &mut page.songs {
        song.has_preview = Some(has_preview);
    }
    Ok(page)
}

fn choose_link(http: &Http, links: &[String]) -> Result<String, Failure> {
    if let Some(link) = links.iter().find(|link| http.resolve_link(link).is_ok()) {
        return Ok(link.clone());
    }
    let what = links.first().map_or_else(
        || "The pack has no download link.".to_owned(),
        |link| format!("The pack has no usable download link. Its first link is `{link}`."),
    );
    Err(link::unsupported(what))
}

fn parse_list(html: &str, base: &str) -> Result<PackList, String> {
    let document = Html::parse_document(html);
    let rows = selector("tr");
    let links = selector("a[href]");
    let cells = selector("td");
    let info_cells = selector("td.text-start.small");
    let badges = selector("span.badge[data-bs-title]");
    let mut releases = Vec::new();
    let mut tags = HashMap::new();
    let mut seen = HashSet::new();
    for row in document.select(&rows) {
        let Some((anchor, id)) = row
            .select(&links)
            .find_map(|anchor| Some((anchor, id_after(href(&anchor), "/packs/")?)))
        else {
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let name = element_text(&anchor);
        if name.is_empty() {
            return Err(format!("pack {id} has no name"));
        }
        let info = row
            .select(&info_cells)
            .next()
            .ok_or_else(|| format!("pack {id} has no date and song count"))?;
        let (date, song_count) =
            parse_info_cell(&info).map_err(|reason| format!("pack {id}: {reason}"))?;
        let author = row
            .select(&cells)
            .nth(2)
            .map(|cell| element_text(&cell))
            .filter(|text| !text.is_empty());
        let release = pack_release(
            base,
            id,
            &name,
            published_time(&date),
            Some(song_count),
            author,
        );
        let found = row
            .select(&badges)
            .filter_map(|badge| badge.value().attr("data-bs-title"))
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map(ToOwned::to_owned)
            .collect::<Vec<_>>();
        if !found.is_empty()
            && let Some(path) = release.path.clone()
        {
            tags.insert(path, found);
        }
        releases.push(release);
    }
    Ok(PackList {
        releases,
        tags,
        ..PackList::default()
    })
}

fn parse_info_cell(cell: &ElementRef<'_>) -> Result<(String, i32), String> {
    let text = element_text(cell);
    let tokens = text.split_whitespace().collect::<Vec<_>>();
    let label_at = tokens
        .iter()
        .rposition(|token| *token == "songs" || *token == "song")
        .ok_or_else(|| "a pack row has no song count".to_owned())?;
    let count_at = label_at
        .checked_sub(1)
        .ok_or_else(|| "a pack row has no song count".to_owned())?;
    let song_count = tokens[count_at]
        .replace(',', "")
        .parse::<i32>()
        .ok()
        .filter(|count| *count >= 0)
        .ok_or_else(|| "a pack row has an invalid song count".to_owned())?;
    Ok((tokens[..count_at].join(" "), song_count))
}

fn parse_pack_page(html: &str, base: &str, pack_id: u64) -> Result<PackPage, String> {
    let document = Html::parse_document(html);
    let name = document
        .select(&selector("h1"))
        .next()
        .map(|heading| element_text(&heading))
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("pack {pack_id} has no name"))?;
    let mut publish_time = None;
    let mut song_count = None;
    let mut author = None;
    let info_rows = selector("table.info-table tr");
    let th = selector("th");
    let td = selector("td");
    for row in document.select(&info_rows) {
        let Some(label) = row.select(&th).next().map(|cell| element_text(&cell)) else {
            continue;
        };
        let Some(value) = row.select(&td).next().map(|cell| element_text(&cell)) else {
            continue;
        };
        match label.trim() {
            "Release date" => publish_time = published_time(&value),
            "Songs" => {
                song_count = value
                    .replace(',', "")
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|count| *count >= 0);
            }
            "Author(s)" => author = Some(value).filter(|text| !text.is_empty()),
            _ => {}
        }
    }
    let links = download_links(&document);
    let pack = pack_release(base, pack_id, &name, publish_time, song_count, author);
    let songs = parse_songs(&document, base, pack_id, &name)?;
    Ok(PackPage { pack, links, songs })
}

fn download_links(document: &Html) -> Vec<String> {
    let paragraphs = selector("p");
    let anchors = selector("a[href]");
    let Some(paragraph) = document.select(&paragraphs).find(|paragraph| {
        paragraph
            .select(&anchors)
            .any(|anchor| element_text(&anchor).starts_with("Download"))
    }) else {
        return Vec::new();
    };
    paragraph
        .select(&anchors)
        .map(|anchor| href(&anchor).trim().to_owned())
        .filter(|link| !link.is_empty())
        .collect()
}

fn parse_songs(
    document: &Html,
    base: &str,
    pack_id: u64,
    pack_name: &str,
) -> Result<Vec<Release>, String> {
    let rows = selector("tr");
    let cells = selector("td");
    let links = selector("a[href]");
    let artists = selector("span.song-artist");
    let mut songs = Vec::new();
    let mut seen = HashSet::new();
    for row in document.select(&rows) {
        // A link with `#` goes to a chart of the song.
        let Some((anchor, song_id)) = row
            .select(&links)
            .filter(|anchor| !href(anchor).contains('#'))
            .find_map(|anchor| Some((anchor, id_after(href(&anchor), "/songs/")?)))
        else {
            continue;
        };
        if !seen.insert(song_id) {
            continue;
        }
        // Without the subtitle, which has an element of its own: the title finds the song in the archive.
        let title = anchor
            .children()
            .filter_map(|child| child.value().as_text())
            .map(|text| text.trim())
            .collect::<String>();
        if title.is_empty() {
            return Err(format!("song {song_id} has no title"));
        }
        let row_cells = row.select(&cells).collect::<Vec<_>>();
        if row_cells.len() < 15 {
            return Err(format!("song {song_id} has fewer than fifteen cells"));
        }
        let artist = row_cells[1]
            .select(&artists)
            .next()
            .map(|span| element_text(&span))
            .filter(|text| !text.is_empty());
        let bpm = parse_bpm(&element_text(&row_cells[3]));
        let steps = parse_steps(&row_cells[4..15]);
        let mut steps_types = Vec::new();
        for kind in steps.iter().filter_map(|step| step.steps_type) {
            if !steps_types.contains(&kind) {
                steps_types.push(kind);
            }
        }
        let mut release = Release {
            path: Some(format!("indexers/{ID}/releases/song-{pack_id}-{song_id}")),
            display_name: Some(title),
            r#type: Some(Type::SONG.into()),
            steps_types,
            page_url: Some(page_url(base, &format!("/songs/{song_id}/"))),
            pack_release: Some(format!("indexers/{ID}/releases/pack-{pack_id}")),
            pack_display_name: Some(pack_name.to_owned()),
            artist,
            steps,
            length_seconds: attr_seconds(&row_cells[2]),
            min_bpm: bpm.map(|(min, _)| min),
            max_bpm: bpm.map(|(_, max)| max),
            ..Release::default()
        };
        fill_levels(&mut release);
        songs.push(release);
    }
    if songs.is_empty() {
        return Err(format!("pack {pack_id} has no songs"));
    }
    Ok(songs)
}

fn attr_seconds(cell: &ElementRef<'_>) -> Option<i32> {
    let span = cell.select(&selector("span[data-sort-key]")).next()?;
    rounded(span.value().attr("data-sort-key")?)
}

fn parse_steps(cells: &[ElementRef<'_>]) -> Vec<Steps> {
    cells
        .iter()
        .zip(STEP_COLUMNS)
        .filter_map(|(cell, &(steps_type, difficulty))| {
            Some(Steps {
                steps_type: Some(steps_type.into()),
                difficulty: Some(difficulty.into()),
                level: Some(level_of(cell)?),
                ..Steps::default()
            })
        })
        .collect()
}

fn level_of(cell: &ElementRef<'_>) -> Option<i32> {
    let anchor = cell.select(&selector("a[href]")).next()?;
    match anchor.value().attr("data-sort-key") {
        Some(level) => rounded(level),
        None => rounded(&element_text(&anchor)),
    }
}

fn pack_release(
    base: &str,
    id: u64,
    name: &str,
    publish_time: Option<Timestamp>,
    song_count: Option<i32>,
    author: Option<String>,
) -> Release {
    Release {
        path: Some(format!("indexers/{ID}/releases/pack-{id}")),
        display_name: Some(name.to_owned()),
        r#type: Some(Type::PACK.into()),
        publish_time: publish_time.into(),
        page_url: Some(page_url(base, &format!("/packs/{id}/"))),
        song_count,
        credit: author,
        ..Release::default()
    }
}

fn published_time(text: &str) -> Option<Timestamp> {
    let date = jiff::civil::Date::strptime("%b %d, %Y", text.trim()).ok()?;
    let time = date
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .ok()?
        .timestamp();
    timestamp(time)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_set_only_from_a_full_day() {
        assert_eq!(
            published_time("Dec 25, 2026").unwrap().seconds,
            1_798_156_800
        );
        assert_eq!(published_time("2012"), None);
        assert_eq!(published_time("not a date"), None);
    }
}
