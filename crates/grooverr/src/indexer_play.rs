//! `IndexerPlayService`: what the chosen players of sites played (ADR-0046). The worker of each site reads them.

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetIndexerPlayRequest, IndexerPlay, IndexerPlayService, ListIndexerPlaysRequest,
    ListIndexerPlaysResponse, StepsType, indexer_play::Played,
};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    app::App,
    indexer_player,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table, or_any},
        functions::asked_indexer_players,
        page::Page,
        row,
    },
};

const STEPS_TYPE: &str = "ifnull(chart.steps_type, indexer_play.steps_type)";
const LEVEL: &str = "ifnull(chart.level, indexer_play.level)";
const PUBLICATION_SONG: &str = "(SELECT chart_publication_song.path FROM chart_publication_song
    WHERE chart_publication_song.hash = indexer_play.hash AND chart_publication_song.most_played)";

const FROM: &str = "FROM indexer_play
    LEFT JOIN chart ON chart.path = 'charts/' || indexer_play.hash
    LEFT JOIN song ON song.id = chart.song";

const fn field(name: &'static str, sql: &'static str, kind: Kind) -> Field {
    Field { name, sql, kind }
}

const TABLE: Table = Table {
    fields: &[
        field("display_name", "indexer_play.display_name", Kind::Text),
        field("artist", "indexer_play.artist", Kind::Text),
        field(
            "unresolved_chart",
            "CASE WHEN chart.path IS NULL THEN indexer_play.hash END",
            Kind::Text,
        ),
        field("chart", "chart.path", Kind::Path(Some(("chart", "path")))),
        field("song", "song.path", Kind::Path(Some(("song", "path")))),
        field("publication_song", PUBLICATION_SONG, Kind::Path(None)),
        field(
            "steps_type",
            STEPS_TYPE,
            Kind::Name(filter::names::<StepsType>),
        ),
        field("level", LEVEL, Kind::Number),
        field("score_percent", "indexer_play.score_percent", Kind::Number),
        field(
            "ex_score_percent",
            "indexer_play.ex_score_percent",
            Kind::Number,
        ),
        field("music_rate", "indexer_play.music_rate", Kind::Number),
        field("receive_time", "indexer_play.receive_time", Kind::Time),
    ],
    functions: &[],
    lists: &[],
};

const ORDERS: &[Order] = &[
    ("receive_time", "indexer_play.receive_time"),
    ("display_name", "indexer_play.display_name COLLATE NOCASE"),
    ("level", LEVEL),
    ("score_percent", "indexer_play.score_percent"),
    ("ex_score_percent", "indexer_play.ex_score_percent"),
];

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl IndexerPlayService for App {
    async fn get_indexer_play(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetIndexerPlayRequest>,
    ) -> ServiceResult<IndexerPlay> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_indexer_plays(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListIndexerPlaysRequest>,
    ) -> ServiceResult<ListIndexerPlaysResponse> {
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
        "SELECT indexer_play.player || '/plays/' || indexer_play.id AS path, indexer_play.hash,
            indexer_play.display_name, indexer_play.artist, chart.path AS chart, song.path AS song,
            {PUBLICATION_SONG} AS publication_song, {STEPS_TYPE} AS steps_type, {LEVEL} AS level,
            indexer_play.score_percent, indexer_play.ex_score_percent, indexer_play.music_rate, indexer_play.receive_time
        {FROM}"
    )
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<IndexerPlay> {
    let chart = row.get::<_, Option<String>>("chart")?;
    let played = match chart {
        Some(chart) => Played::Chart(chart),
        None => Played::UnresolvedChart(row.get("hash")?),
    };
    Ok(IndexerPlay {
        path: row.get("path")?,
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
        ..IndexerPlay::default()
    })
}

/// Reads one play.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<IndexerPlay, Error> {
    let (player, id) = path
        .split_once("/plays/")
        .ok_or_else(|| error::not_found(path))?;
    let sql = format!(
        "{} WHERE indexer_play.player = ? AND indexer_play.id = ?",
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
) -> Result<ListIndexerPlaysResponse, Error> {
    let asked = parent.split('/').map(or_any).collect::<Vec<_>>().join("/");
    if asked == parent {
        indexer_player::get(conn, parent)?;
    }
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let mut values = vec![asked.into()];
    values.extend(condition.values);
    let of_players = concat!("indexer_play.player IN ", asked_indexer_players!());
    let where_sql = format!("{of_players} AND {}", condition.sql);
    let count = format!("SELECT count(*) {FROM} WHERE {where_sql}");
    let order = filter::order(
        Some(order_by),
        "-receive_time",
        ORDERS,
        "",
        "indexer_play.player, indexer_play.id",
    );
    let sql = format!(
        "{} WHERE {where_sql} ORDER BY {order} {}",
        select(),
        page.limit()
    );
    let found = page.read(conn, &count, &sql, &values, from_row)?;
    Ok(ListIndexerPlaysResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListIndexerPlaysResponse::default()
    })
}
