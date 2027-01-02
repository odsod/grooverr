//! `SitePlayService`: what the chosen players of sites played (ADR-0046). The worker of each site reads them.

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_proto::v1::{
    GetSitePlayRequest, ListSitePlaysRequest, ListSitePlaysResponse, SitePlay, SitePlayService,
    StepsType, site_play::Played,
};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table, or_any},
        functions::asked_site_profiles,
        page::Page,
        row,
    },
    site_profile,
};

const STEPS_TYPE: &str = "ifnull(chart.steps_type, site_play.steps_type)";
const LEVEL: &str = "ifnull(chart.level, site_play.level)";
const PUBLICATION_SONG: &str = "(SELECT chart_publication_song.path FROM chart_publication_song
    WHERE chart_publication_song.hash = site_play.hash AND chart_publication_song.most_played)";

const FROM: &str = "FROM site_play
    LEFT JOIN chart ON chart.path = 'charts/' || site_play.hash
    LEFT JOIN song ON song.id = chart.song";

const fn field(name: &'static str, sql: &'static str, kind: Kind) -> Field {
    Field { name, sql, kind }
}

const TABLE: Table = Table {
    fields: &[
        field("display_name", "site_play.display_name", Kind::Text),
        field("artist", "site_play.artist", Kind::Text),
        field(
            "unresolved_chart",
            "CASE WHEN chart.path IS NULL THEN site_play.hash END",
            Kind::Text,
        ),
        field("site_profile", "site_play.player", Kind::Path(None)),
        field("chart", "chart.path", Kind::Path(Some(("chart", "path")))),
        field("song", "song.path", Kind::Path(Some(("song", "path")))),
        field("publication_song", PUBLICATION_SONG, Kind::Path(None)),
        field(
            "steps_type",
            STEPS_TYPE,
            Kind::Name(filter::names::<StepsType>),
        ),
        field("level", LEVEL, Kind::Number),
        field("score_percent", "site_play.score_percent", Kind::Number),
        field(
            "ex_score_percent",
            "site_play.ex_score_percent",
            Kind::Number,
        ),
        field("music_rate", "site_play.music_rate", Kind::Number),
        field("receive_time", "site_play.receive_time", Kind::Time),
    ],
    functions: &[],
    lists: &[],
};

const ORDERS: &[Order] = &[
    ("receive_time", "site_play.receive_time"),
    ("display_name", "site_play.display_name COLLATE NOCASE"),
    ("level", LEVEL),
    ("score_percent", "site_play.score_percent"),
    ("ex_score_percent", "site_play.ex_score_percent"),
];

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl SitePlayService for App {
    async fn get_site_play(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetSitePlayRequest>,
    ) -> ServiceResult<SitePlay> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_site_plays(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListSitePlaysRequest>,
    ) -> ServiceResult<ListSitePlaysResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let parent = request.parent.expect("required");
        let filter = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&parent, &filter, &order_by],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &parent, &filter, &order_by, &page);
        Response::ok(self.db.read(read).await?)
    }
}

fn select() -> String {
    format!(
        "SELECT site_play.player || '/plays/' || site_play.id AS path, site_play.hash,
            site_play.display_name, site_play.artist, chart.path AS chart, song.path AS song,
            {PUBLICATION_SONG} AS publication_song, {STEPS_TYPE} AS steps_type, {LEVEL} AS level,
            site_play.score_percent, site_play.ex_score_percent, site_play.music_rate, site_play.receive_time
        {FROM}"
    )
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<SitePlay> {
    let chart = row.get::<_, Option<String>>("chart")?;
    let played = match chart {
        Some(chart) => Played::Chart(chart),
        None => Played::UnresolvedChart(row.get("hash")?),
    };
    Ok(SitePlay {
        path: row.get("path")?,
        site_profile: row.get::<_, String>("path").map(|path| id::parent(&path))?,
        display_name: row.get("display_name")?,
        artist: row.get("artist")?,
        played: Some(played),
        song: row.get("song")?,
        publication_song: row.get("publication_song")?,
        steps_type: row::value::<StepsType>(row, "steps_type")?,
        level: row.get("level")?,
        score_percent: row.get("score_percent")?,
        ex_score_percent: row.get("ex_score_percent")?,
        music_rate: row.get("music_rate")?,
        receive_time: row::time(row, "receive_time")?.into(),
        ..SitePlay::default()
    })
}

/// Reads one play.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<SitePlay, Error> {
    let (player, id) = path
        .split_once("/plays/")
        .ok_or_else(|| error::not_found(path))?;
    let sql = format!(
        "{} WHERE site_play.player = ? AND site_play.id = ?",
        select()
    );
    let play = conn.query_row(&sql, [player, id], from_row).optional()?;
    play.ok_or_else(|| error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    parent: &str,
    filter: &str,
    order_by: &str,
    page: &Page,
) -> Result<ListSitePlaysResponse, Error> {
    let asked = parent.split('/').map(or_any).collect::<Vec<_>>().join("/");
    if asked == parent {
        site_profile::get(conn, parent)?;
    }
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let mut values = vec![asked.into()];
    values.extend(condition.values);
    let of_players = concat!("site_play.player IN ", asked_site_profiles!());
    let where_sql = format!("{of_players} AND {}", condition.sql);
    let count = format!("SELECT count(*) {FROM} WHERE {where_sql}");
    let order = filter::order(
        Some(order_by),
        "-receive_time",
        ORDERS,
        "",
        "site_play.player, site_play.id",
    );
    let sql = format!(
        "{} WHERE {where_sql} ORDER BY {order} {}",
        select(),
        page.limit()
    );
    let found = page.read(conn, &count, &sql, &values, from_row)?;
    Ok(ListSitePlaysResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListSitePlaysResponse::default()
    })
}
