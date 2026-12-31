//! `StepArtistService`: those who make steps (ADR-0039).

use std::collections::{BTreeSet, HashMap, HashSet};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{id::from_name_alone, text::fold};
use grooverr_indexers::{Sheet, is_nobody, split_names};
use grooverr_proto::v1::{
    GetStepArtistRequest, ListStepArtistsRequest, ListStepArtistsResponse, Release, StepArtist,
    StepArtistService, release::Type as ReleaseType,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        catalogue::Site,
        error::{self, Error},
        filter::{self, Argument, Field, Function, Kind, Order, Table},
        functions::publication_of_pack,
        page::Page,
        row,
    },
};

/// The names that mean one step artist: the first name is the step artist, and wins the ID.
/// An entry goes away when the sites use one spelling.
const ALIASES: &[(&str, &str)] = &[
    ("D.Vogan", "DVogan"),
    ("JOE2", "joe#2"),
    ("DAN.(period)", "DanPeriod"),
];

const DISPLAY_NAME: &str = "step_artist.value ->> 'displayName'";
const PUBLICATION_COUNT: &str = "ifnull(step_artist.value ->> 'publicationCount', 0)";
const LIBRARY_COUNT: &str = "ifnull(owned.count, 0)";
const ARROWCLOUD_WEEKLY_PLAY_COUNT: &str = "step_artist.value ->> 'arrowcloudWeeklyPlayCount'";
const ITGCONTENT_SCORE: &str = "step_artist.value ->> 'itgcontentScore'";
const WEEKLY_PLAY_COUNT: &str = "step_artist.value ->> 'publicationWeeklyPlayCount'";
const LATEST_PUBLISH_TIME: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', step_artist.value ->> 'latestPublishTime')";

/// The step artists, with how many of their packs the library has. The library changes on its own, so it is counted at each read.
const FROM: &str = concat!(
    "step_artist LEFT JOIN (
        SELECT artist.value AS step_artist, count(DISTINCT publication.path) AS count
            FROM (SELECT ",
    publication_of_pack!(),
    " AS path FROM pack) AS pack
            JOIN publication ON publication.path = pack.path,
                json_each(publication.value, '$.stepArtists') AS artist
            GROUP BY artist.value
    ) AS owned ON owned.step_artist = step_artist.path"
);

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: DISPLAY_NAME,
            kind: Kind::Text,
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
        Field {
            name: "itgcontent_score",
            sql: ITGCONTENT_SCORE,
            kind: Kind::Number,
        },
        Field {
            name: "latest_publish_time",
            sql: LATEST_PUBLISH_TIME,
            kind: Kind::Time,
        },
        Field {
            name: "tags",
            sql: "ifnull(json_extract(step_artist.value, '$.tags'), '[]')",
            kind: Kind::Texts,
        },
    ],
    functions: &[
        Function {
            name: "search",
            arguments: [Some(Argument::Folded), None, None],
            sql: "has_words(step_artist.search, ?)",
            number: false,
            order: None,
        },
        Function {
            name: "in_ranking",
            arguments: [
                Some(Argument::Path("step_artist_ranking", "ranking")),
                None,
                None,
            ],
            sql: "step_artist.path IN (SELECT place.step_artist FROM step_artist_ranking AS place WHERE place.ranking GLOB ?)",
            number: false,
            order: Some((
                "(SELECT min(place.position) FROM step_artist_ranking AS place WHERE place.step_artist = step_artist.path AND place.ranking GLOB ?)",
                1,
            )),
        },
    ],
    lists: &[],
};

const ORDERS: &[Order] = &[
    (
        "display_name",
        "step_artist.value ->> 'displayName' COLLATE NOCASE",
    ),
    ("publication_count", PUBLICATION_COUNT),
    ("library_publication_count", LIBRARY_COUNT),
    ("publication_weekly_play_count", WEEKLY_PLAY_COUNT),
    ("arrowcloud_weekly_play_count", ARROWCLOUD_WEEKLY_PLAY_COUNT),
    ("itgcontent_score", ITGCONTENT_SCORE),
    ("latest_publish_time", LATEST_PUBLISH_TIME),
];

struct Group {
    display_name: Option<String>,
    spellings: Vec<String>,
}

fn is_pack(release: &Release) -> bool {
    release.r#type.and_then(|kind| kind.as_known()) == Some(ReleaseType::PACK)
}

fn canonical_slug(slug: &str) -> Option<String> {
    ALIASES
        .iter()
        .find(|(first, second)| from_name_alone(first) == slug || from_name_alone(second) == slug)
        .map(|(first, _)| from_name_alone(first))
}

fn canonical_name(slug: &str) -> Option<&'static str> {
    ALIASES
        .iter()
        .find(|(first, _)| from_name_alone(first) == slug)
        .map(|(first, _)| *first)
}

/// Joins the step artists of the sites and the sheet.
pub(crate) fn join(sites: &[Site], sheet: &Sheet) -> (Vec<StepArtist>, HashMap<String, String>) {
    let known = || sites.iter().flat_map(|site| &site.step_artists);
    let mut names = known()
        .filter_map(|artist| artist.display_name.clone())
        .collect::<Vec<_>>();
    let mut seen = HashSet::new();
    for site in sites {
        for release in site.releases.iter().chain(&site.newest) {
            let Some(path) = release.path.as_deref() else {
                continue;
            };
            if !is_pack(release) || !seen.insert(path.to_owned()) {
                continue;
            }
            if let Some(credit) = release.credit.as_deref() {
                names.extend(split_names(credit));
            }
        }
    }
    for pack in &sheet.packs {
        names.extend(pack.authors.iter().cloned());
    }
    let key_of = |name: &str| {
        let slug = from_name_alone(name);
        canonical_slug(&slug).unwrap_or(slug)
    };
    let mut scores = HashMap::new();
    for artist in known() {
        if let (Some(name), Some(score)) = (&artist.display_name, artist.itgcontent_score) {
            scores.entry(key_of(name)).or_insert(score);
        }
    }
    let mut groups = HashMap::<String, Group>::new();
    let mut order = Vec::new();
    for name in names {
        let name = name.trim();
        if name.is_empty() || is_nobody(name) {
            continue;
        }
        let key = key_of(name);
        let group = groups.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            Group {
                display_name: None,
                spellings: Vec::new(),
            }
        });
        if group.display_name.is_none() {
            group.display_name =
                Some(canonical_name(&key).map_or_else(|| name.to_owned(), ToOwned::to_owned));
        }
        if !group.spellings.iter().any(|known| known == name) {
            group.spellings.push(name.to_owned());
        }
    }
    let mut artists = Vec::new();
    let mut by_slug = HashMap::new();
    for key in order {
        let group = groups.remove(&key).expect("the key was added");
        let display_name = canonical_name(&key)
            .map(ToOwned::to_owned)
            .or(group.display_name)
            .unwrap_or_default();
        let mut spellings = group.spellings;
        for (first, second) in ALIASES {
            if from_name_alone(first) == key {
                for name in [*first, *second] {
                    if !spellings.iter().any(|known| known == name) {
                        spellings.push(name.to_owned());
                    }
                }
            }
        }
        let mut aliases = Vec::new();
        for name in spellings {
            if name != display_name && !aliases.contains(&name) {
                aliases.push(name);
            }
        }
        let path = format!("step-artists/{key}");
        let artist = StepArtist {
            path: Some(path.clone()),
            display_name: Some(display_name.clone()),
            known_aliases: aliases.clone(),
            itgcontent_score: scores.get(&key).copied(),
            ..StepArtist::default()
        };
        let mut all = vec![display_name];
        all.extend(aliases);
        for name in all {
            by_slug.insert(from_name_alone(&name), path.clone());
        }
        by_slug.insert(key, path);
        artists.push(artist);
    }
    artists.sort_by(|a, b| a.path.cmp(&b.path));
    (artists, by_slug)
}

/// The paths of the step artists that these author names name.
pub(crate) fn resolve(names: &HashMap<String, String>, authors: &[&str]) -> Vec<String> {
    let mut found = BTreeSet::new();
    for name in authors {
        if let Some(path) = names.get(&from_name_alone(name)) {
            found.insert(path.clone());
        }
    }
    found.into_iter().collect()
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<StepArtist> {
    let mut artist: StepArtist = row::json(row, "value")?.unwrap_or_default();
    artist.library_publication_count = Some(row.get("owned")?);
    Ok(artist)
}

/// Reads one step artist.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn get(conn: &Connection, path: &str) -> Result<StepArtist, Error> {
    let sql = format!(
        "SELECT step_artist.value, {LIBRARY_COUNT} AS owned FROM {FROM} WHERE step_artist.path = ?"
    );
    conn.query_row(&sql, [path], from_row)
        .optional()?
        .ok_or_else(|| error::not_found(path))
}

/// The names of a step artist, each spelling once whatever its capitals.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn names(conn: &Connection, path: &str) -> Result<Vec<String>, Error> {
    let artist = get(conn, path)?;
    let mut seen = BTreeSet::new();
    Ok(artist
        .display_name
        .into_iter()
        .chain(artist.known_aliases)
        .filter(|name| seen.insert(fold(name)))
        .collect())
}

/// The step artist that a name or alias names, if there is one.
pub(crate) fn path_for_name(conn: &Connection, name: &str) -> Result<Option<String>, Error> {
    let slug = from_name_alone(name);
    Ok(conn
        .query_row(
            "SELECT step_artist FROM step_artist_name WHERE slug = ?",
            [slug],
            |row| row.get(0),
        )
        .optional()?)
}

/// Makes `credit_step_artist` from the texts of the library and the known step artist names.
///
/// # Errors
///
/// If the database cannot be written.
pub(crate) fn link_credits(conn: &Connection) -> Result<(), Error> {
    let mut names = HashMap::new();
    let mut statement = conn.prepare("SELECT slug, step_artist FROM step_artist_name")?;
    for row in statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (slug, path) = row?;
        names.entry(slug).or_insert(path);
    }
    let mut texts = BTreeSet::new();
    let mut statement = conn.prepare(
        "SELECT credit FROM steps
         UNION SELECT description FROM steps
         UNION SELECT chart_name FROM steps",
    )?;
    for text in statement.query_map([], |row| row.get::<_, Option<String>>(0))? {
        if let Some(text) = text? {
            let text = text.trim();
            if !text.is_empty() {
                texts.insert(fold(text));
            }
        }
    }
    conn.execute("DELETE FROM credit_step_artist", [])?;
    let mut insert = conn.prepare_cached(
        "INSERT OR IGNORE INTO credit_step_artist (text, step_artist) VALUES (?, ?)",
    )?;
    for text in texts {
        for path in named_by(&text, &names) {
            insert.execute(params![text, path])?;
        }
    }
    Ok(())
}

pub(crate) fn named_by(text: &str, names: &HashMap<String, String>) -> Vec<String> {
    if let Some(path) = names.get(&from_name_alone(text)) {
        return vec![path.clone()];
    }
    let parts = split_credit(text);
    if parts.len() < 2 {
        return Vec::new();
    }
    let mut found = Vec::new();
    for part in parts {
        let Some(path) = names.get(&from_name_alone(part)) else {
            return Vec::new();
        };
        if !found.contains(path) {
            found.push(path.clone());
        }
    }
    found
}

fn split_credit(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let chars = text.char_indices().collect::<Vec<_>>();
    for (index, (at, letter)) in chars.iter().enumerate() {
        let between = (*letter == 'x' || *letter == 'X') && index > 0 && index + 1 < chars.len();
        let between =
            between && chars[index - 1].1.is_whitespace() && chars[index + 1].1.is_whitespace();
        if matches!(letter, '&' | '+' | ',' | '/') || between {
            parts.push(&text[start..*at]);
            start = at + letter.len_utf8();
        }
    }
    parts.push(&text[start..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl StepArtistService for App {
    async fn get_step_artist(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetStepArtistRequest>,
    ) -> ServiceResult<StepArtist> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_step_artists(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListStepArtistsRequest>,
    ) -> ServiceResult<ListStepArtistsResponse> {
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
            let (order, order_values) = match &condition.order {
                Some(default) if order_by.trim().is_empty() => (
                    format!("{}, step_artist.path", default.sql),
                    &*default.values,
                ),
                _ => (
                    filter::order(
                        Some(&order_by),
                        "display_name",
                        ORDERS,
                        "",
                        "step_artist.path",
                    ),
                    &[][..],
                ),
            };
            let count = format!("SELECT count(*) FROM {FROM} WHERE {}", condition.sql);
            let sql = format!(
                "SELECT step_artist.value, {LIBRARY_COUNT} AS owned FROM {FROM} WHERE {} ORDER BY {order} {}",
                condition.sql,
                page.limit()
            );
            let found = page.read_ordered(
                conn,
                &count,
                &sql,
                &condition.values,
                order_values,
                from_row,
            )?;
            Ok(ListStepArtistsResponse {
                results: found.results,
                next_page_token: found.next_token,
                total_size: found.total_size,
                ..ListStepArtistsResponse::default()
            })
        };
        Response::ok(self.db.read(read).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_split_at_the_signs_and_x() {
        assert_eq!(split_credit("A & B"), ["A", "B"]);
        assert_eq!(split_credit("A x B"), ["A", "B"]);
        assert_eq!(split_credit("A, B / C + D"), ["A", "B", "C", "D"]);
        assert_eq!(split_credit("Box"), ["Box"]);
    }
}
