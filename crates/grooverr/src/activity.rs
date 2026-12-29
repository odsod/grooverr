//! `ActivityService`: what calls changed, and who sees which (ADR-0012, ADR-0021).

use buffa::Enumeration;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    Activity, ActivityService, GetActivityRequest, ListActivitiesRequest, ListActivitiesResponse,
    Role,
    activity::{Change, View, change::Type},
};
use rusqlite::{Connection, OptionalExtension, Row, params_from_iter, types::Value};

use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, List, Table},
        page::{self, Page},
        row,
    },
};

const CHANGE_COUNT: &str =
    "(SELECT count(*) FROM activity_change WHERE activity_change.activity = a.id)";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "method",
            sql: "a.method",
            kind: Kind::Text,
        },
        Field {
            name: "create_time",
            sql: "a.create_time",
            kind: Kind::Time,
        },
        Field {
            name: "user",
            sql: "a.user",
            kind: Kind::Path(None),
        },
        Field {
            name: "api_key",
            sql: "a.api_key",
            kind: Kind::Path(None),
        },
        Field {
            name: "change_count",
            sql: CHANGE_COUNT,
            kind: Kind::Number,
        },
    ],
    functions: &[],
    lists: &[List {
        name: "changes",
        sql: "EXISTS (SELECT 1 FROM activity_change WHERE activity_change.activity = a.id AND {})",
        fields: &[
            Field {
                name: "display_name",
                sql: "activity_change.display_name",
                kind: Kind::Text,
            },
            Field {
                name: "type",
                sql: "activity_change.type",
                kind: Kind::Name(filter::names::<Type>),
            },
            Field {
                name: "resource",
                sql: "activity_change.resource",
                kind: Kind::Text,
            },
            Field {
                name: "fields",
                sql: "activity_change.fields",
                kind: Kind::Texts,
            },
        ],
    }],
};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl ActivityService for App {
    async fn get_activity(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, GetActivityRequest>,
    ) -> ServiceResult<Activity> {
        let path = request.to_owned_message().path.expect("required");
        let caller = Caller::of(&ctx).clone();
        Response::ok(self.db.read(move |conn| get(conn, &path, &caller)).await?)
    }

    async fn list_activities(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListActivitiesRequest>,
    ) -> ServiceResult<ListActivitiesResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let view = request.view.and_then(|view| view.as_known());
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, view, &page);
        Response::ok(self.db.read(read).await?)
    }
}

/// Without `changes`, as the view `BASIC`.
fn from_row(row: &Row<'_>) -> rusqlite::Result<Activity> {
    Ok(Activity {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        method: row.get("method")?,
        user: row.get("user")?,
        api_key: row.get("api_key")?,
        change_count: row.get("change_count")?,
        view: Some(View::BASIC.into()),
        ..Activity::default()
    })
}

fn select() -> String {
    format!(
        "SELECT a.path, a.create_time, a.method, a.user, a.api_key, {CHANGE_COUNT} AS change_count FROM activity a"
    )
}

/// Reads one activity, with all that it changed.
///
/// # Errors
///
/// `NOT_FOUND` if there is no such activity, or it is not for the caller.
pub fn get(conn: &Connection, path: &str, caller: &Caller) -> Result<Activity, Error> {
    let mut values = vec![Value::Text(path.to_owned())];
    let visible = visible(caller, &mut values);
    let sql = format!("{} WHERE a.path = ? AND {visible}", select());
    let activity = conn
        .query_row(&sql, params_from_iter(&values), from_row)
        .optional()?;
    with_changes(conn, activity.ok_or_else(|| error::not_found(path))?)
}

fn with_changes(conn: &Connection, activity: Activity) -> Result<Activity, Error> {
    let sql = "SELECT change.display_name, change.type, change.resource, change.fields
        FROM activity JOIN activity_change change ON change.activity = activity.id
        WHERE activity.path = ? ORDER BY change.position";
    let mut changes = conn.prepare_cached(sql)?;
    let mut changes = changes.query([&activity.path])?;
    let mut list = Vec::new();
    while let Some(row) = changes.next()? {
        list.push(change_from_row(row)?);
    }
    Ok(Activity {
        view: Some(View::FULL.into()),
        changes: list,
        ..activity
    })
}

fn change_from_row(row: &Row<'_>) -> rusqlite::Result<Change> {
    Ok(Change {
        display_name: row.get("display_name")?,
        r#type: Some(row::known::<Type>(row, "type")?.into()),
        resource: row.get("resource")?,
        fields: row::json(row, "fields")?.unwrap_or_default(),
        ..Change::default()
    })
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    view: Option<View>,
    page: &Page,
) -> Result<ListActivitiesResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let mut values = condition.values;
    let visible = visible(caller, &mut values);
    let sql = format!(
        "SELECT count(*) FROM activity a WHERE {} AND {visible}",
        condition.sql
    );
    let total = conn.query_row(&sql, params_from_iter(&values), |row| row.get(0))?;
    let sql = format!(
        "{} WHERE {} AND {visible} ORDER BY a.create_time DESC, a.id DESC LIMIT {} OFFSET {}",
        select(),
        condition.sql,
        page.size,
        page.offset
    );
    let mut rows = conn.prepare(&sql)?;
    let activities = rows.query_map(params_from_iter(&values), from_row)?;
    let full = matches!(view, Some(View::FULL));
    let results = activities.map(|activity| {
        if full {
            with_changes(conn, activity?)
        } else {
            Ok(activity?)
        }
    });
    Ok(ListActivitiesResponse {
        results: results.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListActivitiesResponse::default()
    })
}

/// Which activities the caller sees. Admins see all. Others see those for everybody, and those that changed one of
/// their own keys or logins.
fn visible(caller: &Caller, values: &mut Vec<Value>) -> &'static str {
    let Some(user) = caller.signed_in() else {
        return "FALSE";
    };
    if user.role.to_i32() >= Role::ADMIN.to_i32() {
        return "TRUE";
    }
    values.push(user.user.clone().into());
    "(a.owner IS NULL OR a.owner = ?)"
}
