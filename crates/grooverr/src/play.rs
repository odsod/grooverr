//! `PlayService`: plays of charts and courses.
//!
//! They are made from the local score files of each profile, which only the game writes (ADR-0005), and from the plays on the sites that a player is linked to (ADR-0048).

mod files;
mod records;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    DeletePlayRequest, GetPlayRequest, ListPlaysRequest, ListPlaysResponse, Play, PlayService,
    StepsType,
    play::{Grade, Judgments, Played, Type},
};
use rusqlite::{Connection, OptionalExtension, Row};

pub use self::files::read_files;
pub(crate) use self::files::{Plan, PlayKey};
pub(crate) use self::records::run;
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

const SELECT: &str =
    "SELECT play.path, play.type, play.hash, play.play_time, play.receive_time, play.games, play.sites,
    play.score_percent, play.ex_score_percent, play.hard_ex_score_percent, play.grade,
    play.passed, play.fail_offset_seconds, play.music_rate, play.judgments,
    chart.path AS chart_path, song.path AS song_path, course.path AS course_path,
    coalesce(song.display_name, course.display_name, play.display_name) AS display_name,
    chart.steps_type, chart.level, player.path AS player_path";

const FROM: &str = "FROM play
    JOIN player ON player.id = play.player
    LEFT JOIN chart ON play.type = 'CHART' AND chart.path = 'charts/' || play.hash
    LEFT JOIN song ON song.id = chart.song
    LEFT JOIN course_hash ON play.type = 'COURSE' AND course_hash.hash = play.hash
    LEFT JOIN course ON course.id = course_hash.course";

// The filter names come from `play.proto`. The numbers of the judgments are in `play.judgments`.
const FIELDS: &[Field] = &[
    Field {
        name: "player",
        sql: "player.path",
        kind: Kind::Path(Some(("player", "path"))),
    },
    Field {
        name: "display_name",
        sql: "coalesce(song.display_name, course.display_name, play.display_name)",
        kind: Kind::Text,
    },
    Field {
        name: "chart",
        sql: "chart.path",
        kind: Kind::Path(Some(("chart", "path"))),
    },
    Field {
        name: "course",
        sql: "course.path",
        kind: Kind::Path(Some(("course", "path"))),
    },
    Field {
        name: "song",
        sql: "song.path",
        kind: Kind::Path(Some(("song", "path"))),
    },
    Field {
        name: "unresolved_chart",
        sql: "CASE WHEN play.type = 'CHART' AND chart.path IS NULL THEN play.hash END",
        kind: Kind::Text,
    },
    Field {
        name: "unresolved_course",
        sql: "CASE WHEN play.type = 'COURSE' AND course.path IS NULL THEN play.hash END",
        kind: Kind::Text,
    },
    Field {
        name: "type",
        sql: "play.type",
        kind: Kind::Name(filter::names::<Type>),
    },
    Field {
        name: "steps_type",
        sql: "chart.steps_type",
        kind: Kind::Name(filter::names::<StepsType>),
    },
    Field {
        name: "grade",
        sql: "play.grade",
        kind: Kind::Name(filter::names::<Grade>),
    },
    Field {
        name: "passed",
        sql: "play.passed",
        kind: Kind::Flag,
    },
    Field {
        name: "level",
        sql: "chart.level",
        kind: Kind::Number,
    },
    Field {
        name: "score_percent",
        sql: "play.score_percent",
        kind: Kind::Number,
    },
    Field {
        name: "ex_score_percent",
        sql: "play.ex_score_percent",
        kind: Kind::Number,
    },
    Field {
        name: "hard_ex_score_percent",
        sql: "play.hard_ex_score_percent",
        kind: Kind::Number,
    },
    Field {
        name: "music_rate",
        sql: "play.music_rate",
        kind: Kind::Number,
    },
    Field {
        name: "play_time",
        sql: "play.play_time",
        kind: Kind::Time,
    },
    Field {
        name: "receive_time",
        sql: "play.receive_time",
        kind: Kind::Time,
    },
    Field {
        name: "games",
        sql: "play.games",
        kind: Kind::Texts,
    },
    Field {
        name: "sites",
        sql: "play.sites",
        kind: Kind::Texts,
    },
    Field {
        name: "judgments.fantastic_count",
        sql: "play.judgments ->> '$.fantasticCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.excellent_count",
        sql: "play.judgments ->> '$.excellentCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.great_count",
        sql: "play.judgments ->> '$.greatCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.decent_count",
        sql: "play.judgments ->> '$.decentCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.way_off_count",
        sql: "play.judgments ->> '$.wayOffCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.miss_count",
        sql: "play.judgments ->> '$.missCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.held_hold_count",
        sql: "play.judgments ->> '$.heldHoldCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.hold_count",
        sql: "play.judgments ->> '$.holdCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.held_roll_count",
        sql: "play.judgments ->> '$.heldRollCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.roll_count",
        sql: "play.judgments ->> '$.rollCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.avoided_mine_count",
        sql: "play.judgments ->> '$.avoidedMineCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.mine_count",
        sql: "play.judgments ->> '$.mineCount'",
        kind: Kind::Number,
    },
    Field {
        name: "judgments.hit_hand_count",
        sql: "play.judgments ->> '$.hitHandCount'",
        kind: Kind::Number,
    },
];

/// What a filter for plays supports.
const TABLE: Table = Table {
    fields: FIELDS,
    functions: &[],
    lists: &[],
};

const ORDERS: &[Order] = &[
    ("play_time", "play.play_time"),
    ("receive_time", "play.receive_time"),
    (
        "display_name",
        "coalesce(song.display_name, course.display_name, play.display_name) COLLATE NOCASE",
    ),
    ("level", "chart.level"),
    ("score_percent", "play.score_percent"),
    ("ex_score_percent", "play.ex_score_percent"),
];

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl PlayService for App {
    async fn get_play(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetPlayRequest>,
    ) -> ServiceResult<Play> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_plays(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListPlaysRequest>,
    ) -> ServiceResult<ListPlaysResponse> {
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

    async fn delete_play(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeletePlayRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        let files = self.files.lock().await;
        let wanted = path.clone();
        let read = move |conn: &Connection| {
            let play = get(conn, &wanted)?;
            let (player, id) = wanted.split_once("/plays/").expect("a player");
            let mut profiles = player::profiles_of(conn, player)?;
            profiles.retain(|profile| play.games.contains(&profile.game));
            Ok((profiles, player.to_owned(), id.to_owned(), play))
        };
        let (profiles, player, id, play) = self.db.read(read).await?;
        let delete = move || {
            // Before the first is deleted, because all games must forget it.
            for profile in &profiles {
                profile.check_writable()?;
            }
            let mut folders = profiles.iter().map(|profile| &profile.folder);
            folders.try_for_each(|folder| files::delete(&files, folder, &id))
        };
        blocking(delete).await?;
        let deleted = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let sql = "SELECT hash FROM play WHERE path = ?";
            let hash: String = tx.query_row(sql, [&path], |row| row.get(0))?;
            records::remember_deleted(tx, &player, &hash, &play)?;
            let sql = "DELETE FROM score_file WHERE (hash, play_time) = (SELECT hash, play_time FROM play WHERE path = ?1)
                AND profile IN (SELECT profile.id FROM game_profile profile JOIN play ON play.player = profile.player
                    JOIN json_each(play.games) game ON game.value = profile.game WHERE play.path = ?1)";
            tx.execute(sql, [&path])?;
            records::settle_chart(tx, &player, &hash)?;
            changes.delete(&path, play.display_name.as_deref().unwrap_or_default());
            Ok(())
        });
        deleted.await?;
        Response::ok(Empty::default())
    }
}

/// The chart of a play, when the library has it.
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

/// What a play is on, and the song fields that come with it.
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

/// One play as the API sends it.
fn from_row(row: &Row<'_>) -> rusqlite::Result<Play> {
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
    let course = row.get::<_, Option<String>>("course_path")?;
    let without_chart = |played| PlayedParts {
        played,
        song: None,
        steps_type: None,
        level: None,
    };
    let parts = match kind {
        Type::COURSE => {
            without_chart(course.map_or(Played::UnresolvedCourse(hash), Played::Course))
        }
        Type::CHART => match chart {
            Some(chart) => PlayedParts {
                played: Played::Chart(chart.chart),
                song: Some(chart.song),
                steps_type: Some(chart.steps_type),
                level: Some(chart.level),
            },
            None => without_chart(Played::UnresolvedChart(hash)),
        },
        Type::TYPE_UNSPECIFIED => without_chart(Played::UnresolvedChart(hash)),
    };
    let play_time = row::time(row, "play_time")?;
    Ok(Play {
        path: row.get("path")?,
        player: row.get("player_path")?,
        display_name: row.get("display_name")?,
        r#type: Some(kind.into()),
        song: parts.song,
        steps_type: parts.steps_type,
        level: parts.level,
        score_percent: row.get("score_percent")?,
        ex_score_percent: row.get("ex_score_percent")?,
        hard_ex_score_percent: row.get("hard_ex_score_percent")?,
        grade: row::value::<Grade>(row, "grade")?,
        passed: row.get("passed")?,
        fail_offset_seconds: row.get("fail_offset_seconds")?,
        judgments: row::json::<Judgments>(row, "judgments")?.into(),
        music_rate: row.get("music_rate")?,
        games: row::json(row, "games")?.unwrap_or_default(),
        play_time: play_time.into(),
        receive_time: row::time(row, "receive_time")?.into(),
        sites: row::json(row, "sites")?.unwrap_or_default(),
        played: Some(parts.played),
        ..Play::default()
    })
}

/// Reads one play.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Play, Error> {
    let sql = format!("{SELECT} {FROM} WHERE play.path = ?");
    let play = conn.query_row(&sql, [path], from_row).optional()?;
    play.ok_or_else(|| error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    parent: &str,
    filter: &str,
    order_by: &str,
    page: &Page,
) -> Result<ListPlaysResponse, Error> {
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
    let order = if order_by.trim().is_empty() {
        "ifnull(play.play_time, play.receive_time) DESC, play.path".to_owned()
    } else {
        filter::order(Some(order_by), "", ORDERS, "", "play.path")
    };
    let limit = page.limit();
    let sql = format!("{SELECT} {FROM} WHERE {where_sql} ORDER BY {order} {limit}");
    let found = page.read(conn, &count, &sql, &values, from_row)?;
    Ok(ListPlaysResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListPlaysResponse::default()
    })
}
