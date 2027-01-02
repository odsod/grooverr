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
    SELECT state.song_folder, j.value FROM song_folder_state state, json_each(state.problems) j
    UNION ALL
    SELECT pack.path, j.value FROM pack, json_each(pack.problems) j
    UNION ALL
    SELECT site.path, j.value FROM site, json_each(site.problems) j
    WHERE site.enabled = 1 AND site.state = 'FAILED'
    UNION ALL
    SELECT site_profile.path, j.value FROM site_profile, json_each(site_profile.problems) j
    UNION ALL
    SELECT download.path, j.value FROM download, json_each(download.problems) j
    WHERE download.state = 'FAILED'
    UNION ALL
    SELECT state.game, j.value FROM game_state state, json_each(state.problems) j
    UNION ALL
    SELECT profile.path, j.value FROM game_profile profile, json_each(profile.problems) j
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
        Reason::INVALID_FILE | Reason::CONFLICT_COPY => {
            key.push_str(problem.file.as_deref().unwrap_or_default());
        }
        Reason::STORAGE_FAILED
        | Reason::SONGS_IGNORED
        | Reason::WRONG_DIRECTORY
        | Reason::STORAGE_LOW
        | Reason::STORAGE_NOT_KEPT
        | Reason::NOT_WRITABLE => {
            key.push_str(problem.directory.as_deref().unwrap_or_default());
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
