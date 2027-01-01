//! `IndexerService`: the sites that Grooverr can ask for songs.

pub(crate) mod answer;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_indexers::{Failure, Info, indexers};
use grooverr_proto::v1::{
    BatchUpdateIndexersRequest, BatchUpdateIndexersResponse, GetIndexerRequest, Indexer,
    IndexerService, ListIndexersRequest, ListIndexersResponse, Problem, RefreshIndexerRequest,
    TestIndexerRequest, UpdateIndexerRequest, indexer::State, problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::{
    app::App,
    server::{
        batch::Mistakes,
        caller::Caller,
        database::Changes,
        error::{self, Error},
        mask,
        page::{self, Page},
        problems, row, time,
    },
};

/// The table has how the last call went. An indexer that works is `CREATING` until the catalogue has all its lists,
/// and `UPDATING` until it has those that somebody asked for.
const SELECT: &str = "SELECT indexer.path, indexer.enabled, indexer.problems,
    CASE WHEN indexer.state <> 'ACTIVE' OR NOT indexer.enabled OR catalogue_site.indexer IS NULL THEN indexer.state
        WHEN catalogue_site.read_time IS NULL THEN 'CREATING'
        WHEN catalogue_site.read_time <= indexer.refresh_time THEN 'UPDATING'
        ELSE indexer.state END AS state,
    indexer.retry_time, indexer.update_time, indexer.priority,
    (SELECT MIN(site_answer.read_time) FROM site_answer
        WHERE site_answer.source = indexer.path
          AND site_answer.query IN ('all-packs', 'newest', 'sheet')) AS read_time
    FROM indexer LEFT JOIN catalogue_site ON catalogue_site.indexer = indexer.path";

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
        Failure::Blocked => (
            Reason::INDEXER_BLOCKED,
            "The site blocks programs for now. Grooverr asks it again in about a day.".to_owned(),
        ),
        Failure::Changed(message) => (Reason::INDEXER_CHANGED, message.clone()),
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
    if matches!(failure, Failure::Blocked) {
        app.retries.reset(path);
        let seconds = fastrand::u64(20 * 3600..=28 * 3600);
        return (
            State::SUSPENDED,
            problems,
            Some(time::from_now(Duration::from_secs(seconds))),
        );
    }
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

/// Asks one site if it may be asked now, and saves the state of its indexer.
pub(crate) async fn ask<T>(
    app: &App,
    path: &str,
    call: impl AsyncFnOnce(Info) -> Result<T, Failure>,
) -> Result<T, FetchError> {
    let wanted = path.to_owned();
    let indexer = app.db.read(move |conn| get(conn, &wanted)).await?;
    let now = buffa_types::google::protobuf::Timestamp::now();
    let can_ask = match indexer.state.and_then(|state| state.as_known()) {
        Some(State::FAILED) => false,
        Some(State::SUSPENDED) => indexer
            .retry_time
            .as_option()
            .is_none_or(|retry| (retry.seconds, retry.nanos) <= (now.seconds, now.nanos)),
        _ => true,
    };
    let info = grooverr_indexers::info(path).ok_or(FetchError::NotFound)?;
    if !can_ask {
        return Err(indexer
            .problems
            .into_iter()
            .next()
            .map_or(FetchError::NotFound, |problem| {
                FetchError::Site(Box::new(problem))
            }));
    }
    let result = call(*info).await;
    record(app, path, result.as_ref().err()).await?;
    result.map_err(FetchError::from)
}

/// Makes the row of each indexer that this version knows, and keeps the rows that are there. What is left of a site that Grooverr had
/// before goes away.
/// One whose site has changed is asked again, because this can be a version that reads the new site.
///
/// With `catalogue`, Grooverr reads the sites in the background.
pub(crate) fn ensure(conn: &Connection, catalogue: bool) -> Result<(), Error> {
    let known: Vec<String> = indexers().map(Info::path).collect();
    let paths = serde_json::to_string(&known).map_err(|error| error::internal(&error))?;
    for (table, column) in [
        ("site_answer", "source"),
        ("indexer_player", "path"),
        ("indexer", "path"),
        ("catalogue_site", "indexer"),
    ] {
        let sql = format!(
            "DELETE FROM {table} WHERE {column} LIKE 'indexers/%'
                AND {column} NOT IN (SELECT value FROM json_each(?1))
                AND NOT EXISTS (SELECT 1 FROM json_each(?1) WHERE {table}.{column} GLOB value || '/players/*')"
        );
        conn.execute(&sql, [&paths])?;
    }
    for path in known {
        conn.execute(
            "INSERT INTO indexer (path, enabled, state) VALUES (?, 1, 'ACTIVE')
                ON CONFLICT(path) DO NOTHING",
            [&path],
        )?;
        if catalogue {
            let sql = "INSERT INTO catalogue_site (indexer) VALUES (?) ON CONFLICT DO NOTHING";
            conn.execute(sql, [path])?;
        }
    }
    if !catalogue {
        conn.execute("DELETE FROM catalogue_site", [])?;
    }
    let sql = "UPDATE indexer SET state = ?, problems = '[]' WHERE state = ?";
    conn.execute(sql, [row::name(State::ACTIVE), row::name(State::FAILED)])?;
    Ok(())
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
        provides: info
            .provides
            .iter()
            .map(|&provides| provides.into())
            .collect(),
        read_time: row::time(row, "read_time")?.into(),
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
    let info = grooverr_indexers::info(path).ok_or_else(|| error::not_found(path))?;
    let sql = format!("{SELECT} WHERE path = ?");
    let indexer = conn
        .query_row(&sql, [path], |row| from_row(row, info))
        .optional()?;
    indexer.ok_or_else(|| error::not_found(path))
}

/// Reads all indexers that this version knows, by priority and then by name.
/// The sites that are on, with what this version knows about each.
pub(crate) fn enabled(conn: &Connection) -> Result<Vec<(&'static Info, Indexer)>, Error> {
    let on = list(conn)?
        .into_iter()
        .filter(|indexer| indexer.enabled == Some(true));
    let known = on.filter_map(|indexer| {
        let info = grooverr_indexers::info(indexer.path.as_deref()?)?;
        Some((info, indexer))
    });
    Ok(known.collect())
}

pub(crate) fn list(conn: &Connection) -> Result<Vec<Indexer>, Error> {
    let mut statement = conn.prepare(SELECT)?;
    let mut rows = statement.query([])?;
    let mut indexers = Vec::new();
    while let Some(row) = rows.next()? {
        let path = row.get::<_, String>("path")?;
        if let Some(info) = grooverr_indexers::info(&path) {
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
        let path = request.path.as_deref().expect("required");
        grooverr_indexers::info(path).ok_or_else(|| error::not_found(path))?;
        let mut updated = self.update_indexers(&ctx, vec![request]).await?;
        Response::ok(updated.pop().expect("one for each"))
    }

    async fn batch_update_indexers(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchUpdateIndexersRequest>,
    ) -> ServiceResult<BatchUpdateIndexersResponse> {
        let requests = request.to_owned_message().requests;
        let mut mistakes = Mistakes::default();
        for (place, request) in requests.iter().enumerate() {
            let path = request.path.as_deref().expect("required");
            if grooverr_indexers::info(path).is_none() {
                mistakes.add_missing(place, "path", path);
            }
        }
        mistakes.check()?;
        Response::ok(BatchUpdateIndexersResponse {
            results: self.update_indexers(&ctx, requests).await?,
            ..BatchUpdateIndexersResponse::default()
        })
    }

    async fn refresh_indexer(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RefreshIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        let path = request.to_owned_message().path.expect("required");
        let wanted = path.clone();
        let refresh = move |tx: &Transaction<'_>, _: &mut _| {
            let sql = "UPDATE indexer SET refresh_time = ? WHERE path = ?";
            tx.execute(sql, [&time::now(), &wanted])?;
            get(tx, &wanted)
        };
        let updated = self.db.write(Caller::of(&ctx), refresh).await?;
        self.signals.wake_site(&path);
        Response::ok(updated)
    }

    async fn test_indexer(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, TestIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        let path = request.to_owned_message().path.expect("required");
        let info = grooverr_indexers::info(&path).ok_or_else(|| error::not_found(&path))?;
        let site = self
            .indexers
            .site(info.id)
            .map_err(|failure| error::blocked_by_problem(problem(&failure)))?;
        let failure = site.test().await.err();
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
        let updated = updated.await?;
        if failure.is_none() {
            self.signals.wake_site(&path);
        }
        Response::ok(updated)
    }
}

impl App {
    /// Changes indexers, all or none, and gives them in the same order.
    async fn update_indexers(
        &self,
        ctx: &RequestContext,
        requests: Vec<UpdateIndexerRequest>,
    ) -> Result<Vec<Indexer>, Error> {
        let updated = self.db.write(Caller::of(ctx), move |tx, changes| {
            let updated = requests
                .into_iter()
                .map(|request| update(tx, changes, request));
            updated.collect::<Result<Vec<_>, _>>()
        });
        let updated = updated.await?;
        if updated.iter().any(|(_, changed)| *changed) {
            self.signals.catalogue.wake();
        }
        for (indexer, changed) in &updated {
            if *changed
                && indexer.enabled == Some(true)
                && let Some(path) = &indexer.path
            {
                self.signals.wake_site(path);
            }
        }
        Ok(updated.into_iter().map(|(indexer, _)| indexer).collect())
    }
}

/// Changes one indexer, and says if something is different now.
fn update(
    tx: &Transaction<'_>,
    changes: &mut Changes,
    request: UpdateIndexerRequest,
) -> Result<(Indexer, bool), Error> {
    let path = request.path.expect("required");
    let indexer = request.indexer.into_option().expect("required");
    let fields = mask::fields(request.update_mask.as_option(), &indexer);
    let mut written = Vec::new();
    if fields.iter().any(|field| field == "enabled") {
        let value = indexer.enabled.unwrap_or(false);
        let sql = "UPDATE indexer SET enabled = ? WHERE path = ? AND enabled IS NOT ?";
        if tx.execute(sql, params![value, &path, value])? > 0 {
            written.push("enabled".to_owned());
        }
    }
    if fields.iter().any(|field| field == "priority") {
        let value = indexer.priority.unwrap_or(DEFAULT_PRIORITY);
        let sql = "UPDATE indexer SET priority = ? WHERE path = ? AND priority IS NOT ?";
        if tx.execute(sql, params![value, &path, value])? > 0 {
            written.push("priority".to_owned());
        }
    }
    if written.is_empty() {
        return Ok((get(tx, &path)?, false));
    }
    let sql = "UPDATE indexer SET update_time = ? WHERE path = ?";
    tx.execute(sql, [&time::now(), &path])?;
    let new = get(tx, &path)?;
    let name = new.display_name.as_deref().unwrap_or_default();
    changes.update(&path, name, written);
    Ok((new, true))
}
