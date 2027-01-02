//! `SessionService`: login and logout in a browser.

use axum::http::{HeaderMap, header};
use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_proto::v1::{
    CreateSessionRequest, DeleteSessionRequest, GetSessionRequest, ListSessionsRequest,
    ListSessionsResponse, Session, SessionService,
};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    app::App,
    server::{
        access::{COOKIE, SESSION_LIFE},
        caller::Caller,
        database::Changes,
        error::{self, Error},
        page::Page,
        row, secret, time,
    },
    user,
};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl SessionService for App {
    async fn get_session(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetSessionRequest>,
    ) -> ServiceResult<Session> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_sessions(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListSessionsRequest>,
    ) -> ServiceResult<ListSessionsResponse> {
        let request = request.to_owned_message();
        let parent = request.parent.expect("required");
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&parent],
        )?;
        Response::ok(self.db.read(move |conn| list(conn, &parent, &page)).await?)
    }

    async fn create_session(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateSessionRequest>,
    ) -> ServiceResult<Session> {
        let request = request.to_owned_message();
        let user = request.parent.expect("required");
        let password = request
            .session
            .into_option()
            .and_then(|session| session.password)
            .expect("required");
        let found = {
            let user = user.clone();
            self.db.read(move |conn| find_password(conn, &user)).await?
        };
        let exists = found.is_some();
        if !secret::is_password(password, found).await? {
            // Else it can be a password that somebody typed in the wrong field.
            let user = if exists {
                &user
            } else {
                "a name without a password"
            };
            tracing::warn!(user, "wrong password");
            return Err(error::wrong_password().into());
        }
        let caller = Caller::of(&ctx).signed_in_as(&user);
        let token = secret::random();
        let token_hash = secret::hash(&token);
        let browser = browser(ctx.headers());
        let created = self.db.write(&caller, move |tx, changes| {
            insert(tx, changes, &user, &browser, &token_hash)
        });
        let cookie = cookie(ctx.headers(), &token, SESSION_LIFE.as_secs());
        Ok(Response::new(created.await?).with_header(header::SET_COOKIE, cookie))
    }

    async fn delete_session(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteSessionRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        let caller = Caller::of(&ctx);
        let own = caller.session() == Some(&path);
        self.db
            .write(caller, move |tx, changes| delete(tx, changes, &path))
            .await?;
        let response = Response::new(Empty::default());
        if !own {
            return Ok(response);
        }
        Ok(response.with_header(header::SET_COOKIE, cookie(ctx.headers(), "", 0)))
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        path: row.get("path")?,
        user: row.get::<_, String>("path").map(|path| id::parent(&path))?,
        create_time: row::time(row, "create_time")?.into(),
        display_name: row.get("display_name")?,
        expire_time: row::time(row, "expire_time")?.into(),
        ..Session::default()
    })
}

fn get(conn: &Connection, path: &str) -> Result<Session, Error> {
    let sql = "SELECT * FROM session WHERE path = ? AND expire_time > ?";
    let session = conn
        .query_row(sql, [path, &time::now()], from_row)
        .optional()?;
    session.ok_or_else(|| error::not_found(path))
}

fn list(conn: &Connection, user: &str, page: &Page) -> Result<ListSessionsResponse, Error> {
    if user != "users/-" {
        user::get(conn, user)?;
    }
    let limit = page.limit();
    let values = [user.to_owned().into(), time::now().into()];
    let count = "SELECT count(*) FROM session WHERE ? IN ('users/-', user) AND expire_time > ?";
    let sql = format!(
        "SELECT * FROM session WHERE ? IN ('users/-', user) AND expire_time > ? ORDER BY id DESC {limit}"
    );
    let found = page.read(conn, count, &sql, &values, from_row)?;
    Ok(ListSessionsResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListSessionsResponse::default()
    })
}

/// The hash of the password, if there is such a user with one.
fn find_password(conn: &Connection, user: &str) -> Result<Option<String>, Error> {
    let sql = "SELECT password_hash FROM user WHERE path = ?";
    let found = conn.query_row(sql, [user], |row| row.get(0)).optional()?;
    Ok(found.flatten())
}

fn insert(
    conn: &Connection,
    changes: &mut Changes,
    user: &str,
    browser: &str,
    token_hash: &str,
) -> Result<Session, Error> {
    // Those that ended are of no use, and nobody else deletes them.
    conn.execute("DELETE FROM session WHERE expire_time <= ?", [time::now()])?;
    let now = time::now();
    let path = conn.query_row(
        "INSERT INTO session (user, display_name, token_hash, create_time, last_use_time, expire_time)
            VALUES (?, ?, ?, ?, ?, ?) RETURNING id",
        (user, browser, token_hash, &now, &now, time::from_now(SESSION_LIFE)),
        |row| Ok(format!("{user}/sessions/{}", row.get::<_, i64>(0)?)),
    )?;
    changes.create(&path, browser);
    get(conn, &path)
}

fn delete(conn: &Connection, changes: &mut Changes, path: &str) -> Result<(), Error> {
    let session = get(conn, path)?;
    conn.execute("DELETE FROM session WHERE path = ?", [path])?;
    changes.delete(path, session.display_name.as_deref().unwrap_or_default());
    Ok(())
}

/// The settings are explained in ADR-0012. A browser drops a `Secure` cookie on plain HTTP, so it depends on the page.
fn cookie(headers: &HeaderMap, token: &str, seconds: u64) -> String {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|origin| origin.to_str().ok());
    let secure = if origin.is_some_and(|origin| origin.starts_with("https://")) {
        "; Secure"
    } else {
        ""
    };
    format!("{COOKIE}={token}; Path=/; Max-Age={seconds}; HttpOnly; SameSite=Lax{secure}")
}

/// Such as `Firefox on Android`.
fn browser(headers: &HeaderMap) -> String {
    let agent = headers
        .get(header::USER_AGENT)
        .and_then(|agent| agent.to_str().ok())
        .unwrap_or_default();
    // Each browser also names those that it is like, so the order matters.
    let find = |names: &[(&str, &'static str)]| {
        names
            .iter()
            .find(|(part, _)| agent.contains(part))
            .map(|(_, name)| *name)
    };
    let browser = find(&[
        ("Edg", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("FxiOS/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("CriOS/", "Chrome"),
        ("Safari/", "Safari"),
    ]);
    let system = find(&[
        ("Android", "Android"),
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Windows", "Windows"),
        ("Mac OS", "macOS"),
        ("Linux", "Linux"),
    ]);
    match (browser, system) {
        (Some(browser), Some(system)) => format!("{browser} on {system}"),
        (Some(name), None) | (None, Some(name)) => name.to_owned(),
        (None, None) => "Unknown browser".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_has_a_short_name() {
        for (agent, name) in [
            (
                "Mozilla/5.0 (Android 14; Mobile; rv:140.0) Gecko/140.0 Firefox/140.0",
                "Firefox on Android",
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36 Edg/140.0",
                "Edge on Windows",
            ),
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1",
                "Safari on iPhone",
            ),
            ("curl/8.9.1", "Unknown browser"),
        ] {
            let headers = HeaderMap::from_iter([(header::USER_AGENT, agent.parse().unwrap())]);
            assert_eq!(browser(&headers), name);
        }
    }

    #[test]
    fn a_cookie_is_secure_on_https() {
        let page = |origin: &'static str| {
            HeaderMap::from_iter([(header::ORIGIN, origin.parse().unwrap())])
        };
        assert!(cookie(&page("https://songs.example"), "x", 1).ends_with("; Secure"));
        assert!(!cookie(&page("http://songs.example"), "x", 1).contains("Secure"));
    }
}
