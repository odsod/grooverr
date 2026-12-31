//! The catalogue of packs, joined from the saved answers of all sites that are on (ADR-0037).

mod corrections;
mod join;
pub(crate) mod site;
mod worker;

use std::collections::{BTreeSet, HashMap};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{id::from_name_alone, text::fold};
use grooverr_indexers::{
    Hashes, PackList, Provides, RankingList, SHEET_QUERY, Sheet, indexers_that,
};
use grooverr_proto::v1::{
    GetPublicationRequest, GetPublicationStatsRequest, ListPublicationsRequest,
    ListPublicationsResponse, Publication, PublicationService, PublicationStats, StepArtist,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::{
    app::App,
    event,
    indexer::{self, FetchError, answer},
    pack::publication_of_pack,
    server::{
        caller::Caller,
        catalogue::Site,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table},
        functions,
        page::Page,
        row, time,
    },
    step_artist,
};

pub(crate) use worker::{run, unreachable};

/// Makes the event, step artist and publication tables again from the saved answers, in one transaction.
pub(crate) fn rebuild(conn: &Connection) -> Result<(), Error> {
    let sites = load_sites(conn)?;
    let sheet = load_sheet(conn)?.unwrap_or_default();
    let events = event::join(&sheet);
    let (step_artists, names) = step_artist::join(&sites, &sheet);
    let publications = join::join_with(&sites, &sheet, &names);
    let hashes = load_hashes(conn)?;
    replace(conn, &publications, &events, &step_artists, &hashes)?;
    step_artist::link_credits(conn)?;
    Ok(())
}

fn load_hashes(conn: &Connection) -> Result<HashMap<String, Hashes>, Error> {
    let mut statement =
        conn.prepare("SELECT query, answer FROM site_answer WHERE query LIKE 'charts:%'")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut found = HashMap::new();
    for row in rows {
        let (query, json) = row?;
        let Some(id) = query.strip_prefix("charts:") else {
            continue;
        };
        if let Ok(hashes) = serde_json::from_str::<Hashes>(&json) {
            found.insert(id.to_owned(), hashes);
        }
    }
    Ok(found)
}

pub(crate) fn chart_due(conn: &Connection, path: &str) -> Result<Option<site::Reading>, Error> {
    let mismatch: Option<(String, String)> = conn
        .query_row(
            "SELECT updates.key, updates.value
                FROM site_answer AS rankings,
                    json_each(rankings.answer) AS list,
                    json_each(json_extract(list.value, '$.pack_updates')) AS updates
                LEFT JOIN site_answer AS charts
                    ON charts.source = rankings.source
                   AND charts.query = 'charts:' || updates.key
                   AND json_extract(charts.answer, '$.updatedAt') = updates.value
                WHERE rankings.source = ? AND rankings.query = 'rankings'
                  AND charts.query IS NULL
                ORDER BY updates.key LIMIT 1",
            [path],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(mismatch.map(|(id, updated_at)| site::Reading::Charts { id, updated_at }))
}

pub(crate) async fn remove_missing_charts(app: &App, path: &str) -> Result<(), Error> {
    let path = path.to_owned();
    let write = move |tx: &Transaction<'_>, _: &mut _| {
        tx.execute(
            "DELETE FROM site_answer WHERE source = ?1 AND query LIKE 'charts:%'
                AND query NOT IN (
                    SELECT 'charts:' || updates.key
                    FROM site_answer, json_each(site_answer.answer) AS list,
                        json_each(json_extract(list.value, '$.pack_updates')) AS updates
                    WHERE site_answer.source = ?1 AND site_answer.query = 'rankings')",
            [&path],
        )?;
        Ok(())
    };
    app.db.write(&Caller::server(), write).await
}

fn load_sheet(conn: &Connection) -> Result<Option<Sheet>, Error> {
    let Some(info) = indexers_that(Provides::EVENTS).next() else {
        return Ok(None);
    };
    let path = format!("indexers/{}", info.id);
    if indexer::get(conn, &path)?.enabled != Some(true) {
        return Ok(None);
    }
    answer::saved(conn, &path, SHEET_QUERY)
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
        if indexer::info_of(&path).is_none() {
            continue;
        }
        let all = answer::saved::<PackList>(conn, &path, answer::ALL_PACKS)?.unwrap_or_default();
        let newest = answer::saved::<PackList>(conn, &path, answer::NEWEST)?.unwrap_or_default();
        let rankings =
            answer::saved::<Vec<RankingList>>(conn, &path, "rankings")?.unwrap_or_default();
        let mut tags = all.tags;
        for (release, list) in newest.tags {
            tags.entry(release).or_default().extend(list);
        }
        sites.push(Site {
            releases: all.releases,
            newest: newest.releases,
            rankings,
            tags,
        });
    }
    Ok(sites)
}

fn replace(
    conn: &Connection,
    publications: &[Publication],
    events: &[event::EventEntry],
    step_artists: &[StepArtist],
    hashes: &HashMap<String, Hashes>,
) -> Result<(), Error> {
    conn.execute("DELETE FROM chart_publication", [])?;
    conn.execute("DELETE FROM publication_ranking", [])?;
    conn.execute("DELETE FROM publication", [])?;
    conn.execute("DELETE FROM event", [])?;
    conn.execute("DELETE FROM step_artist_name", [])?;
    conn.execute("DELETE FROM credit_step_artist", [])?;
    conn.execute("DELETE FROM step_artist", [])?;
    let mut insert_event = conn.prepare_cached(
        "INSERT INTO event (path, value, search, slug, ongoing) VALUES (?, ?, ?, ?, ?)",
    )?;
    for entry in events {
        let Some(path) = entry.event.path.as_deref() else {
            continue;
        };
        let value = serde_json::to_string(&entry.event).map_err(|error| error::internal(&error))?;
        let search = fold(entry.event.display_name.as_deref().unwrap_or_default());
        let slug = from_name_alone(entry.event.display_name.as_deref().unwrap_or_default());
        insert_event.execute(params![path, value, search, slug, entry.ongoing])?;
    }
    let mut insert_artist =
        conn.prepare_cached("INSERT INTO step_artist (path, value, search) VALUES (?, ?, ?)")?;
    let mut insert_name = conn.prepare_cached(
        "INSERT OR IGNORE INTO step_artist_name (slug, step_artist) VALUES (?, ?)",
    )?;
    for artist in step_artists {
        let Some(path) = artist.path.as_deref() else {
            continue;
        };
        let value = serde_json::to_string(artist).map_err(|error| error::internal(&error))?;
        let mut names = vec![
            artist
                .display_name
                .as_deref()
                .unwrap_or_default()
                .to_owned(),
        ];
        names.extend(artist.known_aliases.iter().cloned());
        let search = fold(&names.join(" "));
        insert_artist.execute(params![path, value, search])?;
        for name in names {
            insert_name.execute(params![from_name_alone(&name), path])?;
        }
    }
    let mut insert_publication = conn.prepare_cached(
        "INSERT INTO publication (path, value, search, slug, indexers) VALUES (?, ?, ?, ?, ?)",
    )?;
    let mut insert_ranking = conn.prepare_cached(
        "INSERT OR REPLACE INTO publication_ranking (publication, ranking, position, entry)
            VALUES (?, ?, ?, ?)",
    )?;
    for publication in publications {
        let Some(path) = publication.path.as_deref() else {
            continue;
        };
        let slug = from_name_alone(publication.display_name.as_deref().unwrap_or_default());
        let mut stored = publication.clone();
        stored.ranking_entries.clear();
        stored.event = event::of_slug(conn, &slug)?;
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
        insert_publication.execute(params![path, value, search, slug, indexers])?;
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
    insert_hashes(conn, publications, hashes)
}

fn insert_hashes(
    conn: &Connection,
    publications: &[Publication],
    hashes: &HashMap<String, Hashes>,
) -> Result<(), Error> {
    let chart_rankings = indexers_that(Provides::CHARTS)
        .map(|info| format!("indexers/{}/rankings/", info.id))
        .collect::<Vec<_>>();
    let mut pack_publications = HashMap::<&str, &str>::new();
    for publication in publications {
        let Some(path) = publication.path.as_deref() else {
            continue;
        };
        for entry in &publication.ranking_entries {
            if let Some(entry_path) = entry.path.as_deref()
                && chart_rankings
                    .iter()
                    .any(|prefix| entry_path.starts_with(prefix))
                && let Some((_, id)) = entry_path.rsplit_once("/entries/")
            {
                pack_publications.insert(id, path);
            }
        }
    }
    let mut insert_hash = conn.prepare_cached(
        "INSERT OR IGNORE INTO chart_publication (hash, publication) VALUES (?, ?)",
    )?;
    for (id, hashes) in hashes {
        let Some(publication) = pack_publications.get(id.as_str()) else {
            continue;
        };
        for hash in &hashes.hashes {
            if !hash.is_empty() {
                insert_hash.execute(params![hash, publication])?;
            }
        }
    }
    Ok(())
}

const DISPLAY_NAME: &str = "json_extract(publication.value, '$.displayName')";
const SONG_COUNT: &str = "CAST(json_extract(publication.value, '$.songCount') AS INTEGER)";
const STEPS_TYPES: &str = "COALESCE(json_extract(publication.value, '$.stepsTypes'), '[]')";
const EVENT: &str = "json_extract(publication.value, '$.event')";
const STEP_ARTISTS: &str = "COALESCE(json_extract(publication.value, '$.stepArtists'), '[]')";
const TAGS: &str = "COALESCE(json_extract(publication.value, '$.tags'), '[]')";
const PUBLISH_TIME: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(publication.value, '$.publishTime'))";
const PACK: &str = concat!(
    "(SELECT pack.path FROM pack
        WHERE pack.slug = publication.slug AND ",
    publication_of_pack!(),
    " = publication.path
        ORDER BY (pack.folded_name = publication.search) DESC,
            (CAST(json_extract(publication.value, '$.songCount') AS INTEGER) IS NOT NULL
                AND (SELECT count(*) FROM song WHERE song.pack = pack.id)
                    = CAST(json_extract(publication.value, '$.songCount') AS INTEGER)) DESC,
            pack.path LIMIT 1)"
);

/// A publication as the join of songs needs it.
pub(crate) struct SongPublication {
    pub(crate) path: String,
    pub(crate) display_name: Option<String>,
    pub(crate) slug: String,
    pub(crate) search: String,
    pub(crate) releases: Vec<String>,
    pub(crate) pack: Option<String>,
}

/// Reads publications for the join of songs, or one of them.
pub(crate) fn song_publications(
    conn: &Connection,
    only: Option<&str>,
) -> Result<Vec<SongPublication>, Error> {
    let sql = if only.is_some() {
        format!(
            "SELECT publication.path, publication.value, publication.slug, publication.search, {PACK} AS pack FROM publication WHERE publication.path = ?"
        )
    } else {
        format!(
            "SELECT publication.path, publication.value, publication.slug, publication.search, {PACK} AS pack FROM publication"
        )
    };
    let read = |row: &rusqlite::Row<'_>| -> rusqlite::Result<(String, String, String, String, Option<String>)> {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
        ))
    };
    let mut statement = conn.prepare(&sql)?;
    let rows = if let Some(only) = only {
        statement
            .query_map([only], read)?
            .collect::<Result<Vec<_>, _>>()?
    } else {
        statement
            .query_map([], read)?
            .collect::<Result<Vec<_>, _>>()?
    };
    let mut found = Vec::with_capacity(rows.len());
    for (path, value, slug, search, pack) in rows {
        let publication: Publication =
            serde_json::from_str(&value).map_err(|error| error::internal(&error))?;
        found.push(SongPublication {
            path,
            display_name: publication.display_name,
            slug,
            search,
            releases: publication.releases,
            pack,
        });
    }
    Ok(found)
}

const fn field(name: &'static str, sql: &'static str, kind: Kind) -> Field {
    Field { name, sql, kind }
}

const TABLE: Table = Table {
    fields: &[
        field(
            "path",
            "publication.path",
            Kind::Path(Some(("publication", "path"))),
        ),
        field("display_name", DISPLAY_NAME, Kind::Text),
        field("song_count", SONG_COUNT, Kind::Number),
        field("publish_time", PUBLISH_TIME, Kind::Time),
        field("pack", PACK, Kind::Path(Some(("pack", "path")))),
        field("event", EVENT, Kind::Path(Some(("event", "path")))),
        field("step_artists", STEP_ARTISTS, Kind::Texts),
        field("tags", TAGS, Kind::Texts),
        field("indexers", "publication.indexers", Kind::Texts),
        field("steps_types", STEPS_TYPES, Kind::Texts),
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
        "SELECT publication.*, {PACK} AS pack,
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
    condition: &filter::Condition,
    order_by: &str,
    page: &Page,
    since: &str,
    mut extra_unreachable: Vec<String>,
) -> Result<ListPublicationsResponse, Error> {
    let count = format!("SELECT count(*) FROM publication WHERE {}", condition.sql);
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
    let mut unreachable = worker::unreachable(conn, since)?;
    unreachable.append(&mut extra_unreachable);
    unreachable.sort();
    unreachable.dedup();
    Ok(ListPublicationsResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        unreachable,
        ..ListPublicationsResponse::default()
    })
}

async fn fetch_credit(
    app: &App,
    path: &str,
    names: &[String],
    sources: &[String],
) -> Result<Vec<String>, Error> {
    let slug = path
        .strip_prefix("step-artists/")
        .unwrap_or(path)
        .to_owned();
    let query = format!("credit:{slug}");
    let mut unreachable = Vec::new();
    for source in sources {
        let source = source.clone();
        let wanted = names.to_vec();
        let result = answer::get(app, &source, &query, async move |info| {
            let site = app.indexers.site(info.id)?;
            let mut packs = Vec::new();
            for name in &wanted {
                packs.extend(site.credit(name).await?);
            }
            Ok(packs)
        })
        .await;
        match result {
            Ok(answer) if answer.old => unreachable.push(source),
            Ok(_) | Err(FetchError::NotFound) => {}
            Err(FetchError::Site(_)) => unreachable.push(source),
            Err(FetchError::Fault(error)) => return Err(error),
        }
    }
    unreachable.sort();
    unreachable.dedup();
    Ok(unreachable)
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
        let read = move |conn: &Connection| {
            let condition = filter::compile(conn, &TABLE, &caller, Some(&filter_text))?;
            let credit = match condition.credit.as_deref() {
                Some(path) => {
                    let names = step_artist::names(conn, path)?;
                    let sources = indexer::list(conn)?
                        .into_iter()
                        .filter(|indexer| indexer.enabled == Some(true))
                        .filter_map(|indexer| indexer.path)
                        .filter(|path| {
                            indexer::info_of(path).is_some_and(|info| {
                                info.gives(Provides::RELEASES) && info.gives(Provides::STEP_ARTISTS)
                            })
                        })
                        .collect::<Vec<_>>();
                    Some((path.to_owned(), names, sources))
                }
                None => None,
            };
            Ok((condition, credit))
        };
        let (condition, credit) = self.db.read(read).await?;
        let mut extra = Vec::new();
        if let Some((path, names, sources)) = credit {
            extra.extend(fetch_credit(self, &path, &names, &sources).await?);
        }
        let read = move |conn: &Connection| list(conn, &condition, &order_by, &page, &since, extra);
        Response::ok(self.db.read(read).await?)
    }

    async fn get_publication_stats(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetPublicationStatsRequest>,
    ) -> ServiceResult<PublicationStats> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(crate::publication_stats::get(self, &path).await?)
    }
}
