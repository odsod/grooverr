//! `UserService`: the people and agents that use Grooverr.

mod access;
pub mod password;

use anyhow::bail;
use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreateUserRequest, DeleteUserRequest, GetUserAccessRequest, GetUserRequest, ListUsersRequest,
    ListUsersResponse, Role, UpdateUserAccessRequest, UpdateUserRequest, User, UserAccess,
    UserService, problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    app::App,
    server::{
        access::any_user,
        caller::Caller,
        database::Changes,
        error::{self, Children, Error},
        mask,
        page::Page,
        problems, row, secret, time,
    },
};

/// The profile of the player can be gone, so `player` is only set if it is there.
const SELECT: &str = "SELECT user.*, player.path AS found_player FROM user LEFT JOIN player ON player.path = user.player";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl UserService for App {
    async fn get_user(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetUserRequest>,
    ) -> ServiceResult<User> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_users(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListUsersRequest>,
    ) -> ServiceResult<ListUsersResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        Response::ok(self.db.read(move |conn| list(conn, &page)).await?)
    }

    async fn get_user_access(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetUserAccessRequest>,
    ) -> ServiceResult<UserAccess> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| access::get(conn, &path)).await?)
    }

    async fn create_user(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateUserRequest>,
    ) -> ServiceResult<User> {
        let request = request.to_owned_message();
        let path = format!("users/{}", request.id.expect("required"));
        let user = request.user.into_option().expect("required");
        let caller = Caller::of(&ctx);
        // Only the first user is made without a login.
        let first = caller.signed_in().is_none();
        if first && user.password.is_none() {
            return Err(error::invalid_field(
                "user.password",
                "The first user must have one, or nobody could log in.",
            )
            .into());
        }
        let password_hash = match user.password {
            Some(password) => Some(secret::hash_password(password).await?),
            None => None,
        };
        let (role, caller) = if first {
            // It has no session yet, so the Activity has only the user.
            (Role::ADMIN, caller.signed_in_as(&path))
        } else {
            (Role::MEMBER, caller.clone())
        };
        let user = User {
            path: Some(path),
            display_name: user.display_name,
            role: Some(role.into()),
            ..User::default()
        };
        let created = self.db.write(&caller, move |tx, changes| {
            // Two people can open a new server at the same time.
            if first && any_user(tx)? {
                return Err(error::not_signed_in(
                    "Somebody made the first user a moment ago.",
                ));
            }
            insert(tx, changes, &user, password_hash.as_deref())
        });
        Response::ok(created.await?)
    }

    async fn update_user(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateUserRequest>,
    ) -> ServiceResult<User> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let user = request.user.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &user);
        let caller = Caller::of(&ctx);
        let new_password = fields.iter().any(|field| field == "password");
        if new_password && caller.api_key().is_some() {
            return Err(
                error::not_signed_in("An API key cannot change a password. Log in first.").into(),
            );
        }
        let password_hash = match user.password.clone() {
            Some(password) if new_password => Some(secret::hash_password(password).await?),
            _ => None,
        };
        let session = caller.session().map(ToOwned::to_owned);
        let updated = self.db.write(caller, move |tx, changes| {
            let old = get(tx, &path)?;
            let mut changed = Vec::new();
            if fields.iter().any(|field| field == "display_name")
                && set_display_name(tx, &path, user.display_name)?
            {
                changed.push("display_name".to_owned());
            }
            if new_password {
                write_password(
                    tx,
                    changes,
                    &path,
                    password_hash.as_deref(),
                    session.as_deref(),
                )?;
                check_admin_left(tx, &path)?;
                changed.push("password".to_owned());
            }
            if changed.is_empty() {
                return Ok(old);
            }
            set_update_time(tx, &path)?;
            let new = get(tx, &path)?;
            changes.update(&path, name(&new), changed);
            Ok(new)
        });
        Response::ok(updated.await?)
    }

    async fn update_user_access(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateUserAccessRequest>,
    ) -> ServiceResult<UserAccess> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let user_access = request.user_access.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &user_access);
        let caller = Caller::of(&ctx);
        let updated = self.db.write(caller, move |tx, changes| {
            access::update(tx, changes, &path, &user_access, &fields)
        });
        Response::ok(updated.await?)
    }

    async fn delete_user(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteUserRequest>,
    ) -> ServiceResult<Empty> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let force = request.force.unwrap_or_default();
        let caller = Caller::of(&ctx);
        self.db
            .write(caller, move |tx, changes| delete(tx, changes, &path, force))
            .await?;
        Response::ok(Empty::default())
    }
}

/// Reads one user.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<User, Error> {
    let user = conn
        .query_row(&format!("{SELECT} WHERE user.path = ?"), [path], from_row)
        .optional()?;
    user.ok_or_else(|| error::not_found(path))
}

/// Checks for a command that there is a user with this name. An error lists the names.
pub(crate) fn check_name(conn: &Connection, name: &str) -> anyhow::Result<()> {
    let mut names = conn.prepare("SELECT substr(path, 7) FROM user ORDER BY path")?;
    let names = names
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    if names.is_empty() {
        bail!("there is no user yet. Make the first one on the page");
    }
    if !names.iter().any(|each| each == name) {
        bail!("there is no user `{name}`. There are: {}", names.join(", "));
    }
    Ok(())
}

/// Makes sure that somebody can still manage the server. Call it after a change of a role, a password or a user: if it
/// fails, the change is undone.
///
/// # Errors
///
/// `LAST_ADMIN` if there is no Admin with a password any more.
pub fn check_admin_left(conn: &Connection, changed: &str) -> Result<(), Error> {
    let sql =
        "SELECT EXISTS (SELECT 1 FROM user WHERE role = 'ADMIN' AND password_hash IS NOT NULL)";
    let left = conn.query_row(sql, [], |row| row.get::<_, bool>(0))?;
    left.then_some(()).ok_or_else(|| error::last_admin(changed))
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<User> {
    let path = row.get::<_, String>("path")?;
    let display_name = row.get::<_, Option<String>>("display_name")?;
    let linked = row.get::<_, Option<String>>("player")?;
    let player = row.get::<_, Option<String>>("found_player")?;
    let missing = linked.filter(|_| player.is_none()).map(|linked| {
        let what =
            format!("The profile of `{linked}` is gone. Bring it back, or set another player.");
        problems::new(Reason::PLAYER_MISSING, what)
    });
    Ok(User {
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: Some(display_name.unwrap_or_else(|| path["users/".len()..].to_owned())),
        problems: missing.into_iter().collect(),
        role: row::value(row, "role")?,
        player,
        path: Some(path),
        ..User::default()
    })
}

fn list(conn: &Connection, page: &Page) -> Result<ListUsersResponse, Error> {
    let count = "SELECT count(*) FROM user";
    let limit = page.limit();
    let sql = format!(
        "{SELECT} ORDER BY ifnull(user.display_name, substr(user.path, 7)) COLLATE NOCASE, user.path {limit}"
    );
    let found = page.read(conn, count, &sql, &[], from_row)?;
    Ok(ListUsersResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListUsersResponse::default()
    })
}

fn insert(
    conn: &Connection,
    changes: &mut Changes,
    user: &User,
    password_hash: Option<&str>,
) -> Result<User, Error> {
    let path = user.path.as_deref().expect("the caller sets it");
    let role = user
        .role
        .and_then(|role| role.as_known())
        .expect("the caller sets it");
    let now = time::now();
    let inserted = conn.execute(
        "INSERT INTO user (path, display_name, password_hash, role, create_time, update_time, access_update_time)
            VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
        (path, &user.display_name, password_hash, row::name(role), &now, &now, &now),
    )?;
    if inserted == 0 {
        return Err(error::already_exists(path));
    }
    let user = get(conn, path)?;
    changes.create(path, name(&user));
    Ok(user)
}

/// Says if it is another name now.
fn set_display_name(
    conn: &Connection,
    path: &str,
    display_name: Option<String>,
) -> Result<bool, Error> {
    let sql = "UPDATE user SET display_name = ?1 WHERE path = ?2 AND display_name IS NOT ?1";
    Ok(conn.execute(sql, (display_name, path))? > 0)
}

fn set_update_time(conn: &Connection, path: &str) -> Result<(), Error> {
    let sql = "UPDATE user SET update_time = ? WHERE path = ?";
    conn.execute(sql, [&time::now(), path])?;
    Ok(())
}

/// Sets another password, and ends the logins of the user but `own`. The API keys stay.
fn write_password(
    conn: &Connection,
    changes: &mut Changes,
    user: &str,
    hash: Option<&str>,
    own: Option<&str>,
) -> Result<(), Error> {
    let sql = "UPDATE user SET password_hash = ? WHERE path = ?";
    conn.execute(sql, (hash, user))?;
    set_update_time(conn, user)?;
    end_other_sessions(conn, changes, user, own)
}

/// A new password is also the answer to a lost phone.
fn end_other_sessions(
    conn: &Connection,
    changes: &mut Changes,
    user: &str,
    own: Option<&str>,
) -> Result<(), Error> {
    let sql = "DELETE FROM session WHERE user = ?1 AND path IS NOT ?2 RETURNING path, display_name";
    let mut ended = conn.prepare(sql)?;
    let mut ended = ended.query((user, own))?;
    while let Some(row) = ended.next()? {
        changes.delete(&row.get::<_, String>(0)?, &row.get::<_, String>(1)?);
    }
    Ok(())
}

fn delete(conn: &Connection, changes: &mut Changes, path: &str, force: bool) -> Result<(), Error> {
    let user = get(conn, path)?;
    let mut children = Vec::new();
    let mut count = |name, table| -> Result<(), Error> {
        let mut found = conn.prepare(&format!(
            "SELECT path, display_name FROM {table} WHERE user = ?"
        ))?;
        let found = found.query_map([path], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        children.push((name, found.collect::<Result<Vec<_>, _>>()?));
        Ok(())
    };
    count("API keys", "api_key")?;
    count("sessions", "session")?;
    if !force && children.iter().any(|(_, found)| !found.is_empty()) {
        let children = children.iter().map(|(name, found)| Children {
            name,
            count: found.len(),
        });
        return Err(error::has_children(path, &children.collect::<Vec<_>>()));
    }
    // The keys and sessions go with it.
    conn.execute("DELETE FROM user WHERE path = ?", [path])?;
    check_admin_left(conn, path)?;
    changes.delete(path, name(&user));
    for (child, display_name) in children.iter().flat_map(|(_, found)| found) {
        changes.delete(child, display_name);
    }
    Ok(())
}

fn name(user: &User) -> &str {
    user.display_name.as_deref().unwrap_or_default()
}
