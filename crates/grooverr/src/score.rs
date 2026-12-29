//! `ScoreService`: plays of charts and courses. The truth is in the local score files of each profile, which only the game
//! writes (ADR-0005).

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_deadsync::score::{self as files, ReadError};
use grooverr_proto::v1::{
    GetScoreRequest, ListScoresRequest, ListScoresResponse, Problem, Score, ScoreService,
    StepsType,
    score::{Grade, Judgments, Played, Type},
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params, params_from_iter};

use crate::{
    app::App,
    player::{self, Folder},
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table},
        page::{self, Page},
        problems, row,
        small_files::Found,
        time,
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
}

/// The chart of a score, when the catalog has it.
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
    let sql = format!("SELECT count(*) {FROM} WHERE {where_sql}");
    let total = conn.query_row(&sql, params_from_iter(&values), |row| row.get(0))?;
    let order = filter::order(Some(order_by), "-play_time", ORDERS, "", "score.path");
    let sql = format!(
        "{SELECT} {FROM} WHERE {where_sql} ORDER BY {order} LIMIT {} OFFSET {}",
        page.size, page.offset
    );
    let mut scores = conn.prepare(&sql)?;
    let scores = scores.query_map(params_from_iter(&values), from_row)?;
    Ok(ListScoresResponse {
        results: scores.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListScoresResponse::default()
    })
}

/// One play of a score, by hash and time.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct PlayKey {
    /// The chart hash or course hash.
    hash: String,
    /// The time of the play, in milliseconds.
    played_at_ms: i64,
}

/// One score row from the index.
struct ScoreRow {
    /// The path of the player.
    player: String,
    /// The chart hash or course hash.
    hash: String,
    /// The time of the play, as text.
    play_time: String,
    /// The path of the score in the API.
    path: String,
}

/// What the index has of the scores of all players.
#[derive(Default)]
struct Known {
    players: Vec<Folder>,
    /// The path of each score row, by player and play.
    scores: HashMap<String, HashMap<PlayKey, String>>,
}

/// A score that a file gave, before it is in the index.
struct FoundScore {
    player: Folder,
    hash: String,
    played_at_ms: i64,
    score: Score,
}

struct Plan {
    inserts: Vec<FoundScore>,
    deletes: Vec<String>,
    player_problems: Vec<(String, Problem)>,
}

/// Reads the score files of all players and writes the new and gone scores into the index. Score files are never written.
///
/// Without `players_there`, the folder of the players is gone. Then nothing changes.
///
/// # Errors
///
/// If the database cannot be used.
pub async fn read_files(app: &App, players_there: bool) -> Result<Found, Error> {
    if !players_there {
        return Ok(Found::default());
    }
    let known = app.db.read(known).await?;
    let plan = blocking(move || Ok(read_all(&known))).await?;
    let changed = !plan.inserts.is_empty() || !plan.deletes.is_empty();
    let inserts = plan.inserts;
    let deletes = plan.deletes;
    let player_problems = plan.player_problems;
    if !changed {
        return Ok(Found {
            changed: false,
            player_problems,
        });
    }
    let write = move |tx: &Transaction<'_>, _: &mut Changes| {
        for path in &deletes {
            tx.execute("DELETE FROM score WHERE path = ?", [path])?;
        }
        for found in &inserts {
            insert(tx, found)?;
        }
        Ok(())
    };
    app.db.write(&Caller::server(), write).await?;
    Ok(Found {
        changed,
        player_problems,
    })
}

/// The players and the scores that the index has.
///
/// # Errors
///
/// If the database cannot be read.
fn known(conn: &Connection) -> Result<Known, Error> {
    let mut known = Known {
        players: player::folders(conn)?,
        ..Known::default()
    };
    let sql = "SELECT player.path, score.hash, score.play_time, score.path
        FROM score
            JOIN player ON player.id = score.player";
    let mut statement = conn.prepare_cached(sql)?;
    let scores = statement.query_map([], |row| {
        Ok(ScoreRow {
            player: row.get(0)?,
            hash: row.get(1)?,
            play_time: row.get(2)?,
            path: row.get(3)?,
        })
    })?;
    for score in scores {
        let score = score?;
        let time = score
            .play_time
            .parse::<jiff::Timestamp>()
            .map_err(|error| error::internal(&error))?;
        let played_at_ms = time.as_millisecond();
        let key = PlayKey {
            hash: score.hash,
            played_at_ms,
        };
        known
            .scores
            .entry(score.player)
            .or_default()
            .insert(key, score.path);
    }
    Ok(known)
}

/// Reads every score file, and says what the index must change.
fn read_all(known: &Known) -> Plan {
    let mut plan = Plan {
        inserts: Vec::new(),
        deletes: Vec::new(),
        player_problems: Vec::new(),
    };
    for player in &known.players {
        let dir = files::local_dir(&player.folder);
        let scan = match files::scan_score_files(&dir) {
            Ok(scan) => scan,
            Err(error) => {
                let what = format!("cannot be read: {error}");
                let problem = problems::storage_failed(&dir.display().to_string(), &what);
                plan.player_problems.push((player.path.clone(), problem));
                // Nobody knows what is in it now, so the index keeps what it has.
                continue;
            }
        };
        let existing = known.scores.get(&player.path);
        let mut seen = BTreeMap::<PlayKey, PathBuf>::new();
        for (hash, played_at_ms, path) in scan {
            let key = PlayKey { hash, played_at_ms };
            seen.entry(key).or_insert(path);
        }
        for (key, path) in &seen {
            if existing.is_some_and(|known| known.contains_key(key)) {
                continue;
            }
            match files::read_score_header(path, &key.hash, key.played_at_ms) {
                Ok(score) => plan.inserts.push(FoundScore {
                    player: player.clone(),
                    hash: key.hash.clone(),
                    played_at_ms: key.played_at_ms,
                    score,
                }),
                Err(error) => {
                    let what = match &error {
                        ReadError::File { source, .. } => format!("cannot be read: {source}"),
                        ReadError::Content { reason, .. } => {
                            format!("cannot be read: {reason}")
                        }
                    };
                    let problem = problems::invalid_file(&path.display().to_string(), &what);
                    plan.player_problems.push((player.path.clone(), problem));
                }
            }
        }
        for (key, path) in existing.into_iter().flatten() {
            if !seen.contains_key(key) {
                plan.deletes.push(path.clone());
            }
        }
    }
    plan
}

/// Writes one score into the index.
fn insert(conn: &Connection, found: &FoundScore) -> Result<(), Error> {
    let score = &found.score;
    let kind = score
        .r#type
        .as_ref()
        .and_then(buffa::EnumValue::as_known)
        .unwrap_or(Type::TYPE_UNSPECIFIED);
    let time = jiff::Timestamp::from_millisecond(found.played_at_ms)
        .map_err(|error| error::internal(&error))?;
    let play_time = time::text(time);
    let path = format!(
        "{}/scores/{}",
        found.player.path,
        score_id(&found.hash, found.played_at_ms)
    );
    let grade = score
        .grade
        .as_ref()
        .and_then(buffa::EnumValue::as_known)
        .map(row::name);
    let judgments = score
        .judgments
        .as_option()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| error::internal(&error))?;
    let sql = "INSERT INTO score
        (path, player, type, hash, play_time, score_percent, ex_score_percent,
            hard_ex_score_percent, grade, passed, fail_offset_seconds, music_rate, judgments)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    conn.prepare_cached(sql)?.execute(params![
        path,
        found.player.id,
        row::name(kind),
        found.hash,
        play_time,
        score.score_percent,
        score.ex_score_percent,
        score.hard_ex_score_percent,
        grade,
        score.passed.unwrap_or(false),
        score.fail_offset_seconds,
        score.music_rate,
        judgments,
    ])?;
    Ok(())
}

/// The ID of a score: its date in UTC and a hash of what was played and when.
fn score_id(hash: &str, played_at_ms: i64) -> String {
    let time =
        jiff::Timestamp::from_millisecond(played_at_ms).unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    let date = time.to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
    let digest = id::sha256(format!("{hash}\0{played_at_ms}").as_bytes());
    format!("{date}-{}", &digest[..6])
}
