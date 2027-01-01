//! The catalogue of packs, joined from the saved answers of all sites that are on (ADR-0037).

mod corrections;
mod join;
pub(crate) mod refresh_indexer;
mod unreachable;

use std::{
    collections::{BTreeSet, HashMap},
    time::Duration,
};

use buffa_types::google::protobuf::Timestamp;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{id::from_name_alone, text::fold};
use grooverr_indexers::{PackCharts, PackList, Provides, SHEET_QUERY, Sheet, indexers_that};
use grooverr_proto::v1::{
    GetPublicationRequest, GetPublicationStatsRequest, LinkPublicationRequest,
    ListPublicationsRequest, ListPublicationsResponse, Publication, PublicationService,
    PublicationStats, StepArtist,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use self::join::Joined;
use crate::{
    app::App,
    event,
    indexer::{self, FetchError, answer},
    library, pack,
    server::{
        caller::Caller,
        catalogue::Site,
        database::Changes,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table},
        functions::{self, publication_of_pack},
        page::Page,
        row, time,
    },
    step_artist,
};

pub(crate) use unreachable::unreachable;

/// Makes the event, step artist and publication tables again from the saved answers, in one transaction.
pub(crate) fn rebuild(conn: &Connection) -> Result<(), Error> {
    let sites = load_sites(conn)?;
    let sheet = load_sheet(conn)?.unwrap_or_default();
    let events = event::join(&sheet);
    let (step_artists, names) = step_artist::join(&sites, &sheet);
    let joined = join::join_with(&sites, &sheet, &names);
    replace(conn, &joined, &events, &step_artists, &sites)?;
    step_artist::link_credits(conn)?;
    unreachable::save_read_times(conn)
}

/// How long the plays of a pack are good. What is popular changes slowly, and each reading is large.
const PLAYS_KEPT: Duration = Duration::from_hours(7 * 24);

/// The next pack whose charts or plays a site must read. The most played packs are first, each with its charts and then its plays, so that
/// the popular songs are there soon after the first start.
pub(crate) fn pack_due(
    conn: &Connection,
    path: &str,
    with_plays: bool,
    cache: Duration,
) -> Result<Option<refresh_indexer::Reading>, Error> {
    let since = time::before_now(cache.max(PLAYS_KEPT));
    let mut statement = conn.prepare(
        "WITH pack AS MATERIALIZED (
            SELECT pack.value ->> 'id' AS id, pack.value ->> 'updated_at' AS updated_at,
                    ifnull(pack.value ->> '$.publication.arrowcloudWeeklyPlayCount', 0) AS plays
                FROM site_answer, json_each(site_answer.answer, '$.packs') AS pack
                WHERE site_answer.source = ?1 AND site_answer.query = 'all-packs'
        )
        SELECT pack.id, pack.updated_at, pack.plays, charts.query IS NULL
            FROM pack
            LEFT JOIN site_answer AS charts
                ON charts.source = ?1
               AND charts.query = 'charts:' || pack.id
               AND json_extract(charts.answer, '$.updatedAt') = pack.updated_at
               AND json_type(charts.answer, '$.songs') = 'array'
            LEFT JOIN site_answer AS plays
                ON plays.source = ?1
               AND plays.query = 'plays:' || pack.id
               AND plays.read_time > ?2
            WHERE pack.updated_at IS NOT NULL AND (charts.query IS NULL OR (?3 AND pack.plays > 0 AND plays.query IS NULL))
            ORDER BY pack.plays DESC, pack.id LIMIT 1",
    )?;
    let due = statement.query_row(params![path, since, with_plays], |row| {
        let id = row.get(0)?;
        Ok(if row.get(3)? {
            refresh_indexer::Reading::Charts {
                id,
                updated_at: row.get(1)?,
            }
        } else {
            refresh_indexer::Reading::Plays {
                id,
                expected: row.get(2)?,
            }
        })
    });
    Ok(due.optional()?)
}

/// Forgets the charts of packs that a site no longer has, and the plays of packs that nobody played this week.
pub(crate) async fn remove_missing_packs(app: &App, path: &str) -> Result<(), Error> {
    let path = path.to_owned();
    let write = move |tx: &Transaction<'_>, _: &mut _| {
        tx.execute(
            "WITH pack AS MATERIALIZED (
                SELECT pack.value ->> 'id' AS id,
                        ifnull(pack.value ->> '$.publication.arrowcloudWeeklyPlayCount', 0) AS plays
                    FROM site_answer, json_each(site_answer.answer, '$.packs') AS pack
                    WHERE site_answer.source = ?1 AND site_answer.query = 'all-packs'
            )
            DELETE FROM site_answer WHERE source = ?1 AND (
                (query LIKE 'charts:%' AND query NOT IN (SELECT 'charts:' || id FROM pack))
                OR (query LIKE 'plays:%' AND query NOT IN (SELECT 'plays:' || id FROM pack WHERE plays > 0)))",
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
        let Some(info) = indexer::info_of(&path) else {
            continue;
        };
        let all = answer::saved::<PackList>(conn, &path, answer::ALL_PACKS)?.unwrap_or_default();
        let newest = answer::saved::<PackList>(conn, &path, answer::NEWEST)?.unwrap_or_default();
        let mut tags = all.tags;
        for (release, list) in newest.tags {
            tags.entry(release).or_default().extend(list);
        }
        let pack_levels = answer::saved_prefix::<PackList>(conn, &path, "pack:")?
            .into_iter()
            .map(|(id, pack)| (format!("{path}/releases/{id}"), pack.levels))
            .collect();
        let chart_songs = if info.gives(Provides::CHARTS) {
            answer::saved_prefix::<PackCharts>(conn, &path, "charts:")?
                .into_iter()
                .map(|(id, charts)| (id, charts.songs))
                .collect()
        } else {
            HashMap::new()
        };
        sites.push(Site {
            path,
            releases: all.releases,
            newest: newest.releases,
            packs: all.packs,
            step_artists: all.step_artists,
            tags,
            pack_levels,
            chart_songs,
        });
    }
    Ok(sites)
}

fn replace(
    conn: &Connection,
    joined: &[Joined],
    events: &[event::EventEntry],
    step_artists: &[StepArtist],
    sites: &[Site],
) -> Result<(), Error> {
    conn.execute("DELETE FROM chart_publication", [])?;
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
    let mut insert_publication = conn.prepare_cached(
        "INSERT INTO publication (path, value, search, slug, indexers, site_packs) VALUES (?, ?, ?, ?, ?, ?)",
    )?;
    let mut of_events = HashMap::<String, PackNumbers>::new();
    let mut of_artists = HashMap::<String, PackNumbers>::new();
    for Joined {
        publication,
        site_packs,
    } in joined
    {
        let Some(path) = publication.path.as_deref() else {
            continue;
        };
        let slug = from_name_alone(publication.display_name.as_deref().unwrap_or_default());
        let mut stored = publication.clone();
        stored.event = event::of_slug(conn, &slug)?;
        if let Some(event) = &stored.event {
            of_events.entry(event.clone()).or_default().add(&stored);
        }
        for artist in &stored.step_artists {
            of_artists.entry(artist.clone()).or_default().add(&stored);
        }
        let value = serde_json::to_string(&stored).map_err(|error| error::internal(&error))?;
        let search = fold(publication.display_name.as_deref().unwrap_or_default());
        let mut indexers = BTreeSet::new();
        for release in &publication.releases {
            if let Some((indexer, _)) = release.split_once("/releases/") {
                indexers.insert(indexer);
            }
        }
        indexers.extend(site_packs.iter().map(|(indexer, _)| indexer.as_str()));
        let indexers = serde_json::to_string(&indexers.into_iter().collect::<Vec<_>>())
            .map_err(|error| error::internal(&error))?;
        let site_packs =
            serde_json::to_string(site_packs).map_err(|error| error::internal(&error))?;
        insert_publication.execute(params![path, value, search, slug, indexers, site_packs])?;
    }
    insert_chart_hashes(conn, joined, sites)?;
    let mut update_event = conn.prepare_cached("UPDATE event SET value = ? WHERE path = ?")?;
    for entry in events {
        let mut event = entry.event.clone();
        let Some(path) = event.path.clone() else {
            continue;
        };
        let numbers = of_events.remove(&path).unwrap_or_default();
        event.publication_count = Some(numbers.count);
        event.arrowcloud_weekly_play_count = numbers.weekly_play_count;
        let value = serde_json::to_string(&event).map_err(|error| error::internal(&error))?;
        update_event.execute([&value, &path])?;
    }
    insert_step_artists(conn, step_artists, of_artists)
}

/// What the packs of an event or a step artist say together.
#[derive(Default)]
struct PackNumbers {
    count: i32,
    weekly_play_count: Option<i32>,
    latest_publish_time: Option<Timestamp>,
    tags: HashMap<String, usize>,
}

impl PackNumbers {
    fn add(&mut self, publication: &Publication) {
        self.count += 1;
        if let Some(plays) = publication.arrowcloud_weekly_play_count {
            self.weekly_play_count = Some(self.weekly_play_count.unwrap_or(0) + plays);
        }
        if let Some(time) = publication.publish_time.as_option() {
            let key = |time: &Timestamp| (time.seconds, time.nanos);
            if self.latest_publish_time.as_ref().map(key) < Some(key(time)) {
                self.latest_publish_time = Some(time.clone());
            }
        }
        for tag in &publication.tags {
            *self.tags.entry(tag.clone()).or_default() += 1;
        }
    }

    /// The most frequent first.
    fn tags(self) -> Vec<String> {
        let mut tags = self.tags.into_iter().collect::<Vec<_>>();
        tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        tags.into_iter().map(|(tag, _)| tag).collect()
    }
}

fn insert_step_artists(
    conn: &Connection,
    step_artists: &[StepArtist],
    mut numbers: HashMap<String, PackNumbers>,
) -> Result<(), Error> {
    let mut insert_artist =
        conn.prepare_cached("INSERT INTO step_artist (path, value, search) VALUES (?, ?, ?)")?;
    let mut insert_name = conn.prepare_cached(
        "INSERT OR IGNORE INTO step_artist_name (slug, step_artist) VALUES (?, ?)",
    )?;
    for artist in step_artists {
        let Some(path) = artist.path.as_deref() else {
            continue;
        };
        let numbers = numbers.remove(path).unwrap_or_default();
        let stored = StepArtist {
            publication_count: Some(numbers.count),
            arrowcloud_weekly_play_count: numbers.weekly_play_count,
            latest_publish_time: numbers.latest_publish_time.clone().into(),
            tags: numbers.tags(),
            ..artist.clone()
        };
        let value = serde_json::to_string(&stored).map_err(|error| error::internal(&error))?;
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
    Ok(())
}

fn insert_chart_hashes(conn: &Connection, joined: &[Joined], sites: &[Site]) -> Result<(), Error> {
    let mut publications = HashMap::<(&str, &str), &str>::new();
    for Joined {
        publication,
        site_packs,
    } in joined
    {
        for (indexer, id) in site_packs {
            if let Some(path) = publication.path.as_deref() {
                publications.insert((indexer, id), path);
            }
        }
    }
    let mut insert_hash = conn.prepare_cached(
        "INSERT OR IGNORE INTO chart_publication (hash, publication) VALUES (?, ?)",
    )?;
    for site in sites {
        for (id, songs) in &site.chart_songs {
            let Some(publication) = publications.get(&(site.path.as_str(), id.as_str())) else {
                continue;
            };
            for song in songs {
                for chart in &song.charts {
                    if !chart.hash.is_empty() {
                        insert_hash.execute(params![&chart.hash, publication])?;
                    }
                }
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
const ARROWCLOUD_POPULARITY: &str = "publication.value ->> 'arrowcloudPopularity'";
const ARROWCLOUD_WEEKLY_PLAY_COUNT: &str = "publication.value ->> 'arrowcloudWeeklyPlayCount'";
const ARROWCLOUD_WEEKLY_PLAYER_COUNT: &str = "publication.value ->> 'arrowcloudWeeklyPlayerCount'";
const ETTERNA_ONLINE_PLAY_COUNT: &str = "publication.value ->> 'etternaOnlinePlayCount'";
const SONGS_KNOWN: &str = "ifnull(json_extract(publication.value, '$.songsKnown'), FALSE)";
const PUBLISH_TIME: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(publication.value, '$.publishTime'))";
/// A column of the pack of the library that a publication is.
macro_rules! of_pack {
    ($column:literal) => {
        concat!(
            "(SELECT pack.",
            $column,
            " FROM pack
        WHERE pack.slug = publication.slug AND ",
            publication_of_pack!(),
            " = publication.path
        ORDER BY (pack.folded_name = publication.search) DESC,
            (CAST(json_extract(publication.value, '$.songCount') AS INTEGER) IS NOT NULL
                AND (SELECT count(*) FROM song WHERE song.pack = pack.id)
                    = CAST(json_extract(publication.value, '$.songCount') AS INTEGER)) DESC,
            pack.path LIMIT 1)"
        )
    };
}
const PACK: &str = of_pack!("path");
const PACK_RELEASE: &str = of_pack!("release");

/// Links the pack of a publication to the release that its files are from, or to none (ADR-0037). It is incomplete if the release has more songs.
fn link(
    conn: &Connection,
    changes: &mut Changes,
    path: &str,
    release: Option<&str>,
) -> Result<Publication, Error> {
    if !library::is_read(conn)? {
        // The pack would have too few songs.
        return Err(error::busy(Duration::from_secs(60)));
    }
    let publication = get(conn, path)?;
    let Some(pack) = &publication.pack else {
        return Err(error::invalid_field(
            "path",
            "The library does not have this pack, so there is nothing to link.",
        ));
    };
    if release.is_some_and(|release| {
        !publication
            .releases
            .iter()
            .any(|offered| offered == release)
    }) {
        return Err(error::invalid_field(
            "release",
            "It must be one of the `releases` of this publication.",
        ));
    }
    let sql = "INSERT INTO origin (pack_folder, release, complete, create_time)
            SELECT pack.folder_name, ?2, (SELECT count(*) FROM song WHERE song.pack = pack.id) >= (
                    SELECT item.value ->> 'songCount' FROM site_answer, json_each(site_answer.answer, '$.releases') AS item
                    WHERE site_answer.query = 'all-packs' AND item.value ->> 'path' = ?2),
                pack.create_time
            FROM pack WHERE pack.path = ?1
            ON CONFLICT DO UPDATE SET release = excluded.release, complete = excluded.complete
            RETURNING pack_folder";
    let folder = conn.query_row(sql, params![pack, release], |row| row.get::<_, String>(0))?;
    pack::apply_origin_and_sync(conn, &folder)?;
    if publication.pack_release.as_deref() != release {
        let name = publication.display_name.as_deref().unwrap_or_default();
        changes.update(path, name, vec!["pack_release".to_owned()]);
    }
    get(conn, path)
}

/// The place of the pack of the library that a release is, as the catalogue links them.
pub(crate) fn place_of(conn: &Connection, release: &str) -> Result<Option<String>, Error> {
    let sql = format!(
        "SELECT pack.place FROM publication JOIN pack ON pack.path = {PACK}
            WHERE EXISTS (SELECT 1 FROM json_each(publication.value, '$.releases') WHERE value = ?)"
    );
    Ok(conn
        .query_row(&sql, [release], |row| row.get(0))
        .optional()?)
}

/// A publication as the join of songs needs it.
pub(crate) struct SongPublication {
    pub(crate) path: String,
    pub(crate) display_name: Option<String>,
    pub(crate) slug: String,
    pub(crate) search: String,
    pub(crate) releases: Vec<String>,
    pub(crate) pack: Option<String>,
    pub(crate) event: Option<String>,
    pub(crate) tags: Vec<String>,
    /// The indexer and the ID there of each site that knows the pack.
    pub(crate) site_packs: Vec<(String, String)>,
}

/// Reads publications for the join of songs, or one of them.
pub(crate) fn song_publications(
    conn: &Connection,
    only: Option<&str>,
) -> Result<Vec<SongPublication>, Error> {
    let columns = format!(
        "SELECT publication.path, publication.slug, publication.search, {PACK} AS pack,
            json_extract(publication.value, '$.displayName') AS display_name,
            COALESCE(json_extract(publication.value, '$.releases'), '[]') AS releases,
            json_extract(publication.value, '$.event') AS event,
            COALESCE(json_extract(publication.value, '$.tags'), '[]') AS tags,
            publication.site_packs
         FROM publication"
    );
    let sql = if only.is_some() {
        format!("{columns} WHERE publication.path = ?")
    } else {
        columns
    };
    let read = |row: &rusqlite::Row<'_>| -> rusqlite::Result<SongPublication> {
        Ok(SongPublication {
            path: row.get("path")?,
            slug: row.get("slug")?,
            search: row.get("search")?,
            pack: row.get("pack")?,
            display_name: row.get("display_name")?,
            releases: row::json(row, "releases")?.unwrap_or_default(),
            event: row.get("event")?,
            tags: row::json(row, "tags")?.unwrap_or_default(),
            site_packs: row::json(row, "site_packs")?.unwrap_or_default(),
        })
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
    Ok(rows)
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
        field("pack_release", PACK_RELEASE, Kind::Path(None)),
        field("event", EVENT, Kind::Path(Some(("event", "path")))),
        field("step_artists", STEP_ARTISTS, Kind::Texts),
        field("tags", TAGS, Kind::Texts),
        field("indexers", "publication.indexers", Kind::Texts),
        field("steps_types", STEPS_TYPES, Kind::Texts),
        field("arrowcloud_popularity", ARROWCLOUD_POPULARITY, Kind::Number),
        field(
            "arrowcloud_weekly_play_count",
            ARROWCLOUD_WEEKLY_PLAY_COUNT,
            Kind::Number,
        ),
        field(
            "arrowcloud_weekly_player_count",
            ARROWCLOUD_WEEKLY_PLAYER_COUNT,
            Kind::Number,
        ),
        field(
            "etterna_online_play_count",
            ETTERNA_ONLINE_PLAY_COUNT,
            Kind::Number,
        ),
        field("songs_known", SONGS_KNOWN, Kind::Flag),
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
    ("arrowcloud_popularity", ARROWCLOUD_POPULARITY),
    ("arrowcloud_weekly_play_count", ARROWCLOUD_WEEKLY_PLAY_COUNT),
    (
        "arrowcloud_weekly_player_count",
        ARROWCLOUD_WEEKLY_PLAYER_COUNT,
    ),
    ("etterna_online_play_count", ETTERNA_ONLINE_PLAY_COUNT),
];

fn select_sql() -> String {
    format!("SELECT publication.*, {PACK} AS pack, {PACK_RELEASE} AS pack_release FROM publication")
}

fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Publication> {
    let mut publication: Publication = row::json(row, "value")?.unwrap_or_default();
    publication.path = row.get("path")?;
    publication.pack = row.get("pack")?;
    publication.pack_release = row.get("pack_release")?;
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
    let newest = format!("{PUBLISH_TIME} DESC, publication.path");
    let (order, order_values) = if !explicit.is_empty() {
        (
            filter::order(Some(explicit), "", ORDERS, "", &newest),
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
    let mut unreachable = unreachable::unreachable(conn, since)?;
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

    async fn link_publication(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, LinkPublicationRequest>,
    ) -> ServiceResult<Publication> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let save = move |tx: &Transaction<'_>, changes: &mut Changes| {
            link(tx, changes, &path, request.release.as_deref())
        };
        Response::ok(self.db.write(Caller::of(&ctx), save).await?)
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
