//! `IndexerService`: the sites that Grooverr can ask for songs.

pub(crate) mod answer;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_indexers::{Failure, INDEXERS, Info, Packs};
use grooverr_proto::v1::{
    GetIndexerRequest, Indexer, IndexerService, ListIndexersRequest, ListIndexersResponse, Problem,
    RefreshIndexerRequest, TestIndexerRequest, UpdateIndexerRequest, indexer::State,
    problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        mask,
        page::{self, Page},
        problems, row, time,
    },
};

const SELECT: &str = "SELECT path, enabled, state, problems, retry_time, update_time, priority,
    cookie IS NOT NULL AS has_cookie FROM indexer";

/// As in the table, and as in Sonarr.
const DEFAULT_PRIORITY: i32 = 25;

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

/// A problem for a release that a site failure stopped.
pub(crate) fn problem(failure: &Failure) -> Problem {
    let (reason, message) = match failure {
        Failure::NotFound => (
            Reason::SITE_DOWN,
            "The site does not have this release any more. Delete this download.".to_owned(),
        ),
        Failure::Down { message, .. } | Failure::HostDown(message) => {
            (Reason::SITE_DOWN, message.clone())
        }
        Failure::NeedsCookie => (
            Reason::INDEXER_NEEDS_COOKIE,
            "The site needs a login. Log in there in a browser, and set its cookie.".to_owned(),
        ),
        Failure::Changed(message) => (Reason::INDEXER_CHANGED, message.clone()),
        Failure::NoArchive => (
            Reason::NO_ARCHIVE,
            "The site has no pack archive. Get its songs one at a time: use ListReleases with a filter on `pack_release`."
                .to_owned(),
        ),
        Failure::NotInArchive(message) => (
            Reason::NOT_IN_ARCHIVE,
            format!("{message} Get the whole pack in its place."),
        ),
        Failure::UnsupportedLink(message) => (Reason::LINK_UNSUPPORTED, message.clone()),
        Failure::Storage(message) => (Reason::STORAGE_FAILED, message.clone()),
    };
    problems::new(reason, message)
}

/// Why a release could not be got from an indexer, or a site could not be asked.
pub(crate) enum FetchError {
    /// The site does not have it any more.
    NotFound,
    /// A site failure, as a problem for a download or an error for a call.
    Site(Box<Problem>),
    /// A fault of ours or of the database.
    Fault(Error),
}

impl FetchError {
    pub(crate) fn into_error(self, path: &str) -> Error {
        match self {
            Self::NotFound => error::not_found(path),
            Self::Site(problem) => error::blocked_by_problem(*problem),
            Self::Fault(error) => error,
        }
    }
}

impl From<Error> for FetchError {
    fn from(error: Error) -> Self {
        Self::Fault(error)
    }
}

impl From<Failure> for FetchError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::NotFound => Self::NotFound,
            _ => Self::Site(Box::new(problem(&failure))),
        }
    }
}

/// The state of an indexer after a call. Without a failure, or if only the release is gone, the site worked.
fn state_of(
    app: &App,
    path: &str,
    failure: Option<&Failure>,
) -> (State, Vec<Problem>, Option<String>) {
    let failure = match failure {
        None
        | Some(
            Failure::NotFound
            | Failure::NoArchive
            | Failure::NotInArchive(_)
            | Failure::HostDown(_)
            | Failure::UnsupportedLink(_)
            | Failure::Storage(_),
        ) => {
            app.retries.reset(path);
            return (State::ACTIVE, Vec::new(), None);
        }
        Some(failure) => failure,
    };
    let problems = vec![problem(failure)];
    let Failure::Down { retry_after, .. } = failure else {
        return (State::FAILED, problems, None);
    };
    let (first, longest) = (app.config.indexer_backoff, app.config.indexer_retry_cap);
    let wait = retry_after.unwrap_or_else(|| app.retries.next(path, first, longest));
    (State::SUSPENDED, problems, Some(time::from_now(wait)))
}

/// Saves the state when it is different. `update_time` stays, because a user did not change it.
fn save(
    conn: &Connection,
    path: &str,
    state: State,
    found: &[Problem],
    retry_time: Option<&str>,
) -> Result<bool, Error> {
    let problems = problems::to_json(found)?;
    let changed = conn.execute(
        "UPDATE indexer SET state = ?, problems = ?, retry_time = ?
            WHERE path = ? AND (state IS NOT ? OR problems IS NOT ? OR retry_time IS NOT ?)",
        params![
            row::name(state),
            &problems,
            retry_time,
            path,
            row::name(state),
            &problems,
            retry_time,
        ],
    )? > 0;
    Ok(changed)
}

/// Saves the state of an indexer after a call, outside of a call of a user.
pub(crate) async fn record(
    app: &App,
    path: &str,
    failure: Option<&Failure>,
) -> Result<bool, Error> {
    let (state, problems, retry_time) = state_of(app, path, failure);
    let path = path.to_owned();
    app.db
        .write(&Caller::server(), move |tx, _| {
            save(tx, &path, state, &problems, retry_time.as_deref())
        })
        .await
}

/// Asks one site if it may be asked now. Gives its cookie, and saves the state of its indexer.
pub(crate) async fn ask<T>(
    app: &App,
    path: &str,
    call: impl AsyncFnOnce(Info, Option<String>) -> Result<T, Failure>,
) -> Result<T, FetchError> {
    let wanted = path.to_owned();
    let (indexer, cookie) = app
        .db
        .read(move |conn| {
            let indexer = get(conn, &wanted)?;
            let cookie = cookie(conn, &wanted)?;
            Ok((indexer, cookie))
        })
        .await?;
    let now = buffa_types::google::protobuf::Timestamp::now();
    let can_ask = match indexer.state.and_then(|state| state.as_known()) {
        Some(State::FAILED) => false,
        Some(State::SUSPENDED) => indexer
            .retry_time
            .as_option()
            .is_none_or(|retry| (retry.seconds, retry.nanos) <= (now.seconds, now.nanos)),
        _ => true,
    };
    let info = info_of(path).ok_or(FetchError::NotFound)?;
    if !can_ask {
        return Err(indexer
            .problems
            .into_iter()
            .next()
            .map_or(FetchError::NotFound, |problem| {
                FetchError::Site(Box::new(problem))
            }));
    }
    let result = call(*info, cookie).await;
    record(app, path, result.as_ref().err()).await?;
    result.map_err(FetchError::from)
}

/// Makes the row of each indexer that this version knows, and keeps the rows that are there.
/// One whose site has changed is asked again, because this can be a version that reads the new site.
pub(crate) fn ensure(conn: &Connection) -> Result<(), Error> {
    for info in INDEXERS {
        let path = format!("indexers/{}", info.id);
        conn.execute(
            "INSERT INTO indexer (path, enabled, state) VALUES (?, 1, 'ACTIVE')
                ON CONFLICT(path) DO NOTHING",
            [path],
        )?;
    }
    let sql = "UPDATE indexer SET state = ?, problems = '[]' WHERE problems ->> '$[0].reason' = ?";
    let changed = Reason::INDEXER_CHANGED;
    conn.execute(sql, [row::name(State::ACTIVE), row::name(changed)])?;
    Ok(())
}

/// What this version knows about the indexer with this path.
pub(crate) fn info_of(path: &str) -> Option<&'static Info> {
    grooverr_indexers::info(path.strip_prefix("indexers/")?)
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
        has_releases: Some(info.packs != Packs::None),
        cookie: None,
        has_cookie: Some(row.get("has_cookie")?),
        retry_time: row::time(row, "retry_time")?.into(),
        priority: row.get("priority")?,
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

/// Reads all indexers that this version knows, by priority and then by name.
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
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.display_name.cmp(&b.display_name))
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
            if fields.iter().any(|field| field == "priority") {
                let value = indexer.priority.unwrap_or(DEFAULT_PRIORITY);
                let sql = "UPDATE indexer SET priority = ? WHERE path = ? AND priority IS NOT ?";
                if tx.execute(sql, params![value, &wanted, value])? > 0 {
                    changed.push("priority".to_owned());
                }
            }
            if changed.is_empty() {
                return Ok((old, false));
            }
            tx.execute(
                "UPDATE indexer SET update_time = ? WHERE path = ?",
                [&time::now(), &wanted],
            )?;
            let new = get(tx, &wanted)?;
            let wake = changed
                .iter()
                .any(|field| field == "enabled" || field == "priority");
            changes.update(
                &wanted,
                new.display_name.as_deref().unwrap_or_default(),
                changed,
            );
            Ok((new, wake))
        });
        let (updated, wake) = updated.await?;
        if wake {
            self.signals.catalogue.wake();
        }
        Response::ok(updated)
    }

    async fn refresh_indexer(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RefreshIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        let path = request.to_owned_message().path.expect("required");
        let refresh = move |tx: &Transaction<'_>, _: &mut _| {
            let sql = "UPDATE indexer SET refresh_time = ? WHERE path = ?";
            tx.execute(sql, [&time::now(), &path])?;
            get(tx, &path)
        };
        let updated = self.db.write(Caller::of(&ctx), refresh).await?;
        self.signals.catalogue.wake();
        Response::ok(updated)
    }

    async fn test_indexer(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, TestIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        let path = request.to_owned_message().path.expect("required");
        let info = info_of(&path).ok_or_else(|| error::not_found(&path))?;
        let cookie_path = path.clone();
        let cookie = self
            .db
            .read(move |conn| {
                let _ = get(conn, &cookie_path)?;
                cookie(conn, &cookie_path)
            })
            .await?;
        let failure = self.indexers.test(info.id, cookie.as_deref()).await.err();
        let (state, problems, retry_time) = state_of(self, &path, failure.as_ref());
        let caller = Caller::of(&ctx);
        let wanted = path.clone();
        let updated = self.db.write(caller, move |tx, changes| {
            if save(tx, &wanted, state, &problems, retry_time.as_deref())? {
                changes.update(
                    &wanted,
                    info.display_name,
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
