//! `PublicationSongService`: the songs of the catalogue, joined at each read from the saved answers of all sites that are on
//! (ADR-0037).

use std::collections::{BTreeSet, HashMap, HashSet};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{
    id::{from_name_alone, sha256},
    text::fold,
};
use grooverr_indexers::{PackList, Packs, RankingList, Want};
use grooverr_proto::v1::{
    GetPublicationSongRequest, ListPublicationSongsRequest, ListPublicationSongsResponse,
    PublicationSong, PublicationSongService, RankingEntry, Release,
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

const DISPLAY_NAME: &str = "json_extract(value, '$.displayName')";
const ARTIST: &str = "json_extract(value, '$.artist')";
const LENGTH_SECONDS: &str = "CAST(json_extract(value, '$.lengthSeconds') AS INTEGER)";
const MIN_BPM: &str = "CAST(json_extract(value, '$.minBpm') AS REAL)";
const MAX_BPM: &str = "CAST(json_extract(value, '$.maxBpm') AS REAL)";
const MIN_LEVEL: &str = "(SELECT MIN(CAST(json_extract(step.value, '$.level') AS INTEGER))
    FROM json_each(COALESCE(json_extract(value, '$.steps'), '[]')) step
    WHERE json_extract(step.value, '$.level') IS NOT NULL)";
const MAX_LEVEL: &str = "(SELECT MAX(CAST(json_extract(step.value, '$.level') AS INTEGER))
    FROM json_each(COALESCE(json_extract(value, '$.steps'), '[]')) step
    WHERE json_extract(step.value, '$.level') IS NOT NULL)";
const STEP_ARTISTS: &str = "COALESCE(json_extract(value, '$.stepArtists'), '[]')";

const FUNCTIONS: &[Function] = &[
    Function {
        name: "search",
        arguments: [Some(Argument::Folded), None, None],
        sql: "has_words(json_extract(value, '$.search'), ?)",
        number: false,
        order: Some((
            "CASE WHEN json_extract(value, '$.search') = ? THEN 0 WHEN instr(json_extract(value, '$.search'), ?) > 0 THEN 1 ELSE 2 END",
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
        field(
            "song",
            "json_extract(value, '$.song')",
            Kind::Path(Some(("song", "path"))),
        ),
        field(
            "indexers",
            "COALESCE(json_extract(value, '$.indexers'), '[]')",
            Kind::Texts,
        ),
        field("step_artists", STEP_ARTISTS, Kind::Texts),
    ],
    functions: FUNCTIONS,
    lists: &[],
};

const ORDERS: &[Order] = &[
    (
        "display_name",
        "json_extract(value, '$.displayName') COLLATE NOCASE",
    ),
    ("artist", "json_extract(value, '$.artist') COLLATE NOCASE"),
    (
        "length_seconds",
        "CAST(json_extract(value, '$.lengthSeconds') AS INTEGER)",
    ),
];

#[derive(Clone, Serialize)]
struct RankingRef {
    ranking: String,
    position: i32,
}

#[derive(Clone, Serialize)]
struct SongItem {
    #[serde(flatten)]
    song: PublicationSong,
    indexers: Vec<String>,
    search: String,
    rankings: Vec<RankingRef>,
}

impl SongItem {
    fn new(song: PublicationSong) -> Self {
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
        let search = fold(&format!(
            "{} {}",
            song.display_name.as_deref().unwrap_or_default(),
            song.artist.as_deref().unwrap_or_default()
        ));
        Self {
            song,
            indexers: indexers.into_iter().collect(),
            search,
            rankings,
        }
    }
}

struct Catalogue {
    rows: Vec<SongPublication>,
    by_release: HashMap<String, String>,
    by_slug: HashMap<String, Vec<usize>>,
}

impl Catalogue {
    fn new(rows: Vec<SongPublication>) -> Self {
        let mut by_release = HashMap::new();
        let mut by_slug = HashMap::<String, Vec<usize>>::new();
        for (index, row) in rows.iter().enumerate() {
            for release in &row.releases {
                by_release.insert(release.clone(), row.path.clone());
            }
            by_slug.entry(row.slug.clone()).or_default().push(index);
        }
        Self {
            rows,
            by_release,
            by_slug,
        }
    }

    fn resolve(&self, offer: &SongOffer) -> Option<String> {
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
    song_archives: bool,
}

struct SongOffer {
    site: String,
    release: Release,
    ranking: Option<(String, RankingEntry)>,
}

impl SongOffer {
    fn new(site: &str, release: Release, ranking: Option<(String, RankingEntry)>) -> Option<Self> {
        let song = release.r#type.and_then(|kind| kind.as_known()) == Some(ReleaseType::SONG);
        let named = release
            .display_name
            .as_deref()
            .is_some_and(|name| !name.trim().is_empty());
        (song && named).then(|| Self {
            site: site.to_owned(),
            release,
            ranking,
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

    fn has_site(&self, site: &str) -> bool {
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

fn ranking_offers(list: &RankingList, entry: &RankingEntry, site: &str) -> Vec<SongOffer> {
    if entry.r#type.and_then(|kind| kind.as_known()) != Some(EntryType::SONG) {
        return Vec::new();
    }
    let Some(entry_path) = entry.path.as_deref().filter(|path| !path.is_empty()) else {
        return Vec::new();
    };
    let mut paths = list
        .releases
        .get(entry_path)
        .into_iter()
        .flatten()
        .filter(|path| !path.is_empty())
        .cloned()
        .map(Some)
        .collect::<Vec<_>>();
    if paths.is_empty() {
        paths.push(None);
    }
    paths
        .into_iter()
        .filter_map(|path| {
            let release = Release {
                path,
                display_name: entry.display_name.clone(),
                r#type: Some(ReleaseType::SONG.into()),
                artist: entry.artist.clone(),
                pack_display_name: entry.pack_display_name.clone(),
                ..Release::default()
            };
            SongOffer::new(site, release, Some((entry_path.to_owned(), entry.clone())))
        })
        .collect()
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
        let newest = if info.packs == Packs::None {
            PackList::default()
        } else {
            answer::saved::<PackList>(conn, &path, answer::NEWEST)?.unwrap_or_default()
        };
        let rankings = if info.has_rankings {
            answer::saved::<Vec<RankingList>>(conn, &path, "rankings")?.unwrap_or_default()
        } else {
            Vec::new()
        };
        sites.push(SiteData {
            newest,
            searches: answer::saved_like::<PackList>(conn, &path, "search:%")?,
            packs: Vec::new(),
            rankings,
            path,
            song_archives: info.song_archives,
        });
    }
    Ok(sites)
}

fn add_all_packs(conn: &Connection, sites: &mut [SiteData]) -> Result<(), Error> {
    for site in sites {
        for pack in answer::saved_like::<PackList>(conn, &site.path, "pack:%")? {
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

fn site_offers(site: &SiteData) -> Vec<SongOffer> {
    let mut offers = Vec::new();
    let releases = site
        .packs
        .iter()
        .chain(&site.newest.releases)
        .chain(site.searches.iter().flat_map(|search| &search.releases));
    for release in releases {
        if let Some(offer) = SongOffer::new(&site.path, release.clone(), None) {
            offers.push(offer);
        }
    }
    for list in &site.rankings {
        for entry in &list.entries {
            offers.extend(ranking_offers(list, entry, &site.path));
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
    indices.iter().copied().find(|&index| {
        builders[index].title_slug == title && !builders[index].has_site(&offer.site)
    })
}

fn build_song(
    builder: &SongBuilder,
    path: String,
    pack: Option<&str>,
    archives: &HashMap<String, bool>,
    catalogue: &Catalogue,
    names: &HashMap<String, String>,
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
            let found = step_artist::named_by(credit, names);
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
    for offer in &builder.offers {
        let min = offer
            .release
            .min_bpm
            .filter(|bpm| bpm.is_finite() && *bpm >= 0.0);
        let max = offer
            .release
            .max_bpm
            .filter(|bpm| bpm.is_finite() && *bpm >= 0.0);
        if let (Some(min), Some(max)) = (min, max)
            && min <= max
        {
            song.min_bpm = Some(min);
            song.max_bpm = Some(max);
            break;
        }
    }
    song.release_preview = builder.offers.iter().find_map(|offer| {
        offer
            .release
            .has_preview
            .unwrap_or(false)
            .then(|| offer.release_path())
            .flatten()
            .map(|path| format!("{path}/preview"))
    });
    let mut releases = Vec::new();
    for own_file in [true, false] {
        for offer in builder
            .offers
            .iter()
            .filter(|offer| archives.get(&offer.site).copied().unwrap_or(false) == own_file)
        {
            if let Some(path) = offer.release_path()
                && !releases.iter().any(|known| known == path)
            {
                releases.push(path.to_owned());
            }
        }
    }
    let Some(publication) = catalogue
        .rows
        .iter()
        .find(|row| row.path == builder.publication)
    else {
        return Ok(None);
    };
    for path in &publication.releases {
        if !releases.contains(path) {
            releases.push(path.clone());
        }
    }
    if releases.is_empty() {
        return Ok(None);
    }
    song.releases = releases;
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

fn join(
    sites: &[SiteData],
    catalogue: &Catalogue,
    names: &HashMap<String, String>,
    library: &mut release::Library<'_>,
) -> Result<Vec<PublicationSong>, Error> {
    let mut builders = Vec::<SongBuilder>::new();
    let mut by_publication = HashMap::<String, Vec<usize>>::new();
    let mut skipped = 0_usize;
    for site in sites {
        for offer in site_offers(site) {
            let Some(publication) = catalogue.resolve(&offer) else {
                skipped += 1;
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
    let archives = sites
        .iter()
        .map(|site| (site.path.clone(), site.song_archives))
        .collect::<HashMap<_, _>>();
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
            .rows
            .iter()
            .find(|row| row.path == builder.publication)
            .and_then(|row| row.pack.as_deref())
            .map(ToOwned::to_owned);
        match build_song(
            &builder,
            path,
            pack.as_deref(),
            &archives,
            catalogue,
            names,
            library,
        )? {
            Some(song) => songs.push(song),
            None => skipped += 1,
        }
    }
    if skipped > 0 {
        tracing::warn!(
            skipped,
            "songs without a pack were left out of the catalogue"
        );
    }
    Ok(songs)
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
    let mut library = release::Library::new(conn)?;
    join(&sites, &catalogue, &names, &mut library)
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
    let mut library = release::Library::new(conn)?;
    let songs = join(&sites, &catalogue, &names, &mut library)?;
    let items = songs.into_iter().map(SongItem::new).collect::<Vec<_>>();
    let found = list::read(conn, &items, condition, order_by, ORDERS, page)?;
    unreachable.sort();
    unreachable.dedup();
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
        let mut extra = Vec::new();
        if parent == "publications/-" {
            if let Some(words) = condition.search.as_deref() {
                let targets = self.db.read(enabled_release_targets).await?;
                let (_, unreachable) =
                    release::ask_all(self, &targets, Want::Search(words)).await?;
                extra.extend(unreachable);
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
                        let (_, unreachable) =
                            release::ask_all(app, &targets, Want::Pack(&release_id)).await?;
                        Ok::<_, Error>(unreachable)
                    }
                });
            for result in futures_util::future::join_all(work).await {
                extra.extend(result?);
            }
        }
        let read = move |conn: &Connection| {
            let mut unreachable = publication::unreachable(conn, &since)?;
            unreachable.append(&mut extra);
            list(conn, &parent, &condition, &order_by, &page, unreachable)
        };
        Response::ok(self.db.read(read).await?)
    }
}
