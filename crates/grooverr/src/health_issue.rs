//! `HealthIssueService`: what a person must correct on the whole server.

use buffa::Enumeration;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_proto::v1::{
    GetHealthIssueRequest, HealthIssue, HealthIssueService, ListHealthIssuesRequest,
    ListHealthIssuesResponse, Problem, problem::Reason,
};
use rusqlite::{Connection, Row};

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

/// All problems that a person can correct, one row for each problem of each resource.
const ISSUES: &str = "WITH issue(resource, problem) AS (
    SELECT library.path, j.value
    FROM library JOIN library_state ON library_state.library = library.path, json_each(library_state.problems) j
    WHERE library_state.state = 'FAILED'
    UNION ALL
    SELECT pack.path, j.value FROM pack, json_each(pack.problems) j
    UNION ALL
    SELECT projection.path, j.value FROM projection, json_each(projection.problems) j
    WHERE projection.state = 'FAILED'
    UNION ALL
    SELECT indexer.path, j.value FROM indexer, json_each(indexer.problems) j
    WHERE indexer.enabled = 1 AND indexer.state = 'FAILED'
    UNION ALL
    SELECT download.path, j.value FROM download, json_each(download.problems) j
    WHERE download.state = 'FAILED'
    UNION ALL
    SELECT player.path, j.value FROM player, json_each(player.problems) j
    UNION ALL
    SELECT user.path, json_object('reason', 'PLAYER_MISSING', 'message',
        'The profile of `' || user.player || '` is gone. Bring it back, or set another player.')
    FROM user LEFT JOIN player ON player.path = user.player
    WHERE user.player IS NOT NULL AND player.id IS NULL
    UNION ALL
    SELECT NULL, j.value FROM server_problem, json_each(server_problem.problems) j
)";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "resource",
            sql: "issue.resource",
            kind: Kind::Path(None),
        },
        Field {
            name: "problem.reason",
            sql: "json_extract(issue.problem, '$.reason')",
            kind: Kind::Name(filter::names::<Reason>),
        },
    ],
    functions: &[],
    lists: &[],
};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl HealthIssueService for App {
    async fn get_health_issue(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetHealthIssueRequest>,
    ) -> ServiceResult<HealthIssue> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_health_issues(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListHealthIssuesRequest>,
    ) -> ServiceResult<ListHealthIssuesResponse> {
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

fn from_row(row: &Row<'_>) -> rusqlite::Result<HealthIssue> {
    let resource: Option<String> = row.get("resource")?;
    let problem: Problem = row::json(row, "problem")?.unwrap_or_default();
    let path = format!(
        "health-issues/{}",
        health_issue_id(resource.as_deref(), &problem)
    );
    Ok(HealthIssue {
        path: Some(path),
        resource,
        problem: Some(problem).into(),
        ..HealthIssue::default()
    })
}

/// The ID of a problem of a resource, the same as long as the problem is there.
#[must_use]
pub fn health_issue_id(resource: Option<&str>, problem: &Problem) -> String {
    let reason = problem
        .reason
        .and_then(|value| value.as_known())
        .unwrap_or(Reason::UNEXPECTED);
    let name = reason.proto_name().to_ascii_lowercase().replace('_', "-");
    let mut key = resource.unwrap_or_default().to_owned();
    key.push('\0');
    key.push_str(reason.proto_name());
    key.push('\0');
    match reason {
        Reason::INVALID_FILE => key.push_str(problem.file.as_deref().unwrap_or_default()),
        Reason::STORAGE_FAILED | Reason::ORIGINAL_MISSING | Reason::SONGS_IGNORED => {
            key.push_str(problem.folder.as_deref().unwrap_or_default());
        }
        Reason::UNRESOLVED_FILTER => {
            key.push_str(problem.missing_resource.as_deref().unwrap_or_default());
        }
        Reason::UNEXPECTED => key.push_str(problem.message.as_deref().unwrap_or_default()),
        _ => {}
    }
    id::from_name_and(&name, &key)
}

/// Reads one health issue, which must still be there.
///
/// # Errors
///
/// `NOT_FOUND` when its cause is corrected.
pub fn get(conn: &Connection, path: &str) -> Result<HealthIssue, Error> {
    let sql = format!("{ISSUES} SELECT issue.resource, issue.problem FROM issue");
    let mut statement = conn.prepare(&sql)?;
    let mut rows = statement.query_map([], from_row)?;
    while let Some(issue) = rows.next().transpose()? {
        if issue.path.as_deref() == Some(path) {
            return Ok(issue);
        }
    }
    Err(error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    page: &Page,
) -> Result<ListHealthIssuesResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let count = format!(
        "{ISSUES} SELECT count(*) FROM issue WHERE {}",
        condition.sql
    );
    let limit = page.limit();
    let sql = format!(
        "{ISSUES} SELECT issue.resource, issue.problem FROM issue WHERE {}
            ORDER BY issue.resource IS NOT NULL, issue.resource,
                json_extract(issue.problem, '$.reason'), issue.problem {limit}",
        condition.sql
    );
    let found = page.read(conn, &count, &sql, &condition.values, from_row)?;
    Ok(ListHealthIssuesResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListHealthIssuesResponse::default()
    })
}
