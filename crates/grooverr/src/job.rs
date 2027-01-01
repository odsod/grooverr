//! `JobService`: what Grooverr did by itself in the background (ADR-0050).

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetJobRequest, Job, JobService, ListJobsRequest, ListJobsResponse,
    job::{State, Type},
};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Table},
        page::Page,
        row,
    },
};

pub(crate) mod run;

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "type",
            sql: "job.type",
            kind: Kind::Name(filter::names::<Type>),
        },
        Field {
            name: "state",
            sql: "job.state",
            kind: Kind::Name(filter::names::<State>),
        },
        Field {
            name: "create_time",
            sql: "job.create_time",
            kind: Kind::Time,
        },
        Field {
            name: "resource",
            sql: "job.resource",
            kind: Kind::Path(None),
        },
        Field {
            name: "requested",
            sql: "job.requested",
            kind: Kind::Flag,
        },
    ],
    functions: &[],
    lists: &[],
};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl JobService for App {
    async fn get_job(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetJobRequest>,
    ) -> ServiceResult<Job> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_jobs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListJobsRequest>,
    ) -> ServiceResult<ListJobsResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, &page);
        Response::ok(self.db.read(read).await?)
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Job> {
    Ok(Job {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        r#type: row::value(row, "type")?,
        state: row::value(row, "state")?,
        problems: row::problems(row)?,
        end_time: row::time(row, "end_time")?.into(),
        resource: row.get("resource")?,
        requested: row.get("requested")?,
        done_count: row.get("done_count")?,
        total_count: row.get("total_count")?,
        new_song_count: row.get("new_song_count")?,
        changed_song_count: row.get("changed_song_count")?,
        deleted_song_count: row.get("deleted_song_count")?,
        ..Job::default()
    })
}

/// Reads one job.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Job, Error> {
    let job = conn
        .query_row("SELECT * FROM job WHERE path = ?", [path], from_row)
        .optional()?;
    job.ok_or_else(|| error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    page: &Page,
) -> Result<ListJobsResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let count = format!("SELECT count(*) FROM job WHERE {}", condition.sql);
    let limit = page.limit();
    let sql = format!(
        "SELECT * FROM job WHERE {} ORDER BY job.create_time DESC, job.id DESC {limit}",
        condition.sql
    );
    let found = page.read(conn, &count, &sql, &condition.values, from_row)?;
    Ok(ListJobsResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListJobsResponse::default()
    })
}
