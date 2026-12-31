//! `EventService`: times in which people play the same packs (ADR-0038).

use std::collections::HashMap;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id::from_name_alone;
use grooverr_indexers::{Sheet, SheetEvent};
use grooverr_proto::v1::{
    Event, EventService, GetEventRequest, ListEventsRequest, ListEventsResponse, event::State,
};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Argument, Field, Function, Kind, Order, Table},
        functions::publication_of_pack,
        page::Page,
        row,
    },
};

/// What our list adds to an event. An entry goes away when the spreadsheet has it.
struct EventCorrection {
    display_name: &'static str,
    year: Option<i32>,
    /// Still going on, whatever the dates say.
    ongoing: bool,
    organizer: Option<&'static str>,
    location: Option<&'static str>,
    page_url: Option<&'static str>,
}

/// The events that the spreadsheet does not have. An entry goes away when the spreadsheet has it.
const EVENTS: &[EventCorrection] = &[EventCorrection {
    display_name: "In The Golf",
    year: Some(2026),
    ongoing: true,
    organizer: Some("ArrowCloud"),
    location: Some("Online"),
    page_url: Some("https://golf.arrowcloud.dance"),
}];

/// The rows of the spreadsheet that have another name than the packs of the event, and the name of the packs.
const RENAMED: &[(&str, &str)] = &[
    ("ITL Online", "ITL Online 2025"),
    ("SRPG 1", "Stamina RPG 1"),
    ("SRPG 2", "Stamina RPG 2"),
];

/// The event of a name slug, by the longest name that fits (ADR-0038).
macro_rules! event_of {
    ($slug:expr) => {
        concat!(
            "(SELECT event.path FROM event WHERE event.slug = ",
            $slug,
            " OR (",
            $slug,
            " LIKE event.slug || '-%' AND substr(",
            $slug,
            ", length(event.slug) + 2, 1) NOT GLOB '[0-9]')",
            " ORDER BY length(event.slug) DESC, event.path LIMIT 1)"
        )
    };
}
pub(crate) use event_of;

/// The state of an event, from its dates and the day in UTC.
const STATE: &str = "CASE
    WHEN event.ongoing = 1 THEN 'CURRENT'
    WHEN json_extract(event.value, '$.startDate') IS NOT NULL
        AND json_extract(event.value, '$.endDate') IS NOT NULL
    THEN CASE
        WHEN date('now') < json_extract(event.value, '$.startDate') THEN 'UPCOMING'
        WHEN date('now') > json_extract(event.value, '$.endDate') THEN 'PAST'
        ELSE 'CURRENT'
    END
    WHEN CAST(json_extract(event.value, '$.year') AS INTEGER) < CAST(strftime('%Y', 'now') AS INTEGER) THEN 'PAST'
END";

const YEAR: &str = "CAST(json_extract(event.value, '$.year') AS INTEGER)";
const PUBLICATION_COUNT: &str = "ifnull(event.value ->> 'publicationCount', 0)";
const LIBRARY_COUNT: &str = "ifnull(owned.count, 0)";
const ARROWCLOUD_WEEKLY_PLAY_COUNT: &str = "event.value ->> 'arrowcloudWeeklyPlayCount'";
const WEEKLY_PLAY_COUNT: &str = "event.value ->> 'publicationWeeklyPlayCount'";

/// The events, with how many of their packs the library has. The library changes on its own, so it is counted at each read.
const FROM: &str = concat!(
    "event LEFT JOIN (
        SELECT publication.value ->> 'event' AS event, count(DISTINCT publication.path) AS count
            FROM (SELECT ",
    publication_of_pack!(),
    " AS path FROM pack) AS pack
            JOIN publication ON publication.path = pack.path
            GROUP BY publication.value ->> 'event'
    ) AS owned ON owned.event = event.path"
);

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "json_extract(event.value, '$.displayName')",
            kind: Kind::Text,
        },
        Field {
            name: "organizer",
            sql: "json_extract(event.value, '$.organizer')",
            kind: Kind::Text,
        },
        Field {
            name: "location",
            sql: "json_extract(event.value, '$.location')",
            kind: Kind::Text,
        },
        Field {
            name: "state",
            sql: STATE,
            kind: Kind::Name(filter::names::<State>),
        },
        Field {
            name: "year",
            sql: YEAR,
            kind: Kind::Number,
        },
        Field {
            name: "publication_count",
            sql: PUBLICATION_COUNT,
            kind: Kind::Number,
        },
        Field {
            name: "library_publication_count",
            sql: LIBRARY_COUNT,
            kind: Kind::Number,
        },
        Field {
            name: "publication_weekly_play_count",
            sql: WEEKLY_PLAY_COUNT,
            kind: Kind::Number,
        },
        Field {
            name: "arrowcloud_weekly_play_count",
            sql: ARROWCLOUD_WEEKLY_PLAY_COUNT,
            kind: Kind::Number,
        },
    ],
    functions: &[Function {
        name: "search",
        arguments: [Some(Argument::Folded), None, None],
        sql: "has_words(event.search, ?)",
        number: false,
        order: None,
    }],
    lists: &[],
};

const ORDERS: &[Order] = &[
    (
        "display_name",
        "event.value ->> 'displayName' COLLATE NOCASE",
    ),
    ("year", YEAR),
    ("publication_count", PUBLICATION_COUNT),
    ("library_publication_count", LIBRARY_COUNT),
    ("publication_weekly_play_count", WEEKLY_PLAY_COUNT),
    ("arrowcloud_weekly_play_count", ARROWCLOUD_WEEKLY_PLAY_COUNT),
];

/// One event that the spreadsheet and our list make.
pub(crate) struct EventEntry {
    pub(crate) event: Event,
    pub(crate) ongoing: bool,
}

fn merge_row(entry: &mut EventEntry, event: &SheetEvent) {
    let newer = match (event.year, entry.event.year) {
        (Some(new), Some(old)) => new > old,
        (Some(_), None) => true,
        _ => false,
    };
    if newer {
        entry.event.display_name = Some(event.display_name.clone());
        entry.event.year = event.year;
        entry.event.start_date.clone_from(&event.start_date);
        entry.event.end_date.clone_from(&event.end_date);
        if event.organizer.is_some() {
            entry.event.organizer.clone_from(&event.organizer);
        }
        if event.location.is_some() {
            entry.event.location.clone_from(&event.location);
        }
    } else {
        if entry.event.organizer.is_none() {
            entry.event.organizer.clone_from(&event.organizer);
        }
        if entry.event.location.is_none() {
            entry.event.location.clone_from(&event.location);
        }
    }
}

/// Makes one event of each slug, then puts our corrections on top.
pub(crate) fn join(sheet: &Sheet) -> Vec<EventEntry> {
    let mut entries = Vec::<EventEntry>::new();
    let mut index = HashMap::<String, usize>::new();
    for event in &sheet.events {
        let name = RENAMED
            .iter()
            .find(|(sheet, _)| *sheet == event.display_name)
            .map_or(event.display_name.as_str(), |(_, name)| name);
        let slug = from_name_alone(name);
        if let Some(&at) = index.get(&slug) {
            merge_row(&mut entries[at], event);
            continue;
        }
        index.insert(slug.clone(), entries.len());
        entries.push(EventEntry {
            event: Event {
                path: Some(format!("events/{slug}")),
                display_name: Some(name.to_owned()),
                year: event.year,
                start_date: event.start_date.clone(),
                end_date: event.end_date.clone(),
                organizer: event.organizer.clone(),
                location: event.location.clone(),
                ..Event::default()
            },
            ongoing: false,
        });
    }
    for fix in EVENTS {
        let slug = from_name_alone(fix.display_name);
        let at = *index.entry(slug.clone()).or_insert_with(|| {
            let at = entries.len();
            entries.push(EventEntry {
                event: Event {
                    path: Some(format!("events/{slug}")),
                    ..Event::default()
                },
                ongoing: false,
            });
            at
        });
        let entry = &mut entries[at];
        entry.event.display_name = Some(fix.display_name.to_owned());
        if let Some(year) = fix.year {
            entry.event.year = Some(year);
        }
        if let Some(organizer) = fix.organizer {
            entry.event.organizer = Some(organizer.to_owned());
        }
        if let Some(location) = fix.location {
            entry.event.location = Some(location.to_owned());
        }
        if let Some(page_url) = fix.page_url {
            entry.event.page_url = Some(page_url.to_owned());
        }
        entry.ongoing |= fix.ongoing;
    }
    let slugs = entries
        .iter()
        .filter_map(|entry| {
            entry
                .event
                .path
                .as_deref()
                .and_then(|path| path.strip_prefix("events/"))
                .map(ToOwned::to_owned)
        })
        .collect::<Vec<_>>();
    entries.retain(|entry| {
        let slug = entry
            .event
            .path
            .as_deref()
            .and_then(|path| path.strip_prefix("events/"))
            .unwrap_or_default();
        !slugs
            .iter()
            .any(|other| other != slug && is_part_of(slug, other))
    });
    entries.sort_by(|a, b| a.event.path.cmp(&b.event.path));
    entries
}

fn is_part_of(slug: &str, other: &str) -> bool {
    slug.strip_prefix(other)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|rest| rest.chars().next().is_some_and(|c| !c.is_ascii_digit()))
}

/// The event of a name slug, with the SQL that both packs and publications use.
pub(crate) fn of_slug(conn: &Connection, slug: &str) -> Result<Option<String>, Error> {
    let sql = format!("SELECT {}", event_of!("?1"));
    Ok(conn
        .query_row(&sql, [slug], |row| row.get::<_, Option<String>>(0))
        .optional()?
        .flatten())
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Event> {
    let json: String = row.get("value")?;
    let mut event: Event = serde_json::from_str(&json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
    })?;
    event.state = row::value(row, "state")?;
    event.library_publication_count = Some(row.get("owned")?);
    Ok(event)
}

/// Reads one event.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn get(conn: &Connection, path: &str) -> Result<Event, Error> {
    let sql = format!(
        "SELECT event.value, {STATE} AS state, {LIBRARY_COUNT} AS owned FROM {FROM} WHERE event.path = ?"
    );
    let event = conn.query_row(&sql, [path], from_row).optional()?;
    event.ok_or_else(|| error::not_found(path))
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl EventService for App {
    async fn get_event(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetEventRequest>,
    ) -> ServiceResult<Event> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_events(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListEventsRequest>,
    ) -> ServiceResult<ListEventsResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter, &order_by],
        )?;
        let read = move |conn: &Connection| {
            let condition = filter::compile(conn, &TABLE, &caller, Some(&filter))?;
            let usual = format!(
                "CASE ({STATE}) WHEN 'CURRENT' THEN 0 WHEN 'UPCOMING' THEN 1 ELSE 2 END, {YEAR} DESC NULLS LAST, event.path"
            );
            let order = if order_by.trim().is_empty() {
                usual
            } else {
                filter::order(Some(&order_by), "", ORDERS, "", &usual)
            };
            let count = format!("SELECT count(*) FROM {FROM} WHERE {}", condition.sql);
            let sql = format!(
                "SELECT event.value, {STATE} AS state, {LIBRARY_COUNT} AS owned FROM {FROM} WHERE {} ORDER BY {order} {}",
                condition.sql,
                page.limit()
            );
            let found = page.read(conn, &count, &sql, &condition.values, from_row)?;
            Ok(ListEventsResponse {
                results: found.results,
                next_page_token: found.next_token,
                total_size: found.total_size,
                ..ListEventsResponse::default()
            })
        };
        Response::ok(self.db.read(read).await?)
    }
}
