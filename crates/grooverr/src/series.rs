//! `SeriesService`: packs that belong together. A series has no table: it is what its packs say.

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetSeriesRequest, ListSeriesRequest, ListSeriesResponse, Series, SeriesService, StepsType,
};
use rusqlite::{Connection, OptionalExtension, Row, params_from_iter};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Table},
        functions,
        media::{self, MediaFile},
        page::{self, Page},
        row,
    },
};

/// As a table, for the filter too.
const FROM: &str = "(SELECT pack.series AS path, min(pack.series_display_name) AS display_name,
        count(DISTINCT pack.id) AS pack_count, count(song.id) AS song_count, max(pack.banner IS NOT NULL) AS has_banner
    FROM pack LEFT JOIN song ON song.pack = pack.id WHERE pack.series IS NOT NULL GROUP BY pack.series) series";

const STEPS_TYPES: &str = "(SELECT json_group_array(DISTINCT chart.steps_type) FROM pack JOIN song ON song.pack = pack.id
    JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart WHERE pack.series = series.path)";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "series.display_name",
            kind: Kind::Text,
        },
        Field {
            name: "pack_count",
            sql: "series.pack_count",
            kind: Kind::Number,
        },
        Field {
            name: "song_count",
            sql: "series.song_count",
            kind: Kind::Number,
        },
        Field {
            name: "steps_types",
            sql: STEPS_TYPES,
            kind: Kind::Texts,
        },
        Field {
            name: "steps_types.size()",
            sql: "(SELECT count(DISTINCT chart.steps_type) FROM pack JOIN song ON song.pack = pack.id
                JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart WHERE pack.series = series.path)",
            kind: Kind::Number,
        },
    ],
    functions: functions::SERIES,
    lists: &[],
};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl SeriesService for App {
    async fn get_series(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetSeriesRequest>,
    ) -> ServiceResult<Series> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_series(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListSeriesRequest>,
    ) -> ServiceResult<ListSeriesResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, &page);
        Response::ok(self.db.read(read).await?)
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Series> {
    let path = row.get::<_, String>("path")?;
    let has_banner = row.get::<_, bool>("has_banner")?;
    Ok(Series {
        display_name: row.get("display_name")?,
        pack_count: row.get("pack_count")?,
        song_count: row.get("song_count")?,
        steps_types: row::values::<StepsType>(row, "steps_types")?,
        banner_url: has_banner.then(|| media::url(&path, "banner")),
        path: Some(path),
        ..Series::default()
    })
}

/// Reads one series.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Series, Error> {
    let sql =
        format!("SELECT series.*, {STEPS_TYPES} AS steps_types FROM {FROM} WHERE series.path = ?");
    let series = conn.query_row(&sql, [path], from_row).optional()?;
    series.ok_or_else(|| error::not_found(path))
}

/// The file for `/media/{path}/{kind}`, if there is one. The banner is that of its first pack with one.
///
/// # Errors
///
/// If the database cannot be read.
pub fn media_file(conn: &Connection, path: &str, kind: &str) -> Result<Option<MediaFile>, Error> {
    if kind != "banner" {
        return Ok(None);
    }
    let sql =
        "SELECT library.folder, pack.banner FROM pack JOIN library ON library.path = pack.library
        WHERE pack.series = ? AND pack.banner IS NOT NULL ORDER BY pack.path LIMIT 1";
    let found = conn.query_row(sql, [path], media::from_row).optional()?;
    Ok(found.flatten())
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    page: &Page,
) -> Result<ListSeriesResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let sql = format!("SELECT count(*) FROM {FROM} WHERE {}", condition.sql);
    let total = conn.query_row(&sql, params_from_iter(&condition.values), |row| row.get(0))?;
    let sql = format!(
        "SELECT series.*, {STEPS_TYPES} AS steps_types FROM {FROM} WHERE {}
            ORDER BY series.display_name COLLATE NOCASE, series.path LIMIT {} OFFSET {}",
        condition.sql, page.size, page.offset
    );
    let mut series = conn.prepare(&sql)?;
    let series = series.query_map(params_from_iter(&condition.values), from_row)?;
    Ok(ListSeriesResponse {
        results: series.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListSeriesResponse::default()
    })
}
