//! `ChartService`: steps, which are the same chart in all songs that have them.

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    Chart, ChartService, Difficulty, GetChartRequest, ListChartsRequest, ListChartsResponse,
    StepsType, chart::Steps,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, List, Order, Table},
        functions,
        page::Page,
        row,
    },
    song,
};

/// `song` is the one with its first steps.
const FROM: &str = "FROM chart JOIN song ON song.id = chart.song";

/// By all players together. A play of a course counts only for the course.
const PLAY_COUNT: &str = "(SELECT count(*) FROM play WHERE play.type = 'CHART' AND play.hash = substr(chart.path, length('charts/') + 1))";

const STEP_ARTISTS: &str = "COALESCE((SELECT json_group_array(step_artist) FROM (
    SELECT DISTINCT link.step_artist FROM credit_step_artist link
    WHERE link.text IN (fold(ifnull(steps.credit, '')), fold(ifnull(steps.description, '')), fold(ifnull(steps.chart_name, '')))
    ORDER BY link.step_artist)), '[]')";

const FIELDS: &[Field] = &[
    Field {
        name: "path",
        sql: "chart.path",
        kind: Kind::Path(Some(("chart", "path"))),
    },
    Field {
        name: "display_name",
        sql: "song.display_name",
        kind: Kind::Text,
    },
    Field {
        name: "artist",
        sql: "song.artist",
        kind: Kind::Text,
    },
    Field {
        name: "steps_type",
        sql: "chart.steps_type",
        kind: Kind::Name(filter::names::<StepsType>),
    },
    Field {
        name: "length_seconds",
        sql: "song.length_seconds",
        kind: Kind::Number,
    },
    Field {
        name: "min_bpm",
        sql: "chart.min_bpm",
        kind: Kind::Number,
    },
    Field {
        name: "max_bpm",
        sql: "chart.max_bpm",
        kind: Kind::Number,
    },
    Field {
        name: "play_count",
        sql: PLAY_COUNT,
        kind: Kind::Number,
    },
    Field {
        name: "create_time",
        sql: "chart.create_time",
        kind: Kind::Time,
    },
    Field {
        name: "stats",
        sql: "chart.stats",
        kind: Kind::Message,
    },
];

const TABLE: Table = Table {
    fields: &filter::join::<{ FIELDS.len() + song::STATS.len() }>(FIELDS, song::STATS),
    functions: functions::CHART,
    lists: &[List {
        name: "steps",
        sql: "chart.id IN (SELECT steps.chart FROM steps JOIN song ON song.id = steps.song WHERE {})",
        fields: &[
            Field {
                name: "level",
                sql: "steps.level",
                kind: Kind::Number,
            },
            Field {
                name: "difficulty",
                sql: "steps.difficulty",
                kind: Kind::Name(filter::names::<Difficulty>),
            },
            Field {
                name: "song",
                sql: "song.path",
                kind: Kind::Path(Some(("song", "path"))),
            },
            Field {
                name: "credit",
                sql: "steps.credit",
                kind: Kind::Text,
            },
            Field {
                name: "description",
                sql: "steps.description",
                kind: Kind::Text,
            },
            Field {
                name: "chart_name",
                sql: "steps.chart_name",
                kind: Kind::Text,
            },
            Field {
                name: "has_attacks",
                sql: "steps.has_attacks",
                kind: Kind::Flag,
            },
            Field {
                name: "step_artists",
                sql: STEP_ARTISTS,
                kind: Kind::Texts,
            },
        ],
    }],
};

const ORDERS: &[Order] = &[
    ("display_name", "song.display_name COLLATE NOCASE"),
    ("artist", "song.artist COLLATE NOCASE"),
    ("level", "chart.level"),
    ("length_seconds", "song.length_seconds"),
    ("min_bpm", "chart.min_bpm"),
    ("max_bpm", "chart.max_bpm"),
    (
        "stats.peak_notes_per_second",
        "chart.stats ->> '$.peakNotesPerSecond'",
    ),
    (
        "stats.mean_notes_per_second",
        "chart.stats ->> '$.meanNotesPerSecond'",
    ),
    (
        "stats.movement_rating",
        "chart.stats ->> '$.movementRating'",
    ),
    ("create_time", "chart.create_time"),
    ("play_count", PLAY_COUNT),
];

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl ChartService for App {
    async fn get_chart(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetChartRequest>,
    ) -> ServiceResult<Chart> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_charts(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListChartsRequest>,
    ) -> ServiceResult<ListChartsResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter, &order_by],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, &order_by, &page);
        Response::ok(self.db.read(read).await?)
    }
}

/// Without `steps`, which are in more rows.
fn from_row(row: &Row<'_>) -> rusqlite::Result<Chart> {
    Ok(Chart {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        display_name: row.get("display_name")?,
        artist: row.get("artist")?,
        steps_type: row::value(row, "steps_type")?,
        simfile_steps_type: row.get("simfile_steps_type")?,
        length_seconds: row.get("length_seconds")?,
        min_bpm: row.get("min_bpm")?,
        max_bpm: row.get("max_bpm")?,
        stats: row::json(row, "stats")?.into(),
        play_count: row.get("play_count")?,
        ..Chart::default()
    })
}

const SELECT: &str =
    "SELECT chart.path, chart.create_time, song.display_name, song.artist, chart.steps_type,
    chart.simfile_steps_type, song.length_seconds, chart.min_bpm, chart.max_bpm, chart.stats";

/// Reads one chart.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Chart, Error> {
    let chart = conn
        .query_row(
            &format!("{SELECT}, {PLAY_COUNT} AS play_count {FROM} WHERE chart.path = ?"),
            [path],
            from_row,
        )
        .optional()?;
    with_steps(conn, chart.ok_or_else(|| error::not_found(path))?)
}

fn with_steps(conn: &Connection, chart: Chart) -> Result<Chart, Error> {
    let sql = format!(
        "SELECT song.path AS song_path, steps.*, {STEP_ARTISTS} AS step_artists
        FROM chart JOIN steps ON steps.chart = chart.id
            JOIN song ON song.id = steps.song
        WHERE chart.path = ? ORDER BY steps.level, song.path, steps.position"
    );
    let mut steps = conn.prepare_cached(&sql)?;
    let steps = steps.query_map([&chart.path], |row| {
        Ok(Steps {
            song: row.get("song_path")?,
            difficulty: row::value(row, "difficulty")?,
            level: row.get("level")?,
            credit: row.get("credit")?,
            description: row.get("description")?,
            chart_name: row.get("chart_name")?,
            display_bpm: row.get("display_bpm")?,
            has_attacks: row.get("has_attacks")?,
            step_artists: row::json(row, "step_artists")?.unwrap_or_default(),
            ..Steps::default()
        })
    })?;
    Ok(Chart {
        steps: steps.collect::<Result<_, _>>()?,
        ..chart
    })
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    order_by: &str,
    page: &Page,
) -> Result<ListChartsResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let count = format!("SELECT count(*) {FROM} WHERE {}", condition.sql);
    let shuffled = format!("shuffle(chart.id, {})", page.seed);
    let default = "display_name,level";
    let usual = filter::order(Some(order_by), default, ORDERS, &shuffled, "chart.path");
    let (order, order_values) = condition.best_first(Some(order_by), usual);
    let limit = page.limit();
    let sql = format!(
        // Only the IDs are sorted, and not all of each row: else the last pages of a long list are slow.
        "{SELECT}, {PLAY_COUNT} AS play_count {FROM} WHERE chart.id IN (SELECT chart.id {FROM} WHERE {} ORDER BY {order} {limit})
            ORDER BY {order}",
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
    let results = found.results.into_iter();
    let results = results.map(|chart| with_steps(conn, chart));
    Ok(ListChartsResponse {
        results: results.collect::<Result<_, _>>()?,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListChartsResponse::default()
    })
}

/// Writes the charts of a song that was just written, in the order of the simfile. [`settle`] must follow in the end.
///
/// # Errors
///
/// If the database cannot be written.
pub fn insert(conn: &Connection, song: i64, charts: &[Chart]) -> Result<(), Error> {
    let sql = "INSERT INTO chart (path, song, level, steps_type, simfile_steps_type, min_bpm, max_bpm, stats, create_time)
        SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, create_time FROM song WHERE id = ?2
        ON CONFLICT (path) DO UPDATE SET stats = excluded.stats RETURNING id";
    let mut insert = conn.prepare_cached(sql)?;
    let sql = "INSERT INTO steps (song, position, chart, difficulty, level, credit, description, chart_name, display_bpm,
            has_attacks, artist_text)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    let mut insert_steps = conn.prepare_cached(sql)?;
    for (position, chart) in (0_i64..).zip(charts) {
        let steps_type = chart.steps_type.and_then(|value| value.as_known());
        let stats = chart.stats.as_option().map(serde_json::to_string);
        let stats = stats.transpose().map_err(|error| error::internal(&error))?;
        for steps in &chart.steps {
            let id = insert.query_row(
                params![
                    chart.path,
                    song,
                    steps.level,
                    steps_type.map(row::name),
                    chart.simfile_steps_type,
                    chart.min_bpm,
                    chart.max_bpm,
                    stats,
                ],
                |row| row.get::<_, i64>(0),
            )?;
            let difficulty = steps.difficulty.and_then(|value| value.as_known());
            insert_steps.execute(params![
                song,
                position,
                id,
                difficulty.map(row::name),
                steps.level,
                steps.credit,
                steps.description,
                steps.chart_name,
                steps.display_bpm,
                steps.has_attacks,
                song::artist_text([&steps.credit, &steps.description, &steps.chart_name]),
            ])?;
        }
    }
    Ok(())
}

/// Takes out the charts that no song has any more, and finds the first steps of the others. Call it after songs came or
/// went.
///
/// # Errors
///
/// If the database cannot be written.
pub fn settle(conn: &Connection) -> Result<(), Error> {
    conn.execute(
        "DELETE FROM chart WHERE id NOT IN (SELECT chart FROM steps)",
        [],
    )?;
    let sql = "UPDATE chart SET song = first.song, level = first.level, create_time = first.create_time
        FROM (SELECT steps.chart, steps.song, steps.level,
                min(song.create_time) OVER (PARTITION BY steps.chart) AS create_time,
                row_number() OVER (PARTITION BY steps.chart ORDER BY steps.level, song.path, steps.position) AS place
            FROM steps JOIN song ON song.id = steps.song) first
        WHERE first.chart = chart.id AND first.place = 1
            AND (chart.song, chart.level, chart.create_time) IS NOT (first.song, first.level, first.create_time)";
    conn.execute(sql, [])?;
    Ok(())
}
