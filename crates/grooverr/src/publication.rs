//! The catalogue of packs, joined from the saved answers of all sites that are on (ADR-0037).

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::{Mutex, PoisonError},
    time::Duration,
};

use buffa_types::google::protobuf::Timestamp;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{
    id::{from_name_alone, sha256},
    text::fold,
};
use grooverr_indexers::{Packs, RankingList, Want};
use grooverr_proto::v1::{
    GetPublicationRequest, Indexer, ListPublicationsRequest, ListPublicationsResponse, Publication,
    PublicationService, RankingEntry, Release, publication::Level,
    ranking_entry::Type as EntryType, release::Type as ReleaseType,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::de::DeserializeOwned;

use crate::{
    app::App,
    indexer::{self, FetchError, answer},
    ranking, release,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table},
        functions,
        page::Page,
        row, time,
    },
};

/// The saved answers of one site that are joined into the catalogue.
#[derive(Debug, Default)]
pub(crate) struct Site {
    /// The full list of packs.
    pub releases: Vec<Release>,
    /// The newest packs, which have dates that some full lists lack. Songs are left out.
    pub newest: Vec<Release>,
    /// The rankings of the site.
    pub rankings: Vec<RankingList>,
}

struct Offer<'a> {
    release: &'a Release,
    publish_time: Option<&'a Timestamp>,
}

struct Ranking<'a> {
    site: usize,
    path: &'a str,
    entry: &'a RankingEntry,
    levels: &'a [Level],
}

struct Builder<'a> {
    slug: String,
    offers: Vec<(usize, Offer<'a>)>,
    rankings: Vec<Ranking<'a>>,
}

impl Builder<'_> {
    fn free(&self, site: usize) -> bool {
        self.offers.iter().all(|(s, _)| *s != site)
    }

    fn name(&self) -> Option<&str> {
        self.offers
            .first()
            .and_then(|(_, offer)| offer.release.display_name.as_deref())
    }

    fn count_matches(&self, count: Option<i32>) -> bool {
        count.is_some()
            && self
                .offers
                .iter()
                .any(|(_, o)| o.release.song_count == count)
    }
}

fn choose(
    builders: &[Builder<'_>],
    candidates: &[usize],
    name: &str,
    count: Option<i32>,
    site: Option<usize>,
) -> Option<usize> {
    let free = candidates
        .iter()
        .copied()
        .filter(|index| site.is_none_or(|site| builders[*index].free(site)))
        .collect::<Vec<_>>();
    let named = free
        .iter()
        .copied()
        .filter(|index| builders[*index].name() == Some(name))
        .collect::<Vec<_>>();
    let same_count = |index: &usize| builders[*index].count_matches(count);
    if named.is_empty() {
        free.iter()
            .copied()
            .find(same_count)
            .or_else(|| free.first().copied())
    } else {
        named
            .iter()
            .copied()
            .find(same_count)
            .or_else(|| named.first().copied())
    }
}

/// Joins the saved releases and rankings of the sites that are on, in the order of `indexer::list`.
///
/// The order decides which site gives each fact and the first release.
#[must_use]
pub(crate) fn join(sites: &[Site]) -> Vec<Publication> {
    let (mut builders, mut by_slug) = (
        Vec::<Builder<'_>>::new(),
        HashMap::<String, Vec<usize>>::new(),
    );
    for (site, source) in sites.iter().enumerate() {
        for offer in pack_offers(source) {
            let release = offer.release;
            let Some(name) = release
                .display_name
                .as_deref()
                .filter(|name| !name.is_empty())
            else {
                continue;
            };
            let base = from_name_alone(name);
            let candidates = by_slug.entry(base.clone()).or_default();
            if let Some(index) = choose(&builders, candidates, name, release.song_count, Some(site))
            {
                builders[index].offers.push((site, offer));
                continue;
            }
            let slug = if candidates.is_empty() {
                base.clone()
            } else {
                let path = release.path.as_deref().unwrap_or(name);
                format!("{base}-{}", &sha256(path.as_bytes())[..6])
            };
            candidates.push(builders.len());
            builders.push(Builder {
                slug,
                offers: vec![(site, offer)],
                rankings: Vec::new(),
            });
        }
    }
    for (site, source) in sites.iter().enumerate() {
        for list in &source.rankings {
            for entry in &list.entries {
                if entry.r#type.and_then(|kind| kind.as_known()) != Some(EntryType::PACK) {
                    continue;
                }
                let Some(name) = entry.display_name.as_deref() else {
                    continue;
                };
                let Some(indices) = by_slug.get(&from_name_alone(name)) else {
                    continue;
                };
                let index =
                    choose(&builders, indices, name, entry.song_count, None).unwrap_or(indices[0]);
                let Some((path, _)) = entry
                    .path
                    .as_deref()
                    .and_then(|path| path.split_once("/entries/"))
                else {
                    continue;
                };
                let levels = entry
                    .path
                    .as_deref()
                    .and_then(|path| list.levels.get(path))
                    .map_or(&[][..], Vec::as_slice);
                builders[index].rankings.push(Ranking {
                    site,
                    path,
                    entry,
                    levels,
                });
            }
        }
    }
    builders.into_iter().map(build).collect()
}

fn pack_offers(site: &Site) -> Vec<Offer<'_>> {
    let dates = site
        .newest
        .iter()
        .filter(|release| is_pack(release) && release.publish_time.is_set())
        .filter_map(|release| Some((release.path.as_deref()?, release.publish_time.as_option()?)))
        .collect::<HashMap<_, _>>();
    let mut seen = HashSet::new();
    site.releases
        .iter()
        .chain(&site.newest)
        .filter_map(|release| {
            let path = release.path.as_deref()?;
            if !is_pack(release) || !seen.insert(path) {
                return None;
            }
            let publish_time = earliest(release.publish_time.as_option(), dates.get(path).copied());
            Some(Offer {
                release,
                publish_time,
            })
        })
        .collect()
}

fn is_pack(release: &Release) -> bool {
    release.r#type.and_then(|kind| kind.as_known()) == Some(ReleaseType::PACK)
}

fn earliest<'a>(
    first: Option<&'a Timestamp>,
    second: Option<&'a Timestamp>,
) -> Option<&'a Timestamp> {
    match (first, second) {
        (Some(first), Some(second)) => Some(
            if (first.seconds, first.nanos) <= (second.seconds, second.nanos) {
                first
            } else {
                second
            },
        ),
        (first, second) => first.or(second),
    }
}

fn build(mut builder: Builder<'_>) -> Publication {
    let mut publication = Publication {
        path: Some(format!("publications/{}", builder.slug)),
        ..Publication::default()
    };
    for (_, offer) in &builder.offers {
        let release = offer.release;
        if publication.display_name.is_none() {
            publication.display_name.clone_from(&release.display_name);
        }
        if publication.song_count.is_none() {
            publication.song_count = release.song_count;
        }
        if let Some(time) =
            earliest(publication.publish_time.as_option(), offer.publish_time).cloned()
        {
            publication.publish_time = Some(time).into();
        }
        if publication.steps_types.is_empty() {
            for kind in &release.steps_types {
                if !publication.steps_types.contains(kind) {
                    publication.steps_types.push(*kind);
                }
            }
        }
    }
    builder
        .rankings
        .sort_by_key(|r| (r.site, r.path, r.entry.position.unwrap_or(i32::MAX)));
    if publication.song_count.is_none() {
        publication.song_count = builder.rankings.iter().find_map(|r| r.entry.song_count);
    }
    if let Some(ranking) = builder.rankings.iter().find(|r| !r.levels.is_empty()) {
        publication.levels = ranking.levels.to_vec();
    }
    publication
        .levels
        .sort_by_key(|level| level.level.unwrap_or(i32::MAX));
    if publication.steps_types.is_empty() {
        for level in &publication.levels {
            if let Some(kind) = level.steps_type
                && !publication.steps_types.contains(&kind)
            {
                publication.steps_types.push(kind);
            }
        }
    }
    // Those with a file come first. The order of the indexers stays inside each group.
    let (mut with_file, mut without_file) = (Vec::new(), Vec::new());
    for (_, offer) in &builder.offers {
        let path = offer.release.path.clone().unwrap_or_default();
        if offer.release.size_bytes.is_some() {
            with_file.push(path);
        } else {
            without_file.push(path);
        }
    }
    with_file.extend(without_file);
    publication.releases = with_file;
    publication.ranking_entries = builder
        .rankings
        .into_iter()
        .map(|r| {
            let mut entry = r.entry.clone();
            entry.pack = None;
            entry
        })
        .collect();
    publication
}

/// Makes the publication tables again from the saved answers, in one transaction.
pub(crate) fn rebuild(conn: &Connection) -> Result<(), Error> {
    let sites = load_sites(conn)?;
    let publications = join(&sites);
    replace(conn, &publications)
}

fn load_sites(conn: &Connection) -> Result<Vec<Site>, Error> {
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
        let releases = saved::<Vec<Release>>(conn, &path, answer::ALL_PACKS)?.unwrap_or_default();
        let newest = if info.packs == Packs::None {
            Vec::new()
        } else {
            saved::<Vec<Release>>(conn, &path, answer::NEWEST)?.unwrap_or_default()
        };
        let rankings = if info.has_rankings {
            saved::<Vec<RankingList>>(conn, &path, "rankings")?.unwrap_or_default()
        } else {
            Vec::new()
        };
        sites.push(Site {
            releases,
            newest,
            rankings,
        });
    }
    Ok(sites)
}

fn saved<T: DeserializeOwned>(
    conn: &Connection,
    indexer: &str,
    query: &str,
) -> Result<Option<T>, Error> {
    let json = conn
        .query_row(
            "SELECT answer FROM site_answer WHERE indexer = ? AND query = ?",
            [indexer, query],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(json.and_then(|json| serde_json::from_str(&json).ok()))
}

fn replace(conn: &Connection, publications: &[Publication]) -> Result<(), Error> {
    conn.execute("DELETE FROM publication_ranking", [])?;
    conn.execute("DELETE FROM publication", [])?;
    let mut insert_publication = conn.prepare_cached(
        "INSERT INTO publication (path, value, search, indexers) VALUES (?, ?, ?, ?)",
    )?;
    let mut insert_ranking = conn.prepare_cached(
        "INSERT OR REPLACE INTO publication_ranking (publication, ranking, position, entry)
            VALUES (?, ?, ?, ?)",
    )?;
    for publication in publications {
        let Some(path) = publication.path.as_deref() else {
            continue;
        };
        let mut stored = publication.clone();
        stored.ranking_entries.clear();
        let value = serde_json::to_string(&stored).map_err(|error| error::internal(&error))?;
        let search = fold(publication.display_name.as_deref().unwrap_or_default());
        let mut indexers = BTreeSet::new();
        for release in &publication.releases {
            if let Some((indexer, _)) = release.split_once("/releases/") {
                indexers.insert(indexer);
            }
        }
        for entry in &publication.ranking_entries {
            if let Some(path) = entry.path.as_deref()
                && let Some((indexer, _)) = path.split_once("/rankings/")
            {
                indexers.insert(indexer);
            }
        }
        let indexers = serde_json::to_string(&indexers.into_iter().collect::<Vec<_>>())
            .map_err(|error| error::internal(&error))?;
        insert_publication.execute(params![path, value, search, indexers])?;
        for entry in &publication.ranking_entries {
            let Some(entry_path) = entry.path.as_deref() else {
                continue;
            };
            let Some((ranking, _)) = entry_path.split_once("/entries/") else {
                continue;
            };
            let json = serde_json::to_string(entry).map_err(|error| error::internal(&error))?;
            insert_ranking.execute(params![path, ranking, entry.position.unwrap_or(0), json])?;
        }
    }
    Ok(())
}

const DISPLAY_NAME: &str = "json_extract(publication.value, '$.displayName')";
const SONG_COUNT: &str = "CAST(json_extract(publication.value, '$.songCount') AS INTEGER)";
const STEPS_TYPES: &str = "COALESCE(json_extract(publication.value, '$.stepsTypes'), '[]')";
const PUBLISH_TIME: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(publication.value, '$.publishTime'))";
const PACKS: &str = "WITH packs AS (SELECT pack.path, pack.folded_name AS name, pack.incomplete, (SELECT count(*) FROM song WHERE song.pack = pack.id) AS song_count FROM pack)";
const PACK: &str = "(SELECT min(packs.path) FROM packs WHERE packs.name = publication.search AND (packs.incomplete = 1 OR packs.song_count = CAST(json_extract(publication.value, '$.songCount') AS INTEGER)))";

const fn field(name: &'static str, sql: &'static str, kind: Kind) -> Field {
    Field { name, sql, kind }
}

const TABLE: Table = Table {
    fields: &[
        field("display_name", DISPLAY_NAME, Kind::Text),
        field("song_count", SONG_COUNT, Kind::Number),
        field("publish_time", PUBLISH_TIME, Kind::Time),
        field("pack", PACK, Kind::Path(Some(("pack", "path")))),
        field("indexers", "publication.indexers", Kind::Texts),
        field(
            "indexers.size()",
            "json_array_length(publication.indexers)",
            Kind::Number,
        ),
        field("steps_types", STEPS_TYPES, Kind::Texts),
        field(
            "steps_types.size()",
            "json_array_length(COALESCE(json_extract(publication.value, '$.stepsTypes'), '[]'))",
            Kind::Number,
        ),
    ],
    functions: functions::PUBLICATION,
    lists: &[],
};

const ORDERS: &[Order] = &[
    (
        "display_name",
        "json_extract(publication.value, '$.displayName') COLLATE NOCASE",
    ),
    ("song_count", SONG_COUNT),
    ("publish_time", PUBLISH_TIME),
];

fn select_sql() -> String {
    format!(
        "{PACKS} SELECT publication.*, {PACK} AS pack,
        COALESCE((SELECT json_group_array(json(entry.entry) ORDER BY entry.ranking, entry.position)
            FROM publication_ranking entry WHERE entry.publication = publication.path), '[]') AS ranking_entries
        FROM publication"
    )
}

fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Publication> {
    let mut publication: Publication = row::json(row, "value")?.unwrap_or_default();
    publication.path = row.get("path")?;
    publication.pack = row.get("pack")?;
    publication.ranking_entries = row::json(row, "ranking_entries")?.unwrap_or_default();
    for entry in &mut publication.ranking_entries {
        entry.pack.clone_from(&publication.pack);
    }
    Ok(publication)
}

/// Reads one publication, with its link to the library.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn get(conn: &Connection, path: &str) -> Result<Publication, Error> {
    conn.query_row(
        &format!("{} WHERE publication.path = ?", select_sql()),
        [path],
        from_row,
    )
    .optional()?
    .ok_or_else(|| error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter_text: &str,
    order_by: &str,
    page: &Page,
    since: &str,
) -> Result<ListPublicationsResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter_text))?;
    let count = format!(
        "{PACKS} SELECT count(*) FROM publication WHERE {}",
        condition.sql
    );
    let explicit = order_by.trim();
    let (order, order_values) = if !explicit.is_empty() {
        (
            filter::order(Some(explicit), "", ORDERS, "", "publication.path"),
            Vec::new(),
        )
    } else if let Some(default) = &condition.order {
        (
            format!("{} ASC, publication.path", default.sql),
            default.values.clone(),
        )
    } else {
        (
            filter::order(None, "-publish_time", ORDERS, "", "publication.path"),
            Vec::new(),
        )
    };
    let limit = page.limit();
    let sql = format!(
        "{} WHERE {} ORDER BY {order} {limit}",
        select_sql(),
        condition.sql
    );
    let found = page.read_ordered(
        conn,
        &count,
        &sql,
        &condition.values,
        &order_values,
        from_row,
    )?;
    Ok(ListPublicationsResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        unreachable: unreachable(conn, since)?,
        ..ListPublicationsResponse::default()
    })
}

fn unreachable(conn: &Connection, since: &str) -> Result<Vec<String>, Error> {
    let mut statement = conn.prepare(
        "SELECT indexer.path, site_answer.query,
            (site_answer.answer IS NOT NULL AND site_answer.read_time > ?
                AND site_answer.read_time > ifnull(indexer.refresh_time, ''))
        FROM indexer LEFT JOIN site_answer ON site_answer.indexer = indexer.path
            AND site_answer.query IN ('all-packs', 'newest', 'rankings')
        WHERE indexer.enabled = 1",
    )?;
    let mut good = HashMap::<String, HashSet<String>>::new();
    let rows = statement.query_map([since], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, bool>(2)?,
        ))
    })?;
    for row in rows {
        let (path, query, is_good) = row?;
        let set = good.entry(path).or_default();
        if is_good && let Some(query) = query {
            set.insert(query);
        }
    }
    let mut found = good
        .into_iter()
        .filter_map(|(path, good)| {
            let info = indexer::info_of(&path)?;
            let missing_packs = info.packs != Packs::None && !good.contains(answer::ALL_PACKS);
            let missing_rankings = info.has_rankings && !good.contains("rankings");
            (missing_packs || missing_rankings).then_some(path)
        })
        .collect::<Vec<_>>();
    found.sort();
    Ok(found)
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl PublicationService for App {
    async fn get_publication(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetPublicationRequest>,
    ) -> ServiceResult<Publication> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_publications(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListPublicationsRequest>,
    ) -> ServiceResult<ListPublicationsResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter_text = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter_text, &order_by],
        )?;
        let since = time::before_now(self.config.site_cache);
        let read =
            move |conn: &Connection| list(conn, &caller, &filter_text, &order_by, &page, &since);
        Response::ok(self.db.read(read).await?)
    }
}

fn fresh_answer<T>(result: Result<answer::Answer<T>, FetchError>) -> Result<bool, Error> {
    match result {
        Ok(answer) => Ok(answer.fresh),
        Err(FetchError::Fault(error)) => Err(error),
        Err(_) => Ok(false),
    }
}

async fn fetch_site(app: &App, indexer: &Indexer) -> Result<bool, Error> {
    let Some(path) = indexer.path.as_deref() else {
        return Ok(false);
    };
    let Some(info) = indexer::info_of(path) else {
        return Ok(false);
    };
    let mut fresh = false;
    if info.packs != Packs::None {
        fresh |= fresh_answer(release::ask_one(app, path, Want::AllPacks).await)?;
        fresh |= fresh_answer(release::ask_one(app, path, Want::Newest).await)?;
    }
    if info.has_rankings {
        fresh |= fresh_answer(ranking::load(app, path, info).await)?;
    }
    Ok(fresh)
}

/// Fetches all sites side by side. Each one writes the tables again when it brought something new.
async fn fetch_sites(app: &App, indexers: Vec<Indexer>) -> Result<(), Error> {
    let work = indexers.into_iter().map(|indexer| {
        let app = app.clone();
        async move {
            if fetch_site(&app, &indexer).await? {
                app.db.write(&Caller::server(), |tx, _| rebuild(tx)).await?;
            }
            Ok::<(), Error>(())
        }
    });
    for done in futures_util::future::join_all(work).await {
        done?;
    }
    Ok(())
}

/// Runs one round of the catalogue worker, and gives how long to wait until an answer gets old.
pub(crate) async fn run(
    app: &App,
    seen: &Mutex<Option<Vec<(String, i32)>>>,
) -> Result<Option<Duration>, Error> {
    let indexers = app
        .db
        .read(indexer::list)
        .await?
        .into_iter()
        .filter(|indexer| indexer.enabled == Some(true))
        .collect::<Vec<_>>();
    let fingerprint = indexers
        .iter()
        .map(|indexer| {
            (
                indexer.path.clone().unwrap_or_default(),
                indexer.priority.unwrap_or(25),
            )
        })
        .collect::<Vec<_>>();
    let changed =
        seen.lock().unwrap_or_else(PoisonError::into_inner).as_ref() != Some(&fingerprint);
    if changed {
        app.db.write(&Caller::server(), |tx, _| rebuild(tx)).await?;
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(fingerprint);
    }
    // To read all pages of a site can take minutes.
    tokio::select! {
        () = app.signals.stop.cancelled() => return Ok(None),
        done = fetch_sites(app, indexers) => done?,
    }
    Ok(Some(next_wait(app).await?))
}

async fn next_wait(app: &App) -> Result<Duration, Error> {
    let since = time::before_now(app.config.site_cache);
    let cache = app.config.site_cache;
    let read = move |conn: &Connection| -> Result<Duration, Error> {
        let oldest = conn.query_row(
            "SELECT MIN(site_answer.read_time) FROM site_answer
                JOIN indexer ON indexer.path = site_answer.indexer
                WHERE indexer.enabled = 1 AND site_answer.query IN ('all-packs', 'newest', 'rankings')
                  AND site_answer.read_time > ? AND site_answer.read_time > ifnull(indexer.refresh_time, '')",
            [&since],
            |row| row.get::<_, Option<String>>(0),
        )?;
        let retry = conn.query_row(
            "SELECT MIN(indexer.retry_time) FROM indexer
                WHERE indexer.enabled = 1 AND indexer.state = 'SUSPENDED'
                  AND indexer.retry_time IS NOT NULL",
            [],
            |row| row.get::<_, Option<String>>(0),
        )?;
        let now = jiff::Timestamp::now();
        let left = |text: Option<String>, add: Duration| {
            text.and_then(|text| text.parse::<jiff::Timestamp>().ok())
                .map_or(Duration::MAX, |at| {
                    let at = at.saturating_add(add).unwrap_or(jiff::Timestamp::MAX);
                    Duration::try_from(at.duration_since(now)).unwrap_or(Duration::ZERO)
                })
        };
        let oldest = left(oldest, cache);
        let retry = left(retry, Duration::ZERO);
        let wait = if oldest == Duration::MAX && retry == Duration::MAX {
            cache
        } else {
            oldest.min(retry)
        };
        Ok(wait.max(Duration::from_secs(1)))
    };
    app.db.read(read).await
}

#[cfg(test)]
mod tests {
    use grooverr_proto::v1::{
        Ranking, StepsType, ranking_entry::Type as EntryType, release::Type as ReleaseType,
    };

    use super::*;

    fn pack(indexer: &str, id: u64, name: &str, count: Option<i32>) -> Release {
        Release {
            path: Some(format!("indexers/{indexer}/releases/pack-{id}")),
            display_name: Some(name.to_owned()),
            r#type: Some(ReleaseType::PACK.into()),
            song_count: count,
            size_bytes: Some(1000),
            ..Release::default()
        }
    }

    fn site(_indexer: &str, releases: Vec<Release>) -> Site {
        Site {
            releases,
            ..Site::default()
        }
    }

    #[test]
    fn one_pack_on_two_sites_is_one_publication() {
        let mut first = pack("stepmania-online", 1, "G. Rosewood", Some(3));
        first.publish_time = Some(Timestamp {
            seconds: 10,
            ..Timestamp::default()
        })
        .into();
        let second = pack("etterna-online", 2, "G. Rosewood!", None);
        let publications = join(&[
            site("stepmania-online", vec![first]),
            site("etterna-online", vec![second]),
        ]);
        assert_eq!(publications.len(), 1);
        let publication = &publications[0];
        assert_eq!(publication.path.as_deref(), Some("publications/g-rosewood"));
        assert_eq!(publication.display_name.as_deref(), Some("G. Rosewood"));
        assert_eq!(publication.song_count, Some(3));
        assert_eq!(
            publication.releases,
            [
                "indexers/stepmania-online/releases/pack-1",
                "indexers/etterna-online/releases/pack-2",
            ]
        );
    }

    #[test]
    fn a_site_with_two_packs_of_one_slug_keeps_them_apart() {
        let first = pack("one", 1, "Same Pack", Some(2));
        let second = pack("one", 2, "Same Pack", Some(5));
        let other = pack("two", 9, "Same Pack", Some(5));
        let publications = join(&[site("one", vec![first, second]), site("two", vec![other])]);
        assert_eq!(publications.len(), 2);
        assert_eq!(
            publications[0].path.as_deref(),
            Some("publications/same-pack")
        );
        assert_eq!(publications[0].song_count, Some(2));
        assert_eq!(
            publications[1].path.as_deref(),
            Some(
                format!(
                    "publications/same-pack-{}",
                    &sha256(b"indexers/one/releases/pack-2")[..6]
                )
                .as_str()
            )
        );
        assert_eq!(publications[1].song_count, Some(5));
        assert_eq!(
            publications[1].releases,
            [
                "indexers/one/releases/pack-2",
                "indexers/two/releases/pack-9",
            ]
        );
    }

    #[test]
    fn the_same_name_and_count_twice_on_a_site_are_two() {
        let publications = join(&[site(
            "one",
            vec![
                pack("one", 1, "Twice", Some(2)),
                pack("one", 2, "Twice", Some(2)),
            ],
        )]);
        assert_eq!(publications.len(), 2);
        assert_eq!(publications[0].path.as_deref(), Some("publications/twice"));
        assert!(
            publications[1]
                .path
                .as_deref()
                .unwrap()
                .starts_with("publications/twice-")
        );
    }

    #[test]
    fn different_counts_on_different_sites_are_one_publication() {
        let publications = join(&[
            site("one", vec![pack("one", 1, "Pack", Some(2))]),
            site("two", vec![pack("two", 2, "Pack", Some(5))]),
        ]);
        assert_eq!(publications.len(), 1);
        assert_eq!(publications[0].song_count, Some(2));
        assert_eq!(publications[0].releases.len(), 2);
    }

    #[test]
    fn facts_come_from_the_first_site_that_knows_them() {
        let mut one = pack("one", 1, "Pack", None);
        one.steps_types = vec![StepsType::DANCE_SINGLE.into()];
        let mut two = pack("two", 2, "Pack", Some(4));
        two.publish_time = Some(Timestamp {
            seconds: 5,
            ..Timestamp::default()
        })
        .into();
        let entry = RankingEntry {
            path: Some("indexers/one/rankings/popular/entries/1".to_owned()),
            display_name: Some("Pack".to_owned()),
            r#type: Some(EntryType::PACK.into()),
            position: Some(1),
            song_count: Some(9),
            ..RankingEntry::default()
        };
        let levels = vec![Level {
            steps_type: Some(StepsType::DANCE_DOUBLE.into()),
            level: Some(9),
            chart_count: Some(3),
            ..Level::default()
        }];
        let mut one_site = site("one", vec![one]);
        one_site.rankings = vec![RankingList {
            ranking: Ranking::default(),
            entries: vec![entry],
            levels: HashMap::from([(
                "indexers/one/rankings/popular/entries/1".to_owned(),
                levels.clone(),
            )]),
        }];
        let publications = join(&[one_site, site("two", vec![two])]);
        let publication = &publications[0];
        assert_eq!(publication.song_count, Some(4));
        assert_eq!(
            publication
                .publish_time
                .as_option()
                .map(|time| time.seconds),
            Some(5)
        );
        assert_eq!(
            publication
                .steps_types
                .iter()
                .filter_map(buffa::EnumValue::as_known)
                .collect::<Vec<_>>(),
            vec![StepsType::DANCE_SINGLE]
        );
        assert_eq!(publication.levels, levels);
        assert_eq!(publication.ranking_entries.len(), 1);
    }

    #[test]
    fn newest_gives_the_date_and_its_packs_count() {
        let mut newest = pack("one", 2, "Newest Only", Some(1));
        newest.publish_time = Some(Timestamp {
            seconds: 7,
            ..Timestamp::default()
        })
        .into();
        let mut song = pack("one", 3, "Newest Only", Some(1));
        song.r#type = Some(ReleaseType::SONG.into());
        let mut one = site("one", vec![pack("one", 1, "Older", Some(2))]);
        one.newest = vec![newest, song];
        let publications = join(&[one]);
        assert_eq!(publications.len(), 2);
        let newest = publications
            .iter()
            .find(|publication| publication.display_name.as_deref() == Some("Newest Only"))
            .unwrap();
        assert_eq!(
            newest.publish_time.as_option().map(|time| time.seconds),
            Some(7)
        );
    }

    #[test]
    fn releases_with_a_file_come_first() {
        let mut with_file = pack("one", 1, "Pack", Some(1));
        with_file.path = Some("indexers/one/releases/pack-1".to_owned());
        let mut without = pack("two", 2, "Pack", Some(1));
        without.size_bytes = None;
        let publications = join(&[site("two", vec![without]), site("one", vec![with_file])]);
        assert_eq!(
            publications[0].releases,
            [
                "indexers/one/releases/pack-1",
                "indexers/two/releases/pack-2",
            ]
        );
    }

    #[test]
    fn the_earliest_date_any_site_says_wins() {
        let mut first = pack("one", 1, "Pack", Some(1));
        first.publish_time = Some(Timestamp {
            seconds: 20,
            ..Timestamp::default()
        })
        .into();
        let mut second = pack("two", 2, "Pack", Some(1));
        second.publish_time = Some(Timestamp {
            seconds: 10,
            ..Timestamp::default()
        })
        .into();
        let publications = join(&[site("one", vec![first]), site("two", vec![second])]);
        assert_eq!(
            publications[0]
                .publish_time
                .as_option()
                .map(|time| time.seconds),
            Some(10)
        );
    }

    #[test]
    fn packs_and_ranking_lines_choose_by_exact_name_then_count() {
        let one = site(
            "one",
            vec![
                pack("one", 1, "In The Groove Rebirth", Some(5)),
                pack("one", 2, "In The Groove Rebirth +", Some(4)),
            ],
        );
        let two = site(
            "two",
            vec![
                pack("two", 3, "In The Groove Rebirth +", Some(5)),
                pack("two", 4, "In The Groove Rebirth", Some(4)),
            ],
        );
        let mut three = site("three", vec![]);
        three.rankings = vec![RankingList {
            ranking: Ranking::default(),
            entries: vec![
                RankingEntry {
                    path: Some("indexers/three/rankings/popular/entries/1".to_owned()),
                    display_name: Some("In The Groove Rebirth +".to_owned()),
                    r#type: Some(EntryType::PACK.into()),
                    position: Some(1),
                    song_count: Some(5),
                    ..RankingEntry::default()
                },
                RankingEntry {
                    path: Some("indexers/three/rankings/popular/entries/2".to_owned()),
                    display_name: Some("In The Groove Rebirth".to_owned()),
                    r#type: Some(EntryType::PACK.into()),
                    position: Some(2),
                    song_count: Some(4),
                    ..RankingEntry::default()
                },
            ],
            levels: HashMap::new(),
        }];
        let publications = join(&[one, two, three]);
        assert_eq!(publications.len(), 2);
        let base = publications
            .iter()
            .find(|publication| {
                publication.path.as_deref() == Some("publications/in-the-groove-rebirth")
            })
            .unwrap();
        assert_eq!(base.display_name.as_deref(), Some("In The Groove Rebirth"));
        assert_eq!(
            base.releases,
            [
                "indexers/one/releases/pack-1",
                "indexers/two/releases/pack-4",
            ]
        );
        assert_eq!(
            base.ranking_entries[0].path.as_deref(),
            Some("indexers/three/rankings/popular/entries/2")
        );
        let plus = publications
            .iter()
            .find(|publication| {
                publication.path.as_deref() != Some("publications/in-the-groove-rebirth")
            })
            .unwrap();
        assert_eq!(
            plus.display_name.as_deref(),
            Some("In The Groove Rebirth +")
        );
        assert_eq!(
            plus.releases,
            [
                "indexers/one/releases/pack-2",
                "indexers/two/releases/pack-3",
            ]
        );
        assert_eq!(
            plus.ranking_entries[0].path.as_deref(),
            Some("indexers/three/rankings/popular/entries/1")
        );
    }

    #[test]
    fn ranking_entries_join_only_packs_by_slug() {
        let one = site("one", vec![pack("one", 1, "Pack One", Some(2))]);
        let mut two = site("two", vec![]);
        two.rankings = vec![RankingList {
            ranking: Ranking::default(),
            entries: vec![
                RankingEntry {
                    path: Some("indexers/two/rankings/popular/entries/1".to_owned()),
                    display_name: Some("Pack One".to_owned()),
                    r#type: Some(EntryType::PACK.into()),
                    position: Some(1),
                    ..RankingEntry::default()
                },
                RankingEntry {
                    path: Some("indexers/two/rankings/songs/entries/2".to_owned()),
                    display_name: Some("Pack One".to_owned()),
                    r#type: Some(EntryType::SONG.into()),
                    position: Some(1),
                    ..RankingEntry::default()
                },
            ],
            levels: HashMap::new(),
        }];
        let publications = join(&[one, two]);
        assert_eq!(publications.len(), 1);
        assert_eq!(publications[0].ranking_entries.len(), 1);
        assert_eq!(
            publications[0].ranking_entries[0].path.as_deref(),
            Some("indexers/two/rankings/popular/entries/1")
        );
    }
}
