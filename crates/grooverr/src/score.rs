//! `ScoreService`: plays of charts and courses. The truth is in the local score files of each profile, which only the game
//! writes (ADR-0005).

mod files;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    DeleteScoreRequest, GetScoreRequest, ListScoresRequest, ListScoresResponse, Score,
    ScoreService, StepsType,
    score::{Grade, Judgments, Played, Type},
};
use rusqlite::{Connection, OptionalExtension, Row};

pub use self::files::read_files;
use crate::{
    app::App,
    player,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table},
        page::Page,
        row,
        work::blocking,
    },
};

const SELECT: &str = "SELECT score.path, score.type, score.hash, score.play_time,
    score.score_percent, score.ex_score_percent, score.hard_ex_score_percent, score.grade,
    score.passed, score.fail_offset_seconds, score.music_rate, score.judgments,
    chart.path AS chart_path, song.path AS song_path, song.display_name AS display_name,
    chart.steps_type, chart.level";

const FROM: &str = "FROM score
    JOIN player ON player.id = score.player
    LEFT JOIN chart ON score.type = 'CHART' AND chart.path = 'charts/' || score.hash
    LEFT JOIN song ON song.id = chart.song";

// The filter names come from `score.proto`. The numbers of the judgments are in `score.judgments`.
const FIELDS: &[Field] = &[
    Field {
        name: "display_name",
        sql: "song.display_name",
        kind: Kind::Text,
    },
    Field {
        name: "chart",
        sql: "chart.path",
        kind: Kind::Path(Some(("chart", "path"))),
    },
    Field {
        name: "course",
        sql: "NULL",
        kind: Kind::Path(Some(("course", "path"))),
    },
    Field {
        name: "song",
        sql: "song.path",
        kind: Kind::Path(Some(("song", "path"))),
    },
    Field {
        name: "unresolved_chart",
        sql: "CASE WHEN score.type = 'CHART' AND chart.path IS NULL THEN score.hash END",
        kind: Kind::Text,
    },
    Field {
        name: "unresolved_course",
        sql: "CASE WHEN score.type = 'COURSE' THEN score.hash END",
        kind: Kind::Text,
    },
    Field {
        name: "type",
        sql: "score.type",
        kind: Kind::Name(filter::names::<Type>),
    },
    Field {
        name: "steps_type",
        sql: "chart.steps_type",
        kind: Kind::Name(filter::names::<StepsType>),
    },
    Field {
        name: "grade",
        sql: "score.grade",
        kind: Kind::Name(filter::names::<Grade>),
    },
    Field {
        name: "passed",
        sql: "score.passed",
        kind: Kind::Flag,
    },
    Field {
        name: "level",
        sql: "chart.level",
        kind: Kind::Number,
    },
    Field {
        name: "score_percent",
        sql: "score.score_percent",
        kind: Kind::Number,
    },
    Field {
        name: "ex_score_percent",
        sql: "score.ex_score_percent",
        kind: Kind::Number,
    },
    Field {
        name: "hard_ex_score_percent",
        sql: "score.hard_ex_score_percent",
        kind: Kind::Number,
    },
    Field {
        name: "music_rate",
        sql: "score.music_rate",
        kind: Kind::Number,
    },
    Field {
        name: "play_time",
        sql: "score.play_time",
        kind: Kind::Time,
    },
    Field {
        name: "judgments.fantastic_count",
        sql: "score.judgments ->> '$.fantasticCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.excellent_count",
        sql: "score.judgments ->> '$.excellentCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.great_count",
        sql: "score.judgments ->> '$.greatCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.decent_count",
        sql: "score.judgments ->> '$.decentCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.way_off_count",
        sql: "score.judgments ->> '$.wayOffCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.miss_count",
        sql: "score.judgments ->> '$.missCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.held_hold_count",
        sql: "score.judgments ->> '$.heldHoldCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.hold_count",
        sql: "score.judgments ->> '$.holdCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.held_roll_count",
        sql: "score.judgments ->> '$.heldRollCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.roll_count",
        sql: "score.judgments ->> '$.rollCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.avoided_mine_count",
        sql: "score.judgments ->> '$.avoidedMineCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.mine_count",
        sql: "score.judgments ->> '$.mineCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.hit_hand_count",
        sql: "score.judgments ->> '$.hitHandCount'",
        kind: Kind::Number,
    },
];

/// What a filter for scores supports.
const TABLE: Table = Table {
    fields: FIELDS,
    functions: &[],
    lists: &[],
};

const ORDERS: &[Order] = &[
    ("play_time", "score.play_time"),
    ("display_name", "song.display_name COLLATE NOCASE"),
    ("level", "chart.level"),
    ("score_percent", "score.score_percent"),
    ("ex_score_percent", "score.ex_score_percent"),
];

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl ScoreService for App {
    async fn get_score(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetScoreRequest>,
    ) -> ServiceResult<Score> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_scores(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListScoresRequest>,
    ) -> ServiceResult<ListScoresResponse> {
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

    async fn delete_score(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteScoreRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        let files = self.files.lock().await;
        let wanted = path.clone();
        let read = move |conn: &Connection| {
            let score = get(conn, &wanted)?;
            let (player, id) = wanted.split_once("/scores/").expect("a player");
            Ok((player::folder(conn, player)?.folder, id.to_owned(), score))
        };
        let (profile, id, score) = self.db.read(read).await?;
        blocking(move || files::delete(&files, &profile, &id)).await?;
        let deleted = self.db.write(Caller::of(&ctx), move |tx, changes| {
            tx.execute("DELETE FROM score WHERE path = ?", [&path])?;
            changes.delete(&path, score.display_name.as_deref().unwrap_or_default());
            Ok(())
        });
        deleted.await?;
        Response::ok(Empty::default())
    }
}

/// The chart of a score, when the library has it.
struct ChartInfo {
    /// The path of the chart.
    chart: String,
    /// The path of the song.
    song: String,
    /// The steps type.
    steps_type: buffa::EnumValue<StepsType>,
    /// The level.
    level: i32,
}

/// What a score is on, and the song fields that come with it.
struct PlayedParts {
    /// The chart or course that was played.
    played: Played,
    /// The path of the song, when the chart is resolved.
    song: Option<String>,
    /// The steps type, when the chart is resolved.
    steps_type: Option<buffa::EnumValue<StepsType>>,
    /// The level, when the chart is resolved.
    level: Option<i32>,
}

/// One score as the API sends it.
fn from_row(row: &Row<'_>) -> rusqlite::Result<Score> {
    let kind = row::known::<Type>(row, "type")?;
    let hash: String = row.get("hash")?;
    let chart_path = row.get::<_, Option<String>>("chart_path")?;
    let song_path = row.get::<_, Option<String>>("song_path")?;
    let steps_type = row::value::<StepsType>(row, "steps_type")?;
    let level = row.get::<_, Option<i32>>("level")?;
    let chart = match (chart_path, song_path, steps_type, level) {
        (Some(chart), Some(song), Some(steps_type), Some(level)) => Some(ChartInfo {
            chart,
            song,
            steps_type,
            level,
        }),
        _ => None,
    };
    let unresolved = |hash: &str, course: bool| PlayedParts {
        played: if course {
            Played::UnresolvedCourse(hash.to_owned())
        } else {
            Played::UnresolvedChart(hash.to_owned())
        },
        song: None,
        steps_type: None,
        level: None,
    };
    let parts = match kind {
        Type::COURSE => unresolved(&hash, true),
        Type::CHART => match chart {
            Some(chart) => PlayedParts {
                played: Played::Chart(chart.chart),
                song: Some(chart.song),
                steps_type: Some(chart.steps_type),
                level: Some(chart.level),
            },
            None => unresolved(&hash, false),
        },
        Type::TYPE_UNSPECIFIED => unresolved(&hash, false),
    };
    let chart_resolved = matches!(parts.played, Played::Chart(_));
    let display_name = if chart_resolved {
        row.get("display_name")?
    } else {
        None
    };
    Ok(Score {
        path: row.get("path")?,
        display_name,
        r#type: Some(kind.into()),
        song: parts.song,
        steps_type: parts.steps_type,
        level: parts.level,
        score_percent: row.get("score_percent")?,
        ex_score_percent: row.get("ex_score_percent")?,
        hard_ex_score_percent: row.get("hard_ex_score_percent")?,
        grade: row::value::<Grade>(row, "grade")?,
        passed: Some(row.get::<_, bool>("passed")?),
        fail_offset_seconds: row.get("fail_offset_seconds")?,
        judgments: row::json::<Judgments>(row, "judgments")?.into(),
        music_rate: row.get("music_rate")?,
        play_time: row::time(row, "play_time")?.into(),
        played: Some(parts.played),
        ..Score::default()
    })
}

/// Reads one score.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Score, Error> {
    let sql = format!("{SELECT} {FROM} WHERE score.path = ?");
    let score = conn.query_row(&sql, [path], from_row).optional()?;
    score.ok_or_else(|| error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    parent: &str,
    filter: &str,
    order_by: &str,
    page: &Page,
) -> Result<ListScoresResponse, Error> {
    if parent != "players/-" {
        player::get(conn, parent)?;
    }
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let mut values = Vec::new();
    let mut where_sql = String::new();
    if parent != "players/-" {
        where_sql.push_str("player.path = ? AND ");
        values.push(parent.to_owned().into());
    }
    where_sql.push_str(&condition.sql);
    values.extend(condition.values);
    let count = format!("SELECT count(*) {FROM} WHERE {where_sql}");
    let order = filter::order(Some(order_by), "-play_time", ORDERS, "", "score.path");
    let limit = page.limit();
    let sql = format!("{SELECT} {FROM} WHERE {where_sql} ORDER BY {order} {limit}");
    let found = page.read(conn, &count, &sql, &values, from_row)?;
    Ok(ListScoresResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListScoresResponse::default()
    })
}
