//! `IndexerService`: the sites that grooverr can ask for songs.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_indexers::{Failure, INDEXERS, Info};
use grooverr_proto::v1::{
    GetIndexerRequest, Indexer, IndexerService, ListIndexersRequest, ListIndexersResponse, Problem,
    TestIndexerRequest, UpdateIndexerRequest, indexer::State, problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        mask,
        page::{self, Page},
        problems as problem_list, row, time,
    },
};

const SELECT: &str = "SELECT path, enabled, state, problems, retry_time, update_time,
    cookie IS NOT NULL AS has_cookie FROM indexer";

/// How many failures in a row an indexer had since the server started.
#[derive(Debug, Clone, Default)]
pub struct Retries {
    failures: Arc<Mutex<HashMap<String, u32>>>,
}

impl Retries {
    /// The time to wait after the next failure.
    pub(crate) fn next(&self, path: &str, base: Duration, cap: Duration) -> Duration {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let count = failures.entry(path.to_owned()).or_default();
        *count = count.saturating_add(1);
        let shift = count.saturating_sub(1).min(31);
        let factor = 1_u32.checked_shl(shift).unwrap_or(u32::MAX);
        base.saturating_mul(factor).min(cap)
    }

    /// It worked.
    pub(crate) fn reset(&self, path: &str) {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        failures.remove(path);
    }
}

/// What a call to the site did.
#[derive(Debug)]
pub(crate) enum Outcome {
    Ok,
    Down {
        retry_after: Option<Duration>,
        message: String,
    },
    NeedsCookie,
    Changed(String),
}

impl From<Failure> for Outcome {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Down {
                retry_after,
                message,
            } => Self::Down {
                retry_after,
                message,
            },
            Failure::NeedsCookie => Self::NeedsCookie,
            Failure::Changed(message) => Self::Changed(message),
            // The site answered, and the release is not there any more. The indexer works.
            Failure::NotFound => Self::Ok,
        }
    }
}

/// What must be saved on the indexer after a call.
#[derive(Debug)]
pub(crate) struct Recorded {
    pub(crate) state: State,
    pub(crate) problems: Vec<Problem>,
    pub(crate) retry_time: Option<String>,
}

/// Works out the state of an indexer after a call.
pub(crate) fn plan(app: &App, path: &str, outcome: Outcome) -> Recorded {
    match outcome {
        Outcome::Ok => {
            app.retries.reset(path);
            Recorded {
                state: State::ACTIVE,
                problems: Vec::new(),
                retry_time: None,
            }
        }
        Outcome::Down {
            retry_after,
            message,
        } => {
            let wait = retry_after.unwrap_or_else(|| {
                app.retries.next(
                    path,
                    app.config.indexer_backoff,
                    app.config.indexer_retry_cap,
                )
            });
            Recorded {
                state: State::SUSPENDED,
                problems: vec![problem(Reason::SITE_DOWN, message)],
                retry_time: Some(time::from_now(wait)),
            }
        }
        Outcome::NeedsCookie => Recorded {
            state: State::FAILED,
            problems: vec![problem(
                Reason::INDEXER_NEEDS_COOKIE,
                "The site needs a login. Log in there in a browser, and set its cookie.",
            )],
            retry_time: None,
        },
        Outcome::Changed(message) => Recorded {
            state: State::FAILED,
            problems: vec![problem(Reason::INDEXER_CHANGED, message)],
            retry_time: None,
        },
    }
}

fn problem(reason: Reason, message: impl Into<String>) -> Problem {
    Problem {
        reason: Some(reason.into()),
        message: Some(message.into()),
        ..Problem::default()
    }
}

/// Saves the state when it is different. `update_time` stays, because a user did not change it.
pub(crate) fn write(conn: &Connection, path: &str, recorded: &Recorded) -> Result<bool, Error> {
    let problems = problem_list::to_json(&recorded.problems)?;
    let changed = conn.execute(
        "UPDATE indexer SET state = ?, problems = ?, retry_time = ?
            WHERE path = ? AND (state IS NOT ? OR problems IS NOT ? OR retry_time IS NOT ?)",
        params![
            row::name(recorded.state),
            &problems,
            recorded.retry_time.as_deref(),
            path,
            row::name(recorded.state),
            &problems,
            recorded.retry_time.as_deref(),
        ],
    )? > 0;
    Ok(changed)
}

/// Saves the state of an indexer after a call, outside of a call of a user.
pub(crate) async fn save(app: &App, path: &str, recorded: Recorded) -> Result<bool, Error> {
    let path = path.to_owned();
    app.db
        .write(&Caller::server(), move |tx, _| write(tx, &path, &recorded))
        .await
}

/// Makes the row of each indexer that this version knows, and keeps the rows that are there.
pub(crate) fn ensure(conn: &Connection) -> Result<(), Error> {
    for info in INDEXERS {
        let path = format!("indexers/{}", info.id);
        conn.execute(
            "INSERT INTO indexer (path, enabled, state) VALUES (?, 1, 'ACTIVE')
                ON CONFLICT(path) DO NOTHING",
            [path],
        )?;
    }
    Ok(())
}

fn info_of(path: &str) -> Option<&'static Info> {
    path.strip_prefix("indexers/")
        .and_then(|id| INDEXERS.iter().find(|info| info.id == id))
}

/// The fixed ID of an indexer from its path.
pub(crate) fn id_of(path: &str) -> Option<&'static str> {
    info_of(path).map(|info| info.id)
}

pub(crate) fn from_row(row: &Row<'_>, info: &Info) -> rusqlite::Result<Indexer> {
    Ok(Indexer {
        path: row.get("path")?,
        update_time: row::time(row, "update_time")?.into(),
        display_name: Some(info.display_name.to_owned()),
        state: row::value(row, "state")?,
        problems: row::problems(row)?,
        site_url: Some(info.site_url.to_owned()),
        enabled: row.get("enabled")?,
        accepts_cookie: Some(info.accepts_cookie),
        cookie: None,
        has_cookie: Some(row.get("has_cookie")?),
        retry_time: row::time(row, "retry_time")?.into(),
        ..Indexer::default()
    })
}

/// Reads one indexer.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn get(conn: &Connection, path: &str) -> Result<Indexer, Error> {
    let info = info_of(path).ok_or_else(|| error::not_found(path))?;
    let sql = format!("{SELECT} WHERE path = ?");
    let indexer = conn
        .query_row(&sql, [path], |row| from_row(row, info))
        .optional()?;
    indexer.ok_or_else(|| error::not_found(path))
}

/// Reads all indexers that this version knows, by name.
pub(crate) fn list(conn: &Connection) -> Result<Vec<Indexer>, Error> {
    let mut statement = conn.prepare(SELECT)?;
    let mut rows = statement.query([])?;
    let mut indexers = Vec::new();
    while let Some(row) = rows.next()? {
        let path = row.get::<_, String>("path")?;
        if let Some(info) = info_of(&path) {
            indexers.push(from_row(row, info)?);
        }
    }
    indexers.sort_by(|a, b| {
        a.display_name
            .cmp(&b.display_name)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(indexers)
}

/// The cookie of an indexer, which is never in an answer.
pub(crate) fn cookie(conn: &Connection, path: &str) -> Result<Option<String>, Error> {
    let cookie = conn
        .query_row("SELECT cookie FROM indexer WHERE path = ?", [path], |row| {
            row.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten();
    Ok(cookie)
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl IndexerService for App {
    async fn get_indexer(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_indexers(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListIndexersRequest>,
    ) -> ServiceResult<ListIndexersResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        let all = self.db.read(list).await?;
        let total = i64::try_from(all.len()).map_err(|error| error::internal(&error))?;
        let skip = usize::try_from(page.offset).unwrap_or(usize::MAX);
        let take = usize::try_from(page.size).unwrap_or(usize::MAX);
        let results = all.into_iter().skip(skip).take(take).collect();
        Response::ok(ListIndexersResponse {
            results,
            next_page_token: Some(page.next_token(total)),
            total_size: Some(page::total_size(total)),
            ..ListIndexersResponse::default()
        })
    }

    async fn update_indexer(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let indexer = request.indexer.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &indexer);
        let info = info_of(&path).ok_or_else(|| error::not_found(&path))?;
        if fields.iter().any(|field| field == "cookie")
            && indexer.cookie.is_some()
            && !info.accepts_cookie
        {
            return Err(error::invalid_field(
                "indexer.cookie",
                "This indexer does not use a cookie, because the site has no login.",
            )
            .into());
        }
        let caller = Caller::of(&ctx);
        let wanted = path.clone();
        let updated = self.db.write(caller, move |tx, changes| {
            let old = get(tx, &wanted)?;
            let mut changed = Vec::new();
            if fields.iter().any(|field| field == "enabled") {
                let value = indexer.enabled.unwrap_or(false);
                let sql = "UPDATE indexer SET enabled = ? WHERE path = ? AND enabled IS NOT ?";
                if tx.execute(sql, params![value, &wanted, value])? > 0 {
                    changed.push("enabled".to_owned());
                }
            }
            if fields.iter().any(|field| field == "cookie") {
                let value = indexer.cookie.clone();
                let sql = "UPDATE indexer SET cookie = ? WHERE path = ? AND cookie IS NOT ?";
                if tx.execute(sql, params![&value, &wanted, &value])? > 0 {
                    changed.push("cookie".to_owned());
                }
            }
            if changed.is_empty() {
                return Ok(old);
            }
            tx.execute(
                "UPDATE indexer SET update_time = ? WHERE path = ?",
                [&time::now(), &wanted],
            )?;
            let new = get(tx, &wanted)?;
            changes.update(
                &wanted,
                new.display_name.as_deref().unwrap_or_default(),
                changed,
            );
            Ok(new)
        });
        Response::ok(updated.await?)
    }

    async fn test_indexer(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, TestIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        let path = request.to_owned_message().path.expect("required");
        let id = id_of(&path).ok_or_else(|| error::not_found(&path))?;
        let cookie_path = path.clone();
        let cookie = self
            .db
            .read(move |conn| {
                let _ = get(conn, &cookie_path)?;
                cookie(conn, &cookie_path)
            })
            .await?;
        let outcome = match self.indexers.test(id, cookie.as_deref()).await {
            Ok(()) => Outcome::Ok,
            Err(failure) => Outcome::from(failure),
        };
        let recorded = plan(self, &path, outcome);
        let display_name = info_of(&path).map_or("", |info| info.display_name);
        let caller = Caller::of(&ctx);
        let wanted = path.clone();
        let updated = self.db.write(caller, move |tx, changes| {
            if write(tx, &wanted, &recorded)? {
                changes.update(
                    &wanted,
                    display_name,
                    vec![
                        "state".to_owned(),
                        "problems".to_owned(),
                        "retry_time".to_owned(),
                    ],
                );
            }
            get(tx, &wanted)
        });
        Response::ok(updated.await?)
    }
}
