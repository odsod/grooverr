//! `Zenius-I-vanisher`. It reads HTML pages and downloads zips.

use std::collections::{HashMap, HashSet};

use grooverr_core::steps_type::from_simfile;
use grooverr_proto::v1::{
    Difficulty, Ranking, RankingEntry, Release, StepsType,
    ranking_entry::Type as EntryType,
    release::{Steps, Type},
};
use jiff::{SignedDuration, Timestamp};
use scraper::{ElementRef, Html};

use async_trait::async_trait;

use crate::{
    Failure, Http, Indexer, Info, PackList, Provides, RankingList, Want, element_text, fill_levels,
    href, id_after, number, pack_id_of, page_url, parse_bpm, selector, song_id_of, timestamp,
};

pub(crate) const ID: &str = "zenius-i-vanisher";
const SITE: &str = "https://zenius-i-vanisher.com/v5.2/";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "Zenius-I-vanisher",
    site_url: "https://zenius-i-vanisher.com/",
    base_url: SITE,
    provides: &[Provides::RELEASES, Provides::RANKINGS],
    song_archives: true,
};

pub(crate) struct ZeniusIvanisher(Http);

pub(crate) fn new(http: Http) -> Box<dyn Indexer> {
    Box::new(ZeniusIvanisher(http))
}

#[async_trait]
impl Indexer for ZeniusIvanisher {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        let http = &self.0;
        let html = page(http, "/simfiles.php?category=latest-user").await?;
        parse_latest(&html, http.base(), Timestamp::now())
            .map(|_| ())
            .map_err(Failure::Changed)
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        let http = &self.0;
        let releases: Vec<Release> = (match want {
            Want::Newest => {
                let html = page(http, "/simfiles.php?category=latest-user").await?;
                parse_latest(&html, http.base(), Timestamp::now()).map_err(Failure::Changed)
            }
            Want::Search(words) => search(http, words).await,
            Want::Pack(release_id) => {
                let id = pack_id_of(release_id).ok_or(Failure::NotFound)?;
                let path = format!("/viewsimfilecategory.php?categoryid={id}");
                let html = page(http, &path).await?;
                let category = parse_category(&html, http.base(), id).map_err(Failure::Changed)?;
                Ok(category.songs)
            }
            Want::AllPacks => {
                let html = page(http, "/simfiles.php?category=simfiles").await?;
                let categories = parse_listing(&html).map_err(Failure::Changed)?;
                Ok(categories
                    .into_iter()
                    .map(|category| {
                        pack_release(http.base(), category.id, &category.name, None, None)
                    })
                    .collect())
            }
        })?;
        Ok(PackList::from(releases))
    }

    async fn get(&self, release_id: &str) -> Result<Release, Failure> {
        let http = &self.0;
        if let Some(id) = pack_id_of(release_id) {
            let path = format!("/viewsimfilecategory.php?categoryid={id}");
            let html = page(http, &path).await?;
            let category = parse_category(&html, http.base(), id).map_err(Failure::Changed)?;
            return Ok(pack_release(
                http.base(),
                id,
                &category.name,
                category.size_bytes,
                i32::try_from(category.songs.len()).ok(),
            ));
        }
        if let Some(id) = song_id_of(release_id) {
            let path = format!("/viewsimfile.php?simfileid={id}");
            let html = page(http, &path).await?;
            return parse_song(&html, http.base(), id).map_err(Failure::Changed);
        }
        Err(Failure::NotFound)
    }

    async fn rankings(&self) -> Result<Vec<RankingList>, Failure> {
        let http = &self.0;
        let mut lists = Vec::new();
        for (id, display_name) in [(TOP_OFFICIAL, "Official songs"), (TOP_USER, "User songs")] {
            let path = format!("/simfiles.php?category={id}");
            let html = page(http, &path).await?;
            let (entries, releases) = parse_top(&html, id).map_err(Failure::Changed)?;
            let ranking = Ranking {
            path: Some(format!("indexers/{ID}/rankings/{id}")),
            display_name: Some(display_name.to_owned()),
            description: Some(
                "Simfiles in the order of downloads on zenius-i-vanisher.com. The score is the number of downloads on the site."
                    .to_owned(),
            ),
            entry_type: Some(EntryType::SONG.into()),
            entry_count: Some(number(entries.len())),
            page_url: Some(format!("{SITE}simfiles.php?category={id}")),
            ..Ranking::default()
        };
            lists.push(RankingList {
                ranking,
                entries,
                levels: std::collections::HashMap::new(),
                releases,
                ..RankingList::default()
            });
        }
        Ok(lists)
    }

    async fn download(&self, release: &Release) -> Result<crate::Download, Failure> {
        let http = &self.0;
        let release_id = crate::release_id(release).ok_or(Failure::NotFound)?;
        let (path, is_pack) = if let Some(id) = pack_id_of(release_id) {
            (format!("/download.php?type=ddrpack&categoryid={id}"), true)
        } else if let Some(id) = song_id_of(release_id) {
            (
                format!("/download.php?type=ddrsimfile&simfileid={id}"),
                false,
            )
        } else {
            return Err(Failure::NotFound);
        };
        match http.download_url(&http.page_url(&path)).await {
            Err(Failure::UnsupportedLink(_)) if is_pack => Err(Failure::NoArchive),
            download => download,
        }
    }
}

const TOP_OFFICIAL: &str = "top-official";
const TOP_USER: &str = "top-user";
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;

async fn page(http: &Http, path: &str) -> Result<String, Failure> {
    http.get_text(path, MAX_PAGE_BYTES).await
}

async fn search(http: &Http, words: &str) -> Result<Vec<Release>, Failure> {
    let mut releases = Vec::new();
    let mut seen = HashSet::new();
    for (field, other) in [("songtitle", "songartist"), ("songartist", "songtitle")] {
        let fields = [(field, words.to_owned()), (other, String::new())];
        let html = http
            .post_form("/simfiles_search_ajax.php", &fields, MAX_PAGE_BYTES)
            .await?;
        for release in parse_search(&html, http.base()).map_err(Failure::Changed)? {
            if seen.insert(release.path.clone().unwrap_or_default()) {
                releases.push(release);
            }
        }
    }
    let html = page(http, "/simfiles.php?category=simfiles").await?;
    let needle = words.to_lowercase();
    for category in parse_listing(&html).map_err(Failure::Changed)? {
        if !category.name.to_lowercase().contains(&needle) {
            continue;
        }
        let release = pack_release(http.base(), category.id, &category.name, None, None);
        if seen.insert(release.path.clone().unwrap_or_default()) {
            releases.push(release);
        }
    }
    Ok(releases)
}

#[derive(Debug, Clone)]
struct Category {
    name: String,
    size_bytes: Option<i64>,
    songs: Vec<Release>,
}

#[derive(Debug, Clone)]
struct ListedCategory {
    id: u64,
    name: String,
}

fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn release_path(kind: &str, id: u64) -> String {
    format!("indexers/{ID}/releases/{kind}-{id}")
}

fn category_link(anchors: &[ElementRef<'_>]) -> Option<(u64, Option<String>)> {
    anchors.iter().find_map(|anchor| {
        let id = id_after(href(anchor), "viewsimfilecategory.php?categoryid=")?;
        let name = element_text(anchor);
        Some((id, (!name.is_empty()).then_some(name)))
    })
}

struct SongInfo {
    id: u64,
    name: String,
    artist: Option<String>,
}

fn row_simfile(anchors: &[ElementRef<'_>], what: &str) -> Result<Option<SongInfo>, String> {
    let Some(simfile) = anchors
        .iter()
        .find(|anchor| has_href(anchor, "viewsimfile.php?simfileid="))
    else {
        return Ok(None);
    };
    let id = id_after(href(simfile), "viewsimfile.php?simfileid=")
        .ok_or_else(|| format!("a {what} row has no song ID"))?;
    let title_attr = simfile
        .value()
        .attr("title")
        .ok_or_else(|| format!("song {id} has no title"))?;
    let (name, artist) = title_artist(&element_text(simfile), title_attr)?;
    Ok(Some(SongInfo { id, name, artist }))
}

/// The packs that changed last, and then the songs that changed them. The site has no list of new packs.
fn parse_latest(html: &str, base: &str, now: Timestamp) -> Result<Vec<Release>, String> {
    let document = Html::parse_document(html);
    let rows = selector("tr");
    let cells = selector("td");
    let links = selector("a[href]");
    let mut packs = Vec::new();
    let mut songs = Vec::new();
    let mut seen = HashSet::new();
    let mut seen_packs = HashSet::new();
    for row in document.select(&rows) {
        let anchors = row.select(&links).collect::<Vec<_>>();
        let Some(song) = row_simfile(&anchors, "latest")? else {
            continue;
        };
        if !seen.insert(song.id) {
            continue;
        }
        let (category, pack_name) =
            category_link(&anchors).ok_or_else(|| format!("song {} has no category", song.id))?;
        let age = row.select(&cells).last().map(|cell| element_text(&cell));
        let publish_time = age.and_then(|age| time_of_age(&age, now));
        // The newest song comes first, so its time is the time of the pack.
        if let Some(name) = &pack_name
            && seen_packs.insert(category)
        {
            packs.push(Release {
                publish_time: publish_time.clone().into(),
                ..pack_release(base, category, name, None, None)
            });
        }
        songs.push(Release {
            publish_time: publish_time.into(),
            ..song_release(base, song, category, pack_name.as_deref(), Vec::new())
        });
    }
    if songs.is_empty() {
        return Err("the latest page has no songs".to_owned());
    }
    packs.extend(songs);
    Ok(packs)
}

/// The time of an age such as `1.4 days ago`. Not set if it is written in another way.
fn time_of_age(age: &str, now: Timestamp) -> Option<buffa_types::google::protobuf::Timestamp> {
    let (count, unit) = age.strip_suffix(" ago")?.split_once(' ')?;
    let seconds = match unit.trim_end_matches('s') {
        "second" => 1.0,
        "minute" => 60.0,
        "hour" => 3600.0,
        "day" => 86_400.0,
        "week" => 7.0 * 86_400.0,
        _ => return None,
    };
    let age = SignedDuration::try_from_secs_f64(count.parse::<f64>().ok()? * seconds).ok()?;
    timestamp(now.checked_sub(age).ok()?)
}

type Releases = HashMap<String, Vec<String>>;

fn parse_top(html: &str, ranking: &str) -> Result<(Vec<RankingEntry>, Releases), String> {
    let document = Html::parse_document(html);
    let rows = selector("tr");
    let cells = selector("td");
    let links = selector("a[href]");
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut releases = HashMap::new();
    for row in document.select(&rows) {
        let anchors = row.select(&links).collect::<Vec<_>>();
        let Some(song) = row_simfile(&anchors, "top")? else {
            continue;
        };
        if !seen.insert(song.id) {
            continue;
        }
        let (_, pack_name) =
            category_link(&anchors).ok_or_else(|| format!("song {} has no category", song.id))?;
        let pack_name =
            pack_name.ok_or_else(|| format!("song {} has no category name", song.id))?;
        let downloads = row
            .select(&cells)
            .last()
            .map(|cell| element_text(&cell))
            .and_then(|text| text.replace(',', "").parse::<f64>().ok())
            .filter(|value| value.is_finite() && *value >= 0.0)
            .ok_or_else(|| format!("song {} has no download count", song.id))?;
        let path = format!("indexers/{ID}/rankings/{ranking}/entries/{}", song.id);
        releases.insert(path.clone(), vec![release_path("song", song.id)]);
        entries.push(RankingEntry {
            path: Some(path),
            display_name: Some(song.name),
            r#type: Some(EntryType::SONG.into()),
            position: Some(number(entries.len() + 1)),
            score: Some(downloads),
            artist: song.artist,
            pack_display_name: Some(pack_name),
            ..RankingEntry::default()
        });
    }
    if entries.is_empty() {
        return Err(format!("the {ranking} page has no simfiles"));
    }
    Ok((entries, releases))
}

fn parse_search(html: &str, base: &str) -> Result<Vec<Release>, String> {
    let document = Html::parse_document(html);
    let has_heading = document
        .select(&selector("h2"))
        .any(|heading| element_text(&heading) == "Search Results");
    if !has_heading {
        return Err("the search answer has no results heading".to_owned());
    }
    let rows = selector("tr");
    let cells = selector("td");
    let links = selector("a[href]");
    let mut releases = Vec::new();
    let mut seen = HashSet::new();
    for row in document.select(&rows) {
        let anchors = row.select(&links).collect::<Vec<_>>();
        let Some(song) = row_simfile(&anchors, "search")? else {
            continue;
        };
        let row_cells = row.select(&cells).collect::<Vec<_>>();
        if row_cells.len() < 4 {
            return Err(format!("song {} has too few cells", song.id));
        }
        let sp = element_text(&row_cells[1]);
        let dp = element_text(&row_cells[2]);
        let mut steps = parse_levels(&sp, StepsType::DANCE_SINGLE);
        steps.extend(parse_levels(&dp, StepsType::DANCE_DOUBLE));
        let (category, pack_name) =
            category_link(&anchors).ok_or_else(|| format!("song {} has no category", song.id))?;
        if seen.insert(song.id) {
            releases.push(song_release(
                base,
                song,
                category,
                pack_name.as_deref(),
                steps,
            ));
        }
    }
    Ok(releases)
}

fn parse_listing(html: &str) -> Result<Vec<ListedCategory>, String> {
    let document = Html::parse_document(html);
    let options = selector("option[value]");
    let mut categories = Vec::new();
    let mut seen = HashSet::new();
    for option in document.select(&options) {
        let Some(value) = option.value().attr("value") else {
            continue;
        };
        let Ok(id) = value.trim().parse::<u64>() else {
            continue;
        };
        if id == 0 || !seen.insert(id) {
            continue;
        }
        let name = element_text(&option);
        if name.is_empty() {
            continue;
        }
        categories.push(ListedCategory { id, name });
    }
    if categories.is_empty() {
        return Err("the category page has no categories".to_owned());
    }
    Ok(categories)
}

fn parse_category(html: &str, base: &str, id: u64) -> Result<Category, String> {
    let document = Html::parse_document(html);
    let heading = document
        .select(&selector("h1"))
        .next()
        .map(|element| element_text(&element))
        .filter(|text| !text.is_empty())
        .ok_or_else(|| "the category page has no name".to_owned())?;
    let links = selector("a[href]");
    let mut size_bytes = None;
    for anchor in document.select(&links) {
        if has_href(&anchor, "download.php?type=ddrpack") {
            size_bytes = size_in_title(anchor.value().attr("title"));
            break;
        }
    }
    let rows = selector("tr");
    let mut songs = Vec::new();
    let mut seen = HashSet::new();
    for row in document.select(&rows) {
        let anchors = row.select(&links).collect::<Vec<_>>();
        let Some(song) = row_simfile(&anchors, "category")? else {
            continue;
        };
        if !seen.insert(song.id) {
            continue;
        }
        let steps = anchors.iter().filter_map(chart_link).collect();
        songs.push(song_release(base, song, id, Some(&heading), steps));
    }
    if songs.is_empty() {
        return Err(format!("category {id} has no songs"));
    }
    Ok(Category {
        name: heading,
        size_bytes,
        songs,
    })
}

/// The chart that a link on the page of a pack goes to. The site has `M` or `P` in place of a level for one that is missing or not
/// done, and such a chart is left out.
fn chart_link(anchor: &ElementRef<'_>) -> Option<Step> {
    let value = href(anchor);
    if !value.contains("simfiles_getstepchart.php?simfileid=") {
        return None;
    }
    let steps_type = from_simfile(&query_value(value, "style")?);
    if steps_type == StepsType::STEPS_TYPE_UNKNOWN {
        return None;
    }
    Some(Step {
        steps_type,
        difficulty: difficulty_of(&query_value(value, "difficulty")?)?,
        level: element_text(anchor).parse().ok()?,
    })
}

fn parse_song(html: &str, base: &str, id: u64) -> Result<Release, String> {
    let document = Html::parse_document(html);
    let heading = document
        .select(&selector("h1"))
        .next()
        .map(|element| element_text(&element))
        .filter(|text| !text.is_empty())
        .ok_or_else(|| format!("song {id} has no title"))?;
    let (name, artist) = title_artist("", &heading)?;
    let links = selector("a[href]");
    let anchors = document.select(&links).collect::<Vec<_>>();
    let (category, pack_name) =
        category_link(&anchors).ok_or_else(|| format!("song {id} has no category"))?;
    let rows = selector("tr");
    let cells = selector("td");
    let mut steps = Vec::new();
    let mut bpm = None;
    let mut found_progress = false;
    for row in document.select(&rows) {
        let row_cells = row.select(&cells).collect::<Vec<_>>();
        for index in 0..row_cells.len() {
            let label = element_text(&row_cells[index]);
            if label.eq_ignore_ascii_case("BPM")
                && let Some(value) = row_cells.get(index + 1)
            {
                bpm = parse_bpm(&element_text(value));
            }
            let Some((steps_type, difficulty)) = progress_label(&label) else {
                continue;
            };
            found_progress = true;
            let Some(value) = row_cells.get(index + 1) else {
                continue;
            };
            // Else it says `None`, or that the chart is missing or not done.
            let text = element_text(value);
            let level = text.strip_prefix("Done - Level ");
            let Some(level) = level.and_then(|level| level.parse().ok()) else {
                continue;
            };
            steps.push(Step {
                steps_type,
                difficulty,
                level,
            });
        }
    }
    if !found_progress {
        return Err(format!("song {id} has no progress table"));
    }
    let mut release = song_release(
        base,
        SongInfo { id, name, artist },
        category,
        pack_name.as_deref(),
        steps,
    );
    if let Some((min, max)) = bpm {
        release.min_bpm = Some(min);
        release.max_bpm = Some(max);
    }
    Ok(release)
}

#[derive(Debug, Clone, Copy)]
struct Step {
    steps_type: StepsType,
    difficulty: Difficulty,
    level: i32,
}

fn song_release(
    base: &str,
    song: SongInfo,
    category: u64,
    pack_name: Option<&str>,
    steps: Vec<Step>,
) -> Release {
    let mut steps_types = Vec::new();
    let steps = steps
        .into_iter()
        .map(|step| {
            let kind = step.steps_type.into();
            if !steps_types.contains(&kind) {
                steps_types.push(kind);
            }
            Steps {
                steps_type: Some(step.steps_type.into()),
                difficulty: Some(step.difficulty.into()),
                level: Some(step.level),
                ..Steps::default()
            }
        })
        .collect();
    let mut release = Release {
        path: Some(release_path("song", song.id)),
        display_name: Some(song.name),
        r#type: Some(Type::SONG.into()),
        steps_types,
        page_url: Some(page_url(
            base,
            &format!("/viewsimfile.php?simfileid={}", song.id),
        )),
        pack_release: Some(release_path("pack", category)),
        pack_display_name: pack_name.map(ToOwned::to_owned),
        artist: song.artist,
        steps,
        has_preview: Some(true),
        ..Release::default()
    };
    fill_levels(&mut release);
    release
}

fn pack_release(
    base: &str,
    id: u64,
    name: &str,
    size_bytes: Option<i64>,
    song_count: Option<i32>,
) -> Release {
    Release {
        path: Some(release_path("pack", id)),
        display_name: Some(name.to_owned()),
        r#type: Some(Type::PACK.into()),
        size_bytes,
        page_url: Some(page_url(
            base,
            &format!("/viewsimfilecategory.php?categoryid={id}"),
        )),
        song_count,
        ..Release::default()
    }
}

fn has_href(element: &ElementRef<'_>, part: &str) -> bool {
    href(element).contains(part)
}

fn query_value(href: &str, key: &str) -> Option<String> {
    let query = href.split_once('?')?.1.split('#').next()?;
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name.eq_ignore_ascii_case(key) && !value.is_empty() {
            return Some(value.to_owned());
        }
    }
    None
}

fn title_artist(name: &str, title_attr: &str) -> Result<(String, Option<String>), String> {
    let name = clean(name);
    let attr = clean(title_attr);
    if name.is_empty() && attr.is_empty() {
        return Err("a song has no title".to_owned());
    }
    if !name.is_empty()
        && let Some(rest) = attr
            .strip_prefix(&name)
            .and_then(|rest| rest.strip_prefix(" / "))
    {
        let artist = rest.trim();
        return Ok((name, (!artist.is_empty()).then(|| artist.to_owned())));
    }
    if let Some((title, artist)) = attr.rsplit_once(" / ") {
        let title = if name.is_empty() { title.trim() } else { &name };
        let artist = artist.trim();
        return Ok((
            title.to_owned(),
            (!artist.is_empty()).then(|| artist.to_owned()),
        ));
    }
    let title = if name.is_empty() { attr } else { name };
    Ok((title, None))
}

/// The levels of a search row, such as `2/4/-/8/-/-`. What is not a level is left out.
fn parse_levels(text: &str, steps_type: StepsType) -> Vec<Step> {
    const DIFFICULTIES: &[Difficulty] = &[
        Difficulty::BEGINNER,
        Difficulty::EASY,
        Difficulty::MEDIUM,
        Difficulty::HARD,
        Difficulty::CHALLENGE,
        Difficulty::EDIT,
    ];
    let steps = text.split('/').zip(DIFFICULTIES);
    let steps = steps.filter_map(|(level, difficulty)| {
        Some(Step {
            steps_type,
            difficulty: *difficulty,
            level: level.trim().parse().ok()?,
        })
    });
    steps.collect()
}

fn difficulty_of(value: &str) -> Option<Difficulty> {
    match value.to_ascii_lowercase().as_str() {
        "beginner" => Some(Difficulty::BEGINNER),
        "basic" | "easy" => Some(Difficulty::EASY),
        "difficult" | "medium" => Some(Difficulty::MEDIUM),
        "expert" | "hard" => Some(Difficulty::HARD),
        "challenge" => Some(Difficulty::CHALLENGE),
        "edit" => Some(Difficulty::EDIT),
        _ => None,
    }
}

fn progress_label(value: &str) -> Option<(StepsType, Difficulty)> {
    let (style, difficulty) = value.split_once(' ')?;
    let steps_type = match style {
        "Single" => StepsType::DANCE_SINGLE,
        "Double" => StepsType::DANCE_DOUBLE,
        _ => return None,
    };
    let difficulty = difficulty_of(difficulty)?;
    Some((steps_type, difficulty))
}

fn size_in_title(title: Option<&str>) -> Option<i64> {
    let size = title?.split_once("mb")?.0.trim().parse::<f64>().ok()?;
    if !size.is_finite() || size < 0.0 {
        return None;
    }
    format!("{:.0}", size * 1024.0 * 1024.0).parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATEST: &str = r#"<html><body><table>
        <tr><th colspan="3">Latest User Simfiles</th></tr>
        <tr><th>Name</th><th>Category</th><th>Last Update</th></tr>
        <tr>
            <td><a href="viewsimfile.php?simfileid=101" title="Fred&#039;s Song / A &amp; B">Fred&#039;s Song</a></td>
            <td><a href="viewsimfilecategory.php?categoryid=10">Pack One</a></td>
            <td><span>1.5 days ago</span></td>
        </tr>
    </table></body></html>"#;

    const SEARCH: &str = r#"<div><h2>Search Results</h2></div><div>
        <table><thead>
        <tr><th colspan="4">Official Simfiles</th></tr>
        <tr><th>Name</th><th>SP</th><th>DP</th><th>Category</th></tr>
        </thead><tbody><tr>
            <td><a href="viewsimfile.php?simfileid=101" title="First Song / Artist One">First Song</a></td>
            <td>2/4/6/8/-/-</td>
            <td>-/5/7/-/-/-</td>
            <td><a href="viewsimfilecategory.php?categoryid=10">Pack One</a></td>
        </tr></tbody></table>
    </div>"#;

    const CATEGORY: &str = r#"<html><body><h1>Pack One</h1>
        <input type="hidden" id="simfile-category-id" value="10" />
        <a href="download.php?type=ddrpack&amp;categoryid=10" title="2.50mb - 7 downloads">Download Pack</a>
        <table><tr>
            <td><strong><a href="viewsimfile.php?simfileid=101" title="First Song / Artist One">First Song</a></strong></td>
            <td><a href="simfiles_getstepchart.php?simfileid=101&amp;difficulty=basic&amp;style=dance-single">4</a></td>
            <td><a href="simfiles_getstepchart.php?simfileid=101&amp;difficulty=expert&amp;style=dance-double">9</a></td>
        </tr></table>
    </body></html>"#;

    const SONG: &str = r#"<html><body><h1>First Song / Artist One</h1>
        <a href="viewsimfilecategory.php?categoryid=10">Pack One</a>
        <table>
            <tr><td>BPM</td><td>131-190</td></tr>
            <tr><th colspan="4">Simfile Progress Information</th></tr>
            <tr><td>Single Basic</td><td><span>Done - Level 4</span></td>
                <td>Double Expert</td><td><span>Done - Level 9</span></td></tr>
            <tr><td>Single Beginner</td><td><span>None</span></td>
                <td>Double Basic</td><td><span>None</span></td></tr>
        </table>
    </body></html>"#;

    #[test]
    fn an_age_that_is_written_in_another_way_gives_no_time() {
        for age in ["now", "", "5 moons ago", "some days ago", "NaN days ago"] {
            assert_eq!(time_of_age(age, Timestamp::now()), None, "{age}");
        }
    }

    /// The site has `M` for a chart that is missing, and `P` for one that is not done.
    #[test]
    fn a_chart_without_a_level_is_left_out_of_a_pack() {
        for broken in [
            CATEGORY.replace(">4</a>", "><span>M</span></a>"),
            CATEGORY.replace(">4</a>", ">P</a>"),
            CATEGORY.replace("difficulty=basic&amp;", ""),
            CATEGORY.replace("difficulty=basic&amp;", "difficulty=other&amp;"),
        ] {
            assert_ne!(broken, CATEGORY);
            let category = parse_category(&broken, "http://example.test/v5.2", 10).unwrap();
            let [song] = category.songs.as_slice() else {
                panic!("one song: {category:?}");
            };
            let levels = song.steps.iter().map(|steps| steps.level);
            assert_eq!(levels.collect::<Vec<_>>(), [Some(9)]);
        }
    }

    #[test]
    fn a_missing_chart_is_left_out_of_a_song() {
        let broken = SONG.replace("Done - Level 4", "Missing");
        let song = parse_song(&broken, "http://example.test/v5.2", 101).unwrap();
        let levels = song.steps.iter().map(|steps| steps.level);
        assert_eq!(levels.collect::<Vec<_>>(), [Some(9)]);
    }

    #[test]
    fn a_level_that_is_not_a_number_is_left_out_of_a_search() {
        let steps = parse_levels("2/M/6/-/-/-/7", StepsType::DANCE_SINGLE);
        let levels = steps.iter().map(|steps| steps.level);
        assert_eq!(levels.collect::<Vec<_>>(), [2, 6]);
    }

    #[test]
    fn latest_reads_artist_and_category() {
        let now = "2026-12-29T12:00:00Z".parse().unwrap();
        let releases = parse_latest(LATEST, "http://example.test/v5.2", now).unwrap();
        let [pack, release] = releases.as_slice() else {
            panic!("a pack and its song: {releases:?}");
        };
        assert_eq!(pack.display_name.as_deref(), Some("Pack One"));
        assert_eq!(pack.path, release.pack_release);
        let changed = crate::parse_timestamp("2026-12-28T00:00:00Z");
        for one in [pack, release] {
            assert_eq!(one.publish_time.as_option(), changed.as_ref());
        }
        assert_eq!(release.display_name.as_deref(), Some("Fred's Song"));
        assert_eq!(release.artist.as_deref(), Some("A & B"));
        assert_eq!(
            release.pack_release.as_deref(),
            Some("indexers/zenius-i-vanisher/releases/pack-10")
        );
        assert_eq!(release.pack_display_name.as_deref(), Some("Pack One"));
        assert_eq!(release.has_preview, Some(true));
    }

    #[test]
    fn search_reads_levels_and_category() {
        let releases = parse_search(SEARCH, "http://example.test/v5.2").unwrap();
        assert_eq!(releases.len(), 1);
        let release = &releases[0];
        assert_eq!(release.display_name.as_deref(), Some("First Song"));
        assert_eq!(release.artist.as_deref(), Some("Artist One"));
        assert_eq!(release.pack_display_name.as_deref(), Some("Pack One"));
        assert_eq!(release.min_level, Some(2));
        assert_eq!(release.max_level, Some(8));
        assert_eq!(
            release.pack_release.as_deref(),
            Some("indexers/zenius-i-vanisher/releases/pack-10")
        );
        let mut kinds = Vec::new();
        for kind in &release.steps_types {
            kinds.push(kind.as_known());
        }
        assert_eq!(
            kinds,
            vec![Some(StepsType::DANCE_SINGLE), Some(StepsType::DANCE_DOUBLE)]
        );
        assert_eq!(release.steps.len(), 6);
        assert_eq!(
            release.steps[0]
                .difficulty
                .and_then(|value| value.as_known()),
            Some(Difficulty::BEGINNER)
        );
        assert_eq!(release.steps[0].level, Some(2));
        assert_eq!(
            release.steps[3]
                .difficulty
                .and_then(|value| value.as_known()),
            Some(Difficulty::HARD)
        );
    }

    #[test]
    fn pack_reads_size_and_download_pack() {
        let category = parse_category(CATEGORY, "http://example.test/v5.2", 10).unwrap();
        let pack = pack_release(
            "http://example.test/v5.2",
            10,
            &category.name,
            category.size_bytes,
            i32::try_from(category.songs.len()).ok(),
        );
        assert_eq!(pack.display_name.as_deref(), Some("Pack One"));
        assert_eq!(pack.size_bytes, Some(2_621_440));
        assert_eq!(pack.song_count, Some(1));
        assert_eq!(category.songs.len(), 1);
        assert_eq!(
            category.songs[0].pack_release.as_deref(),
            Some("indexers/zenius-i-vanisher/releases/pack-10")
        );
        assert_eq!(category.songs[0].steps.len(), 2);
        assert_eq!(
            category.songs[0].pack_display_name.as_deref(),
            Some("Pack One")
        );
        assert_eq!(category.songs[0].min_level, Some(4));
        assert_eq!(category.songs[0].max_level, Some(9));
    }

    #[test]
    fn pack_without_download_pack_is_valid() {
        let html = CATEGORY.replace("download.php?type=ddrpack&amp;categoryid=10", "other.php");
        let category = parse_category(&html, "http://example.test/v5.2", 10).unwrap();
        assert_eq!(category.size_bytes, None);
        assert_eq!(category.songs.len(), 1);
    }

    #[test]
    fn song_reads_steps_and_pack_release() {
        let release = parse_song(SONG, "http://example.test/v5.2", 101).unwrap();
        assert_eq!(release.display_name.as_deref(), Some("First Song"));
        assert_eq!(release.artist.as_deref(), Some("Artist One"));
        assert_eq!(release.steps.len(), 2);
        assert_eq!(
            release.pack_release.as_deref(),
            Some("indexers/zenius-i-vanisher/releases/pack-10")
        );
        assert_eq!(release.steps_types.len(), 2);
        assert_eq!(release.pack_display_name.as_deref(), Some("Pack One"));
        assert_eq!(release.min_level, Some(4));
        assert_eq!(release.max_level, Some(9));
        assert_eq!(release.min_bpm, Some(131.0));
        assert_eq!(release.max_bpm, Some(190.0));
        assert_eq!(release.has_preview, Some(true));
    }

    #[test]
    fn search_without_hits_is_empty() {
        let html = r"<div><h2>Search Results</h2></div><div>none</div>";
        assert_eq!(parse_search(html, "http://x").unwrap().len(), 0);
    }

    #[test]
    fn missing_table_is_changed_not_empty() {
        let _ = parse_latest(
            "<html><body>gone</body></html>",
            "http://x",
            Timestamp::now(),
        )
        .unwrap_err();
        let _ = parse_search("<html><body>gone</body></html>", "http://x").unwrap_err();
        let _ = parse_category("<html><body>gone</body></html>", "http://x", 1).unwrap_err();
        let _ = parse_song("<html><body>gone</body></html>", "http://x", 1).unwrap_err();
        let _ = parse_listing("<html><body>gone</body></html>").unwrap_err();
    }

    #[test]
    fn size_that_cannot_be_read_is_left_out() {
        assert_eq!(
            size_in_title(Some("2424.45mb - 1 download")),
            Some(2_542_220_083)
        );
        assert_eq!(size_in_title(Some("unknown")), None);
        assert_eq!(size_in_title(None), None);
    }

    #[test]
    fn helpers_read_ids_and_titles() {
        assert_eq!(
            id_after(
                "viewsimfile.php?simfileid=42&x=1",
                "viewsimfile.php?simfileid="
            ),
            Some(42)
        );
        assert_eq!(query_value("/a?x=1&y=two", "y").as_deref(), Some("two"));
        assert_eq!(crate::percent_encode("a b"), "a%20b");
    }
}
