//! Who calls, and if they may (ADR-0012). No method checks this itself.

use std::time::Duration;

use axum::http::{HeaderMap, header};
use buffa::Enumeration;
use grooverr_proto::v1::Role;
use rusqlite::{Connection, OptionalExtension};

use crate::server::{
    caller::{Caller, Login, SignedIn},
    database::Db,
    error::{self, Error},
    log, row,
    schema::{Access, Method},
    secret, time,
};

/// The cookie of a session.
pub const COOKIE: &str = "grooverr_session";
/// How long a session lives without a use.
pub const SESSION_LIFE: Duration = Duration::from_hours(30 * 24);
/// The time of the last use is written no more often than this.
const USE_STEP: Duration = Duration::from_hours(1);
/// The only method that works without a user, to make the first one.
const FIRST_METHOD: &str = "CreateUser";

/// Finds the caller, and checks that their role is enough for at least their own things.
///
/// # Errors
///
/// `NO_USER`, `NOT_SIGNED_IN` or `ROLE_TOO_LOW`.
pub async fn find_caller(db: &Db, method: &Method, headers: &HeaderMap) -> Result<Caller, Error> {
    let name = method.name.clone();
    let Access::Role { own, .. } = method.access else {
        db.read(|conn| any_user(conn)?.then_some(()).ok_or_else(error::no_user))
            .await?;
        return Ok(Caller::nobody(name));
    };
    sign_in(db, name, headers, own).await
}

/// The caller of a route that is not a method of the schema, such as an upload.
///
/// # Errors
///
/// `NO_USER`, `NOT_SIGNED_IN` or `ROLE_TOO_LOW`.
pub async fn sign_in(
    db: &Db,
    method: String,
    headers: &HeaderMap,
    required: Role,
) -> Result<Caller, Error> {
    let key = headers.get(header::AUTHORIZATION).map(|value| {
        let value = value.to_str().unwrap_or_default();
        value
            .strip_prefix("Bearer ")
            .unwrap_or_default()
            .trim()
            .to_owned()
    });
    let cookie = session_cookie(headers);
    let first = method == FIRST_METHOD;
    let found = db
        .read(move |conn| {
            let found = match (&key, &cookie) {
                (Some(key), _) => find_by_key(conn, key)?,
                (None, Some(cookie)) => find_by_cookie(conn, cookie)?,
                (None, None) => None,
            };
            match found {
                Some(found) => Ok(Some(found)),
                None if !any_user(conn)? => first.then_some(None).ok_or_else(error::no_user),
                None if key.is_some() => {
                    Err(error::not_signed_in("The API key is wrong or was deleted."))
                }
                None if cookie.is_some() => Err(error::not_signed_in("The session has ended.")),
                None => Err(error::not_signed_in("The call has no login.")),
            }
        })
        .await?;
    let Some((user, last_use)) = found else {
        return Ok(Caller::nobody(method));
    };
    if let Some(login) = &user.login {
        log::add_caller(login);
    }
    if last_use < time::before_now(USE_STEP) {
        write_use(db, user.login.clone()).await?;
    }
    if user.role.to_i32() < required.to_i32() {
        return Err(error::role_too_low(&method, required));
    }
    Ok(Caller::user(method, user))
}

/// Checks that the caller may do this to what belongs to `owners`: paths of the request, and the fields with `owner`.
///
/// # Errors
///
/// `ROLE_TOO_LOW` if one of them belongs to somebody else.
pub async fn check_owners(
    db: &Db,
    method: &Method,
    caller: &Caller,
    owners: Vec<String>,
) -> Result<(), Error> {
    let (Access::Role { others, .. }, Some(user)) = (method.access, caller.signed_in()) else {
        return Ok(());
    };
    if user.role.to_i32() >= others.to_i32() {
        return Ok(());
    }
    for path in owners {
        let is_own = if path.starts_with("users/") {
            is_in(&path, &user.user)
        } else if path.starts_with("players/") {
            user.player
                .as_deref()
                .is_some_and(|player| is_in(&path, player))
        } else {
            let owner = db.read(move |conn| owner_of_playlist(conn, &path)).await?;
            owner.is_none() || owner == user.player
        };
        if !is_own {
            return Err(error::role_too_low(&method.name, others));
        }
    }
    Ok(())
}

fn is_in(path: &str, parent: &str) -> bool {
    path.strip_prefix(parent)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The only resource with an owner that is not in its path. One that does not exist is nobody's, and the method says so.
fn owner_of_playlist(conn: &Connection, path: &str) -> Result<Option<String>, Error> {
    let sql = "SELECT player.path FROM playlist LEFT JOIN game_profile ON game_profile.id = playlist.profile
            LEFT JOIN player ON player.id = game_profile.player WHERE playlist.path = ?";
    let owner = conn.query_row(sql, [path], |row| row.get(0)).optional()?;
    Ok(owner.flatten())
}

/// The secret in the cookie of a browser.
#[must_use]
pub fn session_cookie(headers: &HeaderMap) -> Option<String> {
    let cookies = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok());
    cookies
        .flat_map(|value| value.split(';'))
        .find_map(|cookie| {
            let (name, value) = cookie.trim().split_once('=')?;
            (name == COOKIE).then(|| value.to_owned())
        })
}

/// If there is a user. If not, the server is new.
///
/// # Errors
///
/// If the database cannot be read.
pub fn any_user(conn: &Connection) -> Result<bool, Error> {
    Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM user)", [], |row| row.get(0))?)
}

/// Also gives the time of the last use.
fn find_by_key(conn: &Connection, key: &str) -> Result<Option<(SignedIn, String)>, Error> {
    let sql = "SELECT user.path AS user, user.role, player.path AS player, api_key.path AS login, api_key.role AS key_role,
          ifnull(api_key.last_use_time, '') AS used
        FROM api_key JOIN user ON user.path = api_key.user LEFT JOIN player ON player.path = user.player
        WHERE api_key.secret_hash = ?";
    let found = conn.query_row(sql, [secret::hash(key)], |row| {
        let key_role = row::known::<Role>(row, "key_role")?;
        let user_role = row::known::<Role>(row, "role")?;
        let role = if key_role.to_i32() < user_role.to_i32() {
            key_role
        } else {
            user_role
        };
        let user = SignedIn {
            user: row.get("user")?,
            role,
            player: row.get("player")?,
            login: Some(Login::ApiKey(row.get("login")?)),
        };
        Ok((user, row.get("used")?))
    });
    Ok(found.optional()?)
}

fn find_by_cookie(conn: &Connection, cookie: &str) -> Result<Option<(SignedIn, String)>, Error> {
    let sql = "SELECT user.path AS user, user.role, player.path AS player, session.path AS login, session.last_use_time AS used
        FROM session JOIN user ON user.path = session.user LEFT JOIN player ON player.path = user.player
        WHERE session.token_hash = ? AND session.expire_time > ?";
    let found = conn.query_row(sql, [secret::hash(cookie), time::now()], |row| {
        let user = SignedIn {
            user: row.get("user")?,
            role: row::known(row, "role")?,
            player: row.get("player")?,
            login: Some(Login::Session(row.get("login")?)),
        };
        Ok((user, row.get("used")?))
    });
    Ok(found.optional()?)
}

async fn write_use(db: &Db, login: Option<Login>) -> Result<(), Error> {
    db.write(&Caller::server(), move |tx, _| {
        match login {
            Some(Login::Session(path)) => tx.execute(
                "UPDATE session SET last_use_time = ?, expire_time = ? WHERE path = ?",
                [time::now(), time::from_now(SESSION_LIFE), path],
            )?,
            Some(Login::ApiKey(path)) => tx.execute(
                "UPDATE api_key SET last_use_time = ? WHERE path = ?",
                [time::now(), path],
            )?,
            None => 0,
        };
        Ok(())
    })
    .await
}
