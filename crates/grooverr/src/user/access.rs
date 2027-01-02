//! `UserAccess`: what a user can do. Its calls are in `UserService`.

use grooverr_proto::v1::UserAccess;
use rusqlite::{Connection, OptionalExtension, Row};

use crate::{
    server::{
        database::Changes,
        error::{self, Error},
        row, time,
    },
    user,
};

/// Reads what one user can do.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<UserAccess, Error> {
    let sql = "SELECT user.path, user.role, user.access_update_time, player.path AS found_player
        FROM user LEFT JOIN player ON player.path = user.player WHERE user.path = ?";
    let access = conn.query_row(sql, [user_of(path)], from_row).optional()?;
    access.ok_or_else(|| error::not_found(path))
}

/// Changes the role or the player.
///
/// # Errors
///
/// `NOT_FOUND` for the user or the player, and `LAST_ADMIN`.
pub fn update(
    conn: &Connection,
    changes: &mut Changes,
    path: &str,
    access: &UserAccess,
    fields: &[String],
) -> Result<UserAccess, Error> {
    let user = user_of(path);
    get(conn, path)?;
    let mut new_fields = Vec::new();
    for field in fields {
        let set = match field.as_str() {
            "role" => {
                // There is always a role, so to take it away means the lowest one.
                let role = access
                    .role
                    .and_then(|role| role.as_known())
                    .unwrap_or(grooverr_proto::v1::Role::MEMBER);
                let sql = "UPDATE user SET role = ?1 WHERE path = ?2 AND role IS NOT ?1";
                conn.execute(sql, (row::name(role), user))?
            }
            "player" => {
                if let Some(player) = &access.player {
                    check_player(conn, player)?;
                }
                let sql = "UPDATE user SET player = ?1 WHERE path = ?2 AND player IS NOT ?1";
                conn.execute(sql, (&access.player, user))?
            }
            field => unreachable!("the schema allows no `{field}` in the mask"),
        };
        if set > 0 {
            new_fields.push(field.clone());
        }
    }
    user::check_admin_left(conn, user)?;
    if !new_fields.is_empty() {
        conn.execute(
            "UPDATE user SET access_update_time = ? WHERE path = ?",
            [&time::now(), user],
        )?;
        let user = user::get(conn, user)?;
        changes.update(
            path,
            user.display_name.as_deref().unwrap_or_default(),
            new_fields,
        );
    }
    get(conn, path)
}

fn check_player(conn: &Connection, player: &str) -> Result<(), Error> {
    let found = conn
        .query_row("SELECT 1 FROM player WHERE path = ?", [player], |_| Ok(()))
        .optional()?;
    found.ok_or_else(|| error::not_found(player))
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<UserAccess> {
    Ok(UserAccess {
        path: Some(format!("{}/access", row.get::<_, String>("path")?)),
        user: row.get("path")?,
        update_time: row::time(row, "access_update_time")?.into(),
        role: row::value(row, "role")?,
        player: row.get("found_player")?,
        ..UserAccess::default()
    })
}

fn user_of(path: &str) -> &str {
    path.strip_suffix("/access").unwrap_or(path)
}
