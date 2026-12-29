//! `ChartService`: steps, which are the same chart in all songs that have them.

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    Chart, ChartService, Difficulty, GetChartRequest, ListChartsRequest, ListChartsResponse,
    StepsType, chart::Steps,
};
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, List, Order, Table},
        functions,
        page::{self, Page},
        row,
    },
    song,
};

/// `song` is the one with its first steps.
const FROM: &str = "FROM chart JOIN song ON song.id = chart.song";

const TABLE: Table = Table {
    fields: &[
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
            name: "create_time",
            sql: "chart.create_time",
            kind: Kind::Time,
        },
        Field {
            name: "stats",
            sql: "chart.stats",
            kind: Kind::Message,
        },
        Field {
            name: "stats.step_count",
            sql: "chart.stats ->> '$.stepCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.jump_count",
            sql: "chart.stats ->> '$.jumpCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.hand_count",
            sql: "chart.stats ->> '$.handCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.hold_count",
            sql: "chart.stats ->> '$.holdCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.roll_count",
            sql: "chart.stats ->> '$.rollCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.mine_count",
            sql: "chart.stats ->> '$.mineCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.lift_count",
            sql: "chart.stats ->> '$.liftCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.fake_count",
            sql: "chart.stats ->> '$.fakeCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.arrow_count",
            sql: "chart.stats ->> '$.arrowCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.peak_notes_per_second",
            sql: "chart.stats ->> '$.peakNotesPerSecond'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.measure_count",
            sql: "chart.stats ->> '$.measureCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.stream_measure_count",
            sql: "chart.stats ->> '$.streamMeasureCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.matrix_rating",
            sql: "chart.stats ->> '$.matrixRating'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.crossover_count",
            sql: "chart.stats ->> '$.crossoverCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.half_crossover_count",
            sql: "chart.stats ->> '$.halfCrossoverCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.full_crossover_count",
            sql: "chart.stats ->> '$.fullCrossoverCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.footswitch_count",
            sql: "chart.stats ->> '$.footswitchCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.up_footswitch_count",
            sql: "chart.stats ->> '$.upFootswitchCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.down_footswitch_count",
            sql: "chart.stats ->> '$.downFootswitchCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.sideswitch_count",
            sql: "chart.stats ->> '$.sideswitchCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.jack_count",
            sql: "chart.stats ->> '$.jackCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.bracket_count",
            sql: "chart.stats ->> '$.bracketCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.doublestep_count",
            sql: "chart.stats ->> '$.doublestepCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.anchor_count",
            sql: "chart.stats ->> '$.patterns.anchorCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.triangle_count",
            sql: "chart.stats ->> '$.patterns.triangleCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.box_count",
            sql: "chart.stats ->> '$.patterns.boxCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.tower_count",
            sql: "chart.stats ->> '$.patterns.towerCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.dorito_count",
            sql: "chart.stats ->> '$.patterns.doritoCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.hip_breaker_count",
            sql: "chart.stats ->> '$.patterns.hipBreakerCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.copter_count",
            sql: "chart.stats ->> '$.patterns.copterCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.spiral_count",
            sql: "chart.stats ->> '$.patterns.spiralCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.staircase_count",
            sql: "chart.stats ->> '$.patterns.staircaseCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.sweep_count",
            sql: "chart.stats ->> '$.patterns.sweepCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.candle_count",
            sql: "chart.stats ->> '$.patterns.candleCount'",
            kind: Kind::Number,
        },
        Field {
            name: "stats.patterns.mono_count",
            sql: "chart.stats ->> '$.patterns.monoCount'",
            kind: Kind::Number,
        },
    ],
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
        ],
    }],
};

const ORDERS: &[Order] = &[
    ("display_name", "song.display_name COLLATE NOCASE"),
    ("artist", "song.artist COLLATE NOCASE"),
    ("level", "chart.level"),
    ("length_seconds", "song.length_seconds"),
    ("create_time", "chart.create_time"),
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
            &format!("{SELECT} {FROM} WHERE chart.path = ?"),
            [path],
            from_row,
        )
        .optional()?;
    with_steps(conn, chart.ok_or_else(|| error::not_found(path))?)
}

fn with_steps(conn: &Connection, chart: Chart) -> Result<Chart, Error> {
    let sql =
        "SELECT song.path AS song_path, steps.* FROM chart JOIN steps ON steps.chart = chart.id
            JOIN song ON song.id = steps.song
        WHERE chart.path = ? ORDER BY steps.level, song.path, steps.position";
    let mut steps = conn.prepare_cached(sql)?;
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
    let sql = format!("SELECT count(*) {FROM} WHERE {}", condition.sql);
    let total = conn.query_row(&sql, params_from_iter(&condition.values), |row| row.get(0))?;
    let shuffled = format!("shuffle(chart.id, {})", page.seed);
    let default = "display_name,level";
    let order = filter::order(Some(order_by), default, ORDERS, &shuffled, "chart.path");
    let sql = format!(
        // Only the IDs are sorted, and not all of each row: else the last pages of a long list are slow.
        "{SELECT} {FROM} WHERE chart.id IN (SELECT chart.id {FROM} WHERE {} ORDER BY {order} LIMIT {} OFFSET {})
            ORDER BY {order}",
        condition.sql, page.size, page.offset
    );
    let mut charts = conn.prepare(&sql)?;
    let charts = charts.query_map(params_from_iter(&condition.values), from_row)?;
    let results = charts.map(|chart| with_steps(conn, chart?));
    Ok(ListChartsResponse {
        results: results.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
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
