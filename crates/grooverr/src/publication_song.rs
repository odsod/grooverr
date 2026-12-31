//! `PublicationSongService`: the songs of the catalogue, joined at each read from the saved answers of all sites that are on
//! (ADR-0037).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{
    id::{from_name_alone, sha256},
    text::fold,
};
use grooverr_indexers::{ChartSong, PackCharts, PackList, Plays, Provides, RankingList, Want};
use grooverr_proto::v1::{
    GetPublicationSongRequest, ListPublicationSongsRequest, ListPublicationSongsResponse,
    PublicationSong, PublicationSongService, RankingEntry, Release, indexer::State as IndexerState,
    ranking_entry::Type as EntryType, release::Type as ReleaseType,
};
use rusqlite::Connection;
use serde::Serialize;

use crate::{
    app::App,
    indexer::{self, answer},
    publication::{self, SongPublication},
    release,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Argument, Condition, Field, Function, Kind, Order, Table},
        list,
        page::Page,
        time,
    },
    step_artist,
};

const DISPLAY_NAME: &str = "json_extract(item.value, '$.displayName')";
const ARTIST: &str = "json_extract(item.value, '$.artist')";
const LENGTH_SECONDS: &str = "CAST(json_extract(item.value, '$.lengthSeconds') AS INTEGER)";
const MIN_BPM: &str = "CAST(json_extract(item.value, '$.minBpm') AS REAL)";
const MAX_BPM: &str = "CAST(json_extract(item.value, '$.maxBpm') AS REAL)";
const MIN_LEVEL: &str = "json_extract(item.value, '$.minLevel')";
const MAX_LEVEL: &str = "json_extract(item.value, '$.maxLevel')";
const WEEKLY_PLAY_COUNT: &str = "CAST(json_extract(item.value, '$.weeklyPlayCount') AS INTEGER)";
const ARROWCLOUD_WEEKLY_PLAY_COUNT: &str = "item.value ->> 'arrowcloudWeeklyPlayCount'";
const STEP_ARTISTS: &str = "COALESCE(json_extract(item.value, '$.stepArtists'), '[]')";

const FUNCTIONS: &[Function] = &[
    Function {
        name: "search",
        arguments: [Some(Argument::Folded), None, None],
        sql: "has_words(json_extract(item.value, '$.search'), ?)",
        number: false,
        order: Some((
            "CASE WHEN json_extract(item.value, '$.title') = ? THEN 0 WHEN instr(json_extract(item.value, '$.search'), ?) > 0 THEN 1 ELSE 2 END",
            2,
        )),
    },
    Function {
        name: "in_ranking",
        arguments: [Some(Argument::AnyPath), None, None],
        sql: "EXISTS (SELECT 1 FROM json_each(json_extract(item.value, '$.rankings')) r WHERE json_extract(r.value, '$.ranking') GLOB ?)",
        number: false,
        order: Some((
            "(SELECT MIN(CAST(json_extract(r.value, '$.position') AS INTEGER)) FROM json_each(json_extract(item.value, '$.rankings')) r WHERE json_extract(r.value, '$.ranking') GLOB ?)",
            1,
        )),
    },
];

const fn field(name: &'static str, sql: &'static str, kind: Kind) -> Field {
    Field { name, sql, kind }
}

const TABLE: Table = Table {
    fields: &[
        field("display_name", DISPLAY_NAME, Kind::Text),
        field("artist", ARTIST, Kind::Text),
        field("length_seconds", LENGTH_SECONDS, Kind::Number),
        field("min_bpm", MIN_BPM, Kind::Number),
        field("max_bpm", MAX_BPM, Kind::Number),
        field("min_level", MIN_LEVEL, Kind::Number),
        field("max_level", MAX_LEVEL, Kind::Number),
        field("weekly_play_count", WEEKLY_PLAY_COUNT, Kind::Number),
        field(
            "arrowcloud_weekly_play_count",
            ARROWCLOUD_WEEKLY_PLAY_COUNT,
            Kind::Number,
        ),
        field(
            "repeat",
            "ifnull(json_extract(item.value, '$.repeat'), FALSE)",
            Kind::Flag,
        ),
        field(
            "other_publications",
            "COALESCE(json_extract(item.value, '$.otherPublications'), '[]')",
            Kind::Texts,
        ),
        field(
            "song",
            "json_extract(item.value, '$.song')",
            Kind::Path(Some(("song", "path"))),
        ),
        field(
            "indexers",
            "COALESCE(json_extract(item.value, '$.indexers'), '[]')",
            Kind::Texts,
        ),
        field("step_artists", STEP_ARTISTS, Kind::Texts),
        field(
            "publication",
            "json_extract(item.value, '$.publication')",
            Kind::Path(Some(("publication", "path"))),
        ),
        field(
            "event",
            "json_extract(item.value, '$.event')",
            Kind::Path(Some(("event", "path"))),
        ),
        field(
            "tags",
            "COALESCE(json_extract(item.value, '$.tags'), '[]')",
            Kind::Texts,
        ),
    ],
    functions: FUNCTIONS,
    lists: &[],
};

const ORDERS: &[Order] = &[
    (
        "display_name",
        "json_extract(item.value, '$.displayName') COLLATE NOCASE",
    ),
    (
        "artist",
        "json_extract(item.value, '$.artist') COLLATE NOCASE",
    ),
    (
        "length_seconds",
        "CAST(json_extract(item.value, '$.lengthSeconds') AS INTEGER)",
    ),
    ("weekly_play_count", WEEKLY_PLAY_COUNT),
    ("arrowcloud_weekly_play_count", ARROWCLOUD_WEEKLY_PLAY_COUNT),
];

#[derive(Clone, Serialize)]
struct RankingRef {
    ranking: String,
    position: i32,
}

#[derive(Clone, Serialize)]
struct SongItem<'a> {
    #[serde(flatten)]
    song: PublicationSong,
    indexers: Vec<String>,
    title: String,
    search: String,
    rankings: Vec<RankingRef>,
    publication: &'a str,
    event: Option<&'a str>,
    tags: &'a [String],
}

impl<'a> SongItem<'a> {
    fn new(song: PublicationSong, publication: &'a SongPublication) -> Self {
        let mut indexers = BTreeSet::new();
        for release in &song.releases {
            if let Some((indexer, _)) = release.split_once("/releases/") {
                indexers.insert(indexer.to_owned());
            }
        }
        let mut rankings = Vec::new();
        for entry in &song.ranking_entries {
            let Some(path) = entry.path.as_deref() else {
                continue;
            };
            let Some((ranking, _)) = path.split_once("/entries/") else {
                continue;
            };
            if let Some((indexer, _)) = ranking.split_once("/rankings/") {
                indexers.insert(indexer.to_owned());
            }
            rankings.push(RankingRef {
                ranking: ranking.to_owned(),
                position: entry.position.unwrap_or(0),
            });
        }
        let title = fold(song.display_name.as_deref().unwrap_or_default());
        let artist = fold(song.artist.as_deref().unwrap_or_default());
        let search = format!("{title} {artist}");
        Self {
            song,
            indexers: indexers.into_iter().collect(),
            title,
            search,
            rankings,
            publication: &publication.path,
            event: publication.event.as_deref(),
            tags: &publication.tags,
        }
    }
}

struct Catalogue {
    rows: Vec<SongPublication>,
    by_path: HashMap<String, usize>,
    by_release: HashMap<String, String>,
    /// By the path of an indexer and the ID of the pack there.
    by_site_pack: HashMap<(String, String), String>,
    by_slug: HashMap<String, Vec<usize>>,
}

impl Catalogue {
    fn new(rows: Vec<SongPublication>) -> Self {
        let mut by_path = HashMap::new();
        let mut by_release = HashMap::new();
        let mut by_site_pack = HashMap::new();
        let mut by_slug = HashMap::<String, Vec<usize>>::new();
        for (index, row) in rows.iter().enumerate() {
            by_path.insert(row.path.clone(), index);
            for release in &row.releases {
                by_release.insert(release.clone(), row.path.clone());
            }
            for site_pack in &row.site_packs {
                by_site_pack.insert(site_pack.clone(), row.path.clone());
            }
            by_slug.entry(row.slug.clone()).or_default().push(index);
        }
        Self {
            rows,
            by_path,
            by_release,
            by_site_pack,
            by_slug,
        }
    }

    fn resolve(&self, offer: &SongOffer) -> Option<String> {
        if offer.publication.is_some() {
            return offer.publication.clone();
        }
        if let Some(pack_release) = offer.release.pack_release.as_deref()
            && let Some(path) = self.by_release.get(pack_release)
        {
            return Some(path.clone());
        }
        let name = offer.release.pack_display_name.as_deref()?;
        let candidates = self.by_slug.get(&from_name_alone(name))?;
        let folded = fold(name);
        candidates
            .iter()
            .map(|&index| &self.rows[index])
            .find(|row| row.display_name.as_deref() == Some(name) || row.search == folded)
            .or_else(|| candidates.first().map(|&index| &self.rows[index]))
            .map(|row| row.path.clone())
    }

    fn all_releases(&self) -> Vec<String> {
        self.rows
            .iter()
            .flat_map(|row| row.releases.iter().cloned())
            .collect()
    }
}

struct SiteData {
    path: String,
    newest: PackList,
    searches: Vec<PackList>,
    packs: Vec<Release>,
    rankings: Vec<RankingList>,
    chart_songs: Vec<(String, Vec<ChartSong>)>,
    /// The plays of the charts of each pack that was counted, by its ID and their hashes.
    plays: HashMap<String, HashMap<String, i32>>,
    ready: bool,
}

struct SongOffer {
    site: usize,
    release: Release,
    ranking: Option<(String, RankingEntry)>,
    /// Its pack, if it is known by its ID at the site.
    publication: Option<String>,
    /// The hashes of its charts, with their plays this week if its pack was counted.
    charts: Vec<(String, Option<i32>)>,
}

impl SongOffer {
    fn new(site: usize, release: Release, ranking: Option<(String, RankingEntry)>) -> Option<Self> {
        let song = release.r#type.and_then(|kind| kind.as_known()) == Some(ReleaseType::SONG);
        let named = release
            .display_name
            .as_deref()
            .is_some_and(|name| !name.trim().is_empty());
        (song && named).then_some(Self {
            site,
            release,
            ranking,
            publication: None,
            charts: Vec::new(),
        })
    }

    fn title(&self) -> &str {
        self.release
            .display_name
            .as_deref()
            .unwrap_or_default()
            .trim()
    }

    fn release_path(&self) -> Option<&str> {
        self.release.path.as_deref().filter(|path| !path.is_empty())
    }
}

struct SongBuilder {
    publication: String,
    title_slug: String,
    offers: Vec<SongOffer>,
}

impl SongBuilder {
    fn title(&self) -> &str {
        self.offers[0].title()
    }

    fn artist(&self) -> Option<&str> {
        self.offers
            .iter()
            .find_map(|offer| offer.release.artist.as_deref())
    }

    fn artist_slug(&self) -> Option<String> {
        self.artist().map(from_name_alone)
    }

    fn has_site(&self, site: usize) -> bool {
        self.offers.iter().any(|offer| offer.site == site)
    }

    fn hash_source(&self) -> String {
        if let Some(path) = self.offers.iter().find_map(SongOffer::release_path) {
            return path.to_owned();
        }
        if let Some((path, _)) = self.offers.iter().find_map(|offer| offer.ranking.as_ref()) {
            return path.clone();
        }
        format!("{}\0{}", self.title(), self.artist().unwrap_or_default())
    }
}

fn ranking_offer(entry: &RankingEntry, site: usize) -> Option<SongOffer> {
    if entry.r#type.and_then(|kind| kind.as_known()) != Some(EntryType::SONG) {
        return None;
    }
    let path = entry.path.clone().filter(|path| !path.is_empty())?;
    let release = Release {
        display_name: entry.display_name.clone(),
        r#type: Some(ReleaseType::SONG.into()),
        artist: entry.artist.clone(),
        pack_display_name: entry.pack_display_name.clone(),
        ..Release::default()
    };
    SongOffer::new(site, release, Some((path, entry.clone())))
}

fn song_slug(title: &str, artist: Option<&str>) -> String {
    match artist {
        Some(artist) => format!("{}-{}", from_name_alone(title), from_name_alone(artist)),
        None => from_name_alone(title),
    }
}

fn load_sites(conn: &Connection) -> Result<Vec<SiteData>, Error> {
    let mut sites = Vec::new();
    for indexer in indexer::list(conn)? {
        if indexer.enabled != Some(true) {
            continue;
        }
        let Some(path) = indexer.path else {
            continue;
        };
        let Some(info) = indexer::info_of(&path) else {
            continue;
        };
        let newest = answer::saved::<PackList>(conn, &path, answer::NEWEST)?.unwrap_or_default();
        let rankings =
            answer::saved::<Vec<RankingList>>(conn, &path, "rankings")?.unwrap_or_default();
        let chart_songs = if info.gives(Provides::CHARTS) {
            answer::saved_prefix::<PackCharts>(conn, &path, "charts:")?
                .into_iter()
                .map(|(id, charts)| (id, charts.songs))
                .collect()
        } else {
            Vec::new()
        };
        let plays = answer::saved_prefix::<Plays>(conn, &path, "plays:")?
            .into_iter()
            .map(|(id, plays)| {
                let counts = plays.charts.into_iter();
                (
                    id,
                    counts.map(|chart| (chart.hash, chart.play_count)).collect(),
                )
            })
            .collect();
        let searches = answer::saved_prefix::<PackList>(conn, &path, "search:")?
            .into_iter()
            .map(|(_, pack)| pack)
            .collect();
        let state = indexer.state.and_then(|state| state.as_known());
        sites.push(SiteData {
            newest,
            searches,
            packs: Vec::new(),
            rankings,
            chart_songs,
            plays,
            path,
            ready: !matches!(state, Some(IndexerState::SUSPENDED | IndexerState::FAILED)),
        });
    }
    Ok(sites)
}

fn add_all_packs(conn: &Connection, sites: &mut [SiteData]) -> Result<(), Error> {
    for site in sites {
        for (_, pack) in answer::saved_prefix::<PackList>(conn, &site.path, "pack:")? {
            site.packs.extend(pack.releases);
        }
    }
    Ok(())
}

fn add_pack_answers(
    conn: &Connection,
    sites: &mut [SiteData],
    releases: &[String],
) -> Result<(), Error> {
    for path in releases {
        let Some((source, id)) = path.split_once("/releases/") else {
            continue;
        };
        let Some(site) = sites.iter_mut().find(|site| site.path == source) else {
            continue;
        };
        if let Some(pack) = answer::saved::<PackList>(conn, source, &format!("pack:{id}"))? {
            site.packs.extend(pack.releases);
        }
    }
    Ok(())
}

fn load_step_artist_names(conn: &Connection) -> Result<HashMap<String, String>, Error> {
    let mut names = HashMap::new();
    let mut statement = conn.prepare("SELECT slug, step_artist FROM step_artist_name")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (slug, path) = row?;
        names.entry(slug).or_insert(path);
    }
    Ok(names)
}

fn site_offers(index: usize, site: &SiteData, catalogue: &Catalogue) -> Vec<SongOffer> {
    let mut offers = Vec::new();
    let releases = site
        .packs
        .iter()
        .chain(&site.newest.releases)
        .chain(site.searches.iter().flat_map(|search| &search.releases));
    for release in releases {
        if let Some(offer) = SongOffer::new(index, release.clone(), None) {
            offers.push(offer);
        }
    }
    for offer in chart_offers(index, site, catalogue) {
        offers.push(offer);
    }
    for list in &site.rankings {
        offers.extend(
            list.entries
                .iter()
                .filter_map(|entry| ranking_offer(entry, index)),
        );
    }
    offers
}

fn chart_offers(index: usize, site: &SiteData, catalogue: &Catalogue) -> Vec<SongOffer> {
    let mut offers = Vec::new();
    for (id, songs) in &site.chart_songs {
        let site_pack = (site.path.clone(), id.clone());
        let Some(publication) = catalogue.by_site_pack.get(&site_pack) else {
            continue;
        };
        let plays = site.plays.get(id);
        for song in songs {
            let steps = song
                .charts
                .iter()
                .map(|chart| grooverr_proto::v1::release::Steps {
                    steps_type: chart.steps_type.map(Into::into),
                    difficulty: chart.difficulty.map(Into::into),
                    level: chart.level,
                    ..Default::default()
                })
                .collect();
            let release = Release {
                display_name: Some(song.title.clone()),
                r#type: Some(ReleaseType::SONG.into()),
                artist: song.artist.clone(),
                steps,
                ..Release::default()
            };
            if let Some(mut offer) = SongOffer::new(index, release, None) {
                offer.publication = Some(publication.clone());
                // A chart that nobody played is not in the counts.
                let count = |hash| plays.map(|plays| plays.get(hash).copied().unwrap_or(0));
                offer.charts = song
                    .charts
                    .iter()
                    .map(|chart| (chart.hash.clone(), count(&chart.hash)))
                    .collect();
                offers.push(offer);
            }
        }
    }
    offers
}

fn find_builder(
    builders: &[SongBuilder],
    indices: &[usize],
    offer: &SongOffer,
    title: &str,
    artist: Option<&str>,
) -> Option<usize> {
    if let Some(&index) = indices.iter().find(|&&index| {
        builders[index].title_slug == title && builders[index].artist_slug().as_deref() == artist
    }) {
        return Some(index);
    }
    indices
        .iter()
        .copied()
        .find(|&index| builders[index].title_slug == title && !builders[index].has_site(offer.site))
}

struct BuildContext<'a> {
    sites: &'a [SiteData],
    catalogue: &'a Catalogue,
    names: &'a HashMap<String, String>,
    shared: &'a SharedCharts,
}

/// The packs of each chart that is in more than one, the most played first.
type SharedCharts = HashMap<String, Vec<String>>;

fn load_shared_charts(conn: &Connection) -> Result<SharedCharts, Error> {
    let mut statement = conn.prepare(
        "SELECT chart_publication.hash, publication.path FROM chart_publication
            JOIN publication ON publication.path = chart_publication.publication
            WHERE chart_publication.hash IN (SELECT hash FROM chart_publication GROUP BY hash HAVING count(*) > 1)
            ORDER BY publication.value ->> 'arrowcloudWeeklyPlayCount' DESC NULLS LAST, publication.path",
    )?;
    let mut shared = SharedCharts::new();
    for row in statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))? {
        let (hash, publication) = row?;
        shared.entry(hash).or_default().push(publication);
    }
    Ok(shared)
}

fn build_song(
    builder: &SongBuilder,
    path: String,
    pack: Option<&str>,
    context: &BuildContext<'_>,
    library: &mut release::Library<'_>,
) -> Result<Option<PublicationSong>, Error> {
    let mut song = PublicationSong {
        path: Some(path),
        display_name: Some(builder.title().to_owned()),
        artist: builder.artist().map(ToOwned::to_owned),
        ..PublicationSong::default()
    };
    song.steps = builder
        .offers
        .iter()
        .find_map(|offer| (!offer.release.steps.is_empty()).then(|| offer.release.steps.clone()))
        .unwrap_or_default();
    for offer in &builder.offers {
        if let Some(credit) = offer.release.credit.as_deref() {
            let found = step_artist::named_by(credit, context.names);
            if !found.is_empty() {
                song.step_artists = found;
                break;
            }
        }
    }
    song.length_seconds = builder
        .offers
        .iter()
        .find_map(|offer| offer.release.length_seconds.filter(|seconds| *seconds >= 0));
    if let Some((min, max)) = song_tempos(&builder.offers) {
        song.min_bpm = Some(min);
        song.max_bpm = Some(max);
    }
    song.release_preview = song_preview(&builder.offers, context.sites);
    if let Some((min, max)) = song_levels(&builder.offers) {
        song.min_level = Some(min);
        song.max_level = Some(max);
    }
    let Some(publication) = context
        .catalogue
        .by_path
        .get(&builder.publication)
        .map(|&index| &context.catalogue.rows[index])
    else {
        return Ok(None);
    };
    let mut releases = song_releases(&builder.offers);
    if releases.is_empty() {
        releases.clone_from(&publication.releases);
    }
    if releases.is_empty() {
        return Ok(None);
    }
    song.releases = releases;
    let charts = builder
        .offers
        .iter()
        .flat_map(|offer| &offer.charts)
        .map(|(hash, plays)| (hash, *plays))
        .collect::<BTreeMap<_, _>>();
    song.weekly_play_count = charts.values().copied().sum::<Option<i32>>();
    if charts.is_empty() {
        song.weekly_play_count = None;
    }
    song.arrowcloud_weekly_play_count = song.weekly_play_count;
    for hash in charts.keys() {
        let packs = context.shared.get(*hash).map_or(&[][..], Vec::as_slice);
        if packs
            .first()
            .is_some_and(|first| *first != publication.path)
        {
            song.repeat = Some(true);
        }
        for other in packs {
            if *other != publication.path && !song.other_publications.contains(other) {
                song.other_publications.push(other.clone());
            }
        }
    }
    let mut seen = HashSet::new();
    for offer in &builder.offers {
        let Some((entry_path, entry)) = &offer.ranking else {
            continue;
        };
        if !seen.insert(entry_path.clone()) {
            continue;
        }
        let mut entry = entry.clone();
        entry.pack = None;
        entry.song = None;
        song.ranking_entries.push(entry);
    }
    if let Some(pack) = pack {
        let title = song.display_name.clone().unwrap_or_default();
        let artist = song.artist.clone();
        song.song = library.song_by_name(pack, &title, artist.as_deref())?;
    }
    Ok(Some(song))
}

fn song_tempos(offers: &[SongOffer]) -> Option<(f64, f64)> {
    offers.iter().find_map(|offer| {
        let min = offer
            .release
            .min_bpm
            .filter(|bpm| bpm.is_finite() && *bpm >= 0.0)?;
        let max = offer
            .release
            .max_bpm
            .filter(|bpm| bpm.is_finite() && *bpm >= 0.0)?;
        (min <= max).then_some((min, max))
    })
}

fn song_preview(offers: &[SongOffer], sites: &[SiteData]) -> Option<String> {
    let previews = offers
        .iter()
        .filter_map(|offer| {
            if offer.release.has_preview != Some(true) {
                return None;
            }
            Some((offer.site, format!("{}/preview", offer.release_path()?)))
        })
        .collect::<Vec<_>>();
    previews
        .iter()
        .find(|(site, _)| sites[*site].ready)
        .or_else(|| previews.first())
        .map(|(_, path)| path.clone())
}

fn song_levels(offers: &[SongOffer]) -> Option<(i32, i32)> {
    let exact = offers
        .iter()
        .find_map(|offer| level_range(&offer.release.steps));
    let range = offers.iter().find_map(|offer| {
        let min = offer.release.min_level?;
        let max = offer.release.max_level?;
        (min >= 0 && max >= min).then_some((min, max))
    });
    exact.or(range)
}

fn song_releases(offers: &[SongOffer]) -> Vec<String> {
    let mut releases = Vec::new();
    for path in offers.iter().filter_map(SongOffer::release_path) {
        if !releases.iter().any(|known| known == path) {
            releases.push(path.to_owned());
        }
    }
    releases
}

fn join(
    sites: &[SiteData],
    catalogue: &Catalogue,
    names: &HashMap<String, String>,
    shared: &SharedCharts,
    library: &mut release::Library<'_>,
) -> Result<Vec<PublicationSong>, Error> {
    let mut builders = Vec::<SongBuilder>::new();
    let mut by_publication = HashMap::<String, Vec<usize>>::new();
    for (index, site) in sites.iter().enumerate() {
        for offer in site_offers(index, site, catalogue) {
            let Some(publication) = catalogue.resolve(&offer) else {
                continue;
            };
            let title = from_name_alone(offer.title());
            let artist = offer.release.artist.as_deref().map(from_name_alone);
            let indices = by_publication.entry(publication.clone()).or_default();
            if let Some(index) = find_builder(&builders, indices, &offer, &title, artist.as_deref())
            {
                builders[index].offers.push(offer);
                continue;
            }
            indices.push(builders.len());
            builders.push(SongBuilder {
                publication,
                title_slug: title,
                offers: vec![offer],
            });
        }
    }
    let context = BuildContext {
        sites,
        catalogue,
        names,
        shared,
    };
    let mut duplicates = HashMap::<(String, String), usize>::new();
    let mut songs = Vec::with_capacity(builders.len());
    for builder in builders {
        let base = song_slug(builder.title(), builder.artist());
        let count = duplicates
            .entry((builder.publication.clone(), base.clone()))
            .or_default();
        let slug = if *count == 0 {
            base.clone()
        } else {
            let source = builder.hash_source();
            format!("{base}-{}", &sha256(source.as_bytes())[..6])
        };
        *count += 1;
        let path = format!("{}/songs/{slug}", builder.publication);
        let pack = catalogue
            .by_path
            .get(&builder.publication)
            .map(|&index| &catalogue.rows[index])
            .and_then(|row| row.pack.as_deref())
            .map(ToOwned::to_owned);
        songs.extend(build_song(
            &builder,
            path,
            pack.as_deref(),
            &context,
            library,
        )?);
    }
    Ok(songs)
}

fn level_range(steps: &[grooverr_proto::v1::release::Steps]) -> Option<(i32, i32)> {
    let mut levels = steps
        .iter()
        .filter_map(|steps| steps.level)
        .filter(|level| *level >= 0);
    let first = levels.next()?;
    Some(levels.fold((first, first), |(min, max), level| {
        (min.min(level), max.max(level))
    }))
}

fn published_songs(
    conn: &Connection,
    rows: Vec<SongPublication>,
) -> Result<Vec<PublicationSong>, Error> {
    let catalogue = Catalogue::new(rows);
    let mut sites = load_sites(conn)?;
    let releases = catalogue.all_releases();
    add_pack_answers(conn, &mut sites, &releases)?;
    let names = load_step_artist_names(conn)?;
    let shared = load_shared_charts(conn)?;
    let mut library = release::Library::new(conn)?;
    join(&sites, &catalogue, &names, &shared, &mut library)
}

fn get(conn: &Connection, path: &str) -> Result<PublicationSong, Error> {
    let publication_path = path
        .rsplit_once("/songs/")
        .map(|(publication, _)| publication)
        .ok_or_else(|| error::not_found(path))?;
    let rows = publication::song_publications(conn, Some(publication_path))?;
    if rows.is_empty() {
        return Err(error::not_found(path));
    }
    published_songs(conn, rows)?
        .into_iter()
        .find(|song| song.path.as_deref() == Some(path))
        .ok_or_else(|| error::not_found(path))
}

fn enabled_release_targets(conn: &Connection) -> Result<Vec<String>, Error> {
    Ok(indexer::list(conn)?
        .into_iter()
        .filter_map(|indexer| release::release_parent(&indexer))
        .collect())
}

fn list(
    conn: &Connection,
    parent: &str,
    condition: &Condition,
    order_by: &str,
    page: &Page,
    mut unreachable: Vec<String>,
) -> Result<ListPublicationSongsResponse, Error> {
    let only = (parent != "publications/-").then_some(parent);
    let rows = publication::song_publications(conn, only)?;
    if only.is_some() && rows.is_empty() {
        return Err(error::not_found(parent));
    }
    let catalogue = Catalogue::new(rows);
    let mut sites = load_sites(conn)?;
    if let Some(ranking) = condition.ranking.as_deref()
        && !sites.iter().any(|site| {
            site.rankings
                .iter()
                .any(|list| list.ranking.path.as_deref() == Some(ranking))
        })
    {
        return Err(error::not_found(ranking));
    }
    if only.is_some() {
        let releases = catalogue.all_releases();
        add_pack_answers(conn, &mut sites, &releases)?;
    } else {
        add_all_packs(conn, &mut sites)?;
    }
    let names = load_step_artist_names(conn)?;
    let shared = load_shared_charts(conn)?;
    let mut library = release::Library::new(conn)?;
    let songs = join(&sites, &catalogue, &names, &shared, &mut library)?;
    unreachable.sort();
    unreachable.dedup();
    let items = songs
        .into_iter()
        .map(|song| {
            let row = song
                .path
                .as_deref()
                .and_then(|path| path.rsplit_once("/songs/"))
                .and_then(|(publication, _)| catalogue.by_path.get(publication))
                .map(|&index| &catalogue.rows[index]);
            Some(SongItem::new(song, row?))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| error::not_found(parent))?;
    let found = list::read(conn, &items, condition, order_by, ORDERS, page)?;
    Ok(ListPublicationSongsResponse {
        results: found.results.into_iter().map(|item| item.song).collect(),
        next_page_token: found.next_token,
        total_size: found.total_size,
        unreachable,
        ..ListPublicationSongsResponse::default()
    })
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl PublicationSongService for App {
    async fn get_publication_song(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetPublicationSongRequest>,
    ) -> ServiceResult<PublicationSong> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_publication_songs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListPublicationSongsRequest>,
    ) -> ServiceResult<ListPublicationSongsResponse> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let caller = Caller::of(&ctx).clone();
        let filter_text = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&parent, &filter_text, &order_by],
        )?;
        let since = time::before_now(self.config.site_cache);
        let condition = self
            .db
            .read({
                let filter_text = filter_text.clone();
                move |conn| filter::compile(conn, &TABLE, &caller, Some(&filter_text))
            })
            .await?;
        // The songs of one pack are only from the sites that have it.
        let mut unreachable = Vec::new();
        if parent == "publications/-" {
            unreachable = self
                .db
                .read(move |conn| publication::unreachable(conn, &since))
                .await?;
            if let Some(words) = condition.search.as_deref() {
                let targets = self.db.read(enabled_release_targets).await?;
                let (_, failed) = release::ask_all(self, &targets, Want::Search(words)).await?;
                unreachable.extend(failed);
            }
        } else {
            let (entry, enabled) = self
                .db
                .read({
                    let parent = parent.clone();
                    move |conn| {
                        let entry = publication::song_publications(conn, Some(&parent))?
                            .into_iter()
                            .next();
                        let enabled = indexer::list(conn)?
                            .into_iter()
                            .filter(|indexer| indexer.enabled == Some(true))
                            .filter_map(|indexer| indexer.path)
                            .collect::<HashSet<_>>();
                        Ok((entry, enabled))
                    }
                })
                .await?;
            let Some(entry) = entry else {
                return Err(error::not_found(&parent).into());
            };
            let work = entry
                .releases
                .into_iter()
                .filter_map(move |path| {
                    let (indexer_path, release_id) = path.split_once("/releases/")?;
                    enabled
                        .contains(indexer_path)
                        .then(|| (indexer_path.to_owned(), release_id.to_owned()))
                })
                .map(|(indexer_path, release_id)| {
                    let app = self;
                    async move {
                        let targets = [indexer_path];
                        let (_, failed) =
                            release::ask_all(app, &targets, Want::Pack(&release_id)).await?;
                        Ok::<_, Error>(failed)
                    }
                });
            for result in futures_util::future::join_all(work).await {
                unreachable.extend(result?);
            }
        }
        let read =
            move |conn: &Connection| list(conn, &parent, &condition, &order_by, &page, unreachable);
        Response::ok(self.db.read(read).await?)
    }
}
