//! Runs the work of each job type, and writes how it goes (ADR-0050). Only here is it decided which jobs stay.

use std::{convert::Infallible, future::pending, panic::AssertUnwindSafe, time::Duration};

use futures_util::FutureExt;
use grooverr_proto::v1::{
    Problem,
    job::{State, Type},
    problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use tokio::{sync::watch, time::sleep};

use crate::{
    app::App,
    library, publication,
    server::{
        call::error_of_panic,
        caller::Caller,
        error::{self, Error},
        problems, row, time,
        work::{Done, End, Outcome, Progress, Songs},
    },
};

/// How long a job is kept.
const LIFE: Duration = Duration::from_hours(30 * 24);
/// The progress is written at most this often.
const WRITE_EVERY: Duration = Duration::from_secs(1);

/// One round of work on a resource. There is only one at a time for each.
#[derive(Debug, Clone)]
struct Round {
    r#type: Type,
    resource: String,
    start: String,
}

/// The work of each job type. This is the only list of them.
async fn work(app: &App, round: &Round, progress: &Progress) -> Result<Outcome, Error> {
    match round.r#type {
        Type::SONG_FOLDER_REFRESH => library::refresh::run(app, &round.resource, progress).await,
        Type::SITE_REFRESH => publication::refresh_site::run(app, &round.resource, progress).await,
        Type::LIBRARY_SYNC_MEASUREMENT => library::measure::run(app, progress).await,
        Type::TYPE_UNSPECIFIED => Err(error::internal(&"a job has a type")),
    }
}

/// Does one round of work, and keeps a job of it. Gives back when there is something to do again.
///
/// # Errors
///
/// The error of the work, also after a panic, or if the database cannot be written.
pub(crate) async fn run(
    app: &App,
    r#type: Type,
    resource: &str,
) -> Result<Option<Duration>, Error> {
    let round = Round {
        r#type,
        resource: resource.to_owned(),
        start: time::now(),
    };
    let progress = Progress::default();
    let reports = progress.listen();
    // Both go on side by side, because the work also waits for the database.
    let result = tokio::select! {
        result = AssertUnwindSafe(work(app, &round, &progress)).catch_unwind() => result,
        never = follow(app, &round, reports) => match never {},
    };
    let result = result.unwrap_or_else(|panic| Err(error_of_panic(&*panic)));
    let (end, songs) = match &result {
        Ok(outcome) => (EndedAs::of(&outcome.end), outcome.songs),
        Err(_) => (EndedAs::fault(), None),
    };
    let done = progress.done();
    app.db
        .write(&Caller::server(), move |tx, _| {
            finish(tx, &round, &done, &end, songs)
        })
        .await?;
    result.map(|outcome| outcome.next)
}

/// Ends the jobs that a server left behind when it did not stop in order. Nobody knows when that was.
pub(crate) fn stop_old(conn: &Connection) -> Result<(), Error> {
    conn.execute(
        "UPDATE job SET state = ?, end_time = ? WHERE state = ?",
        [
            row::name(State::STOPPED),
            &time::now(),
            row::name(State::RUNNING),
        ],
    )?;
    Ok(())
}

/// Writes the job from the moment that there is something to do, and then its progress.
async fn follow(app: &App, round: &Round, mut reports: watch::Receiver<Done>) -> Infallible {
    loop {
        if reports.changed().await.is_err() {
            // The work is over, and its end is written next.
            pending::<()>().await;
        }
        let done = reports.borrow_and_update().clone();
        let round = round.clone();
        let written = app
            .db
            .write(&Caller::server(), move |tx, _| {
                write_progress(tx, &round, &done)
            })
            .await;
        if let Err(error) = written {
            tracing::warn!(%error, "cannot write the progress of a job");
        }
        sleep(WRITE_EVERY).await;
    }
}

/// Makes the row if there is none yet.
fn write_progress(conn: &Connection, round: &Round, done: &Done) -> Result<(), Error> {
    let (count, total) = (number(done.count), done.total.map(number));
    let updated = conn.execute(
        "UPDATE job SET requested = ?, done_count = ?, total_count = ?
            WHERE resource = ? AND type = ? AND state = ?",
        params![
            done.requested,
            count,
            total,
            round.resource,
            row::name(round.r#type),
            row::name(State::RUNNING)
        ],
    )?;
    if updated == 0 {
        conn.execute(
            "INSERT INTO job (type, state, resource, requested, done_count, total_count, create_time)
                VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![
                row::name(round.r#type),
                row::name(State::RUNNING),
                round.resource,
                done.requested,
                count,
                total,
                round.start
            ],
        )?;
    }
    Ok(())
}

/// The end of a round, as a job says it.
struct EndedAs {
    state: State,
    problems: Vec<Problem>,
}

impl EndedAs {
    fn of(end: &End) -> Self {
        let (state, problems) = match end {
            End::Done => (State::SUCCEEDED, Vec::new()),
            End::Failed(problems) => (State::FAILED, problems.clone()),
            End::Stopped => (State::STOPPED, Vec::new()),
        };
        Self { state, problems }
    }

    /// The work has a bug, or could not use the database.
    fn fault() -> Self {
        let what = "Grooverr had a fault during this work, and tries it again. The log has more.";
        Self {
            state: State::FAILED,
            problems: vec![problems::new(Reason::UNEXPECTED, what)],
        }
    }
}

/// The job of the same work before this one.
struct Before {
    id: i64,
    state: State,
    problems: Vec<Problem>,
}

fn before(conn: &Connection, round: &Round) -> Result<Option<Before>, Error> {
    let sql = "SELECT id, state, problems FROM job
        WHERE resource = ? AND type = ? AND state <> ? ORDER BY id DESC LIMIT 1";
    let values = [
        &round.resource,
        row::name(round.r#type),
        row::name(State::RUNNING),
    ];
    let read = |row: &Row<'_>| {
        Ok(Before {
            id: row.get("id")?,
            state: row::known(row, "state")?,
            problems: row::problems(row)?,
        })
    };
    Ok(conn.query_row(sql, values, read).optional()?)
}

/// Writes how the round ended, or leaves no job if it is not worth one.
fn finish(
    conn: &Connection,
    round: &Round,
    done: &Done,
    end: &EndedAs,
    songs: Option<Songs>,
) -> Result<(), Error> {
    let has_failed = end.state == State::FAILED;
    if !done.started && !has_failed {
        return Ok(());
    }
    write_progress(conn, round, done)?;
    let now = time::now();
    let before = before(conn, round)?;
    let failed_before = before.as_ref().filter(|job| job.state == State::FAILED);
    let problems = problems::to_json(&end.problems)?;
    if has_failed
        && let Some(old) = failed_before
        && reasons(&old.problems) == reasons(&end.problems)
    {
        conn.execute(
            "UPDATE job SET end_time = ?, problems = ?, requested = requested OR ? WHERE id = ?",
            params![now, problems, done.requested, old.id],
        )?;
        return delete_running(conn, round);
    }
    // Work that does not count songs only starts if there is something to do.
    let has_changed = songs.is_none_or(|songs| songs != Songs::default());
    let ends_a_failure = end.state == State::SUCCEEDED && failed_before.is_some();
    if !has_failed && !has_changed && !done.requested && !ends_a_failure {
        return delete_running(conn, round);
    }
    conn.execute(
        "UPDATE job SET state = ?, problems = ?, end_time = ?,
                new_song_count = ?, changed_song_count = ?, deleted_song_count = ?
            WHERE resource = ? AND type = ? AND state = ?",
        params![
            row::name(end.state),
            problems,
            now,
            songs.map(|songs| number(songs.new)),
            songs.map(|songs| number(songs.changed)),
            songs.map(|songs| number(songs.deleted)),
            round.resource,
            row::name(round.r#type),
            row::name(State::RUNNING)
        ],
    )?;
    conn.execute(
        "DELETE FROM job WHERE end_time < ?",
        [time::before_now(LIFE)],
    )?;
    Ok(())
}

fn delete_running(conn: &Connection, round: &Round) -> Result<(), Error> {
    conn.execute(
        "DELETE FROM job WHERE resource = ? AND type = ? AND state = ?",
        [
            &round.resource,
            row::name(round.r#type),
            row::name(State::RUNNING),
        ],
    )?;
    Ok(())
}

/// The message can have a time or a number in it that is different each time.
fn reasons(problems: &[Problem]) -> Vec<Option<Reason>> {
    let reasons = problems.iter().map(|problem| problem.reason);
    reasons.map(|reason| reason?.as_known()).collect()
}

fn number(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}
