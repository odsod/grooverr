//! The command that lets a user back in who forgot the password (ADR-0012).

use std::path::Path;

use anyhow::{Result, bail};
use rusqlite::{Connection, TransactionBehavior};

use crate::{
    server::{
        database::{self, Changes},
        error::Error,
        secret,
    },
    user::write_password,
};

/// 80 random bits: nobody can guess it, and a person can type it on a phone.
const LENGTH: usize = 20;

/// Gives a user a new random password, and ends all their logins. It works while the server runs.
///
/// # Errors
///
/// If there is no such user, or this program cannot use the database. Then the old password stays.
pub async fn reset_password(config_dir: &Path, user: &str) -> Result<String> {
    let mut conn = database::open_beside(config_dir)?;
    let users = names(&conn)?;
    if !users.iter().any(|name| name == user) {
        bail!("there is no user `{user}`. There are: {}", users.join(", "));
    }
    let mut password = secret::random();
    password.truncate(LENGTH);
    let hash = secret::hash_password(password.clone()).await?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // No user did this, so it is not an Activity.
    let mut changes = Changes::default();
    let path = format!("users/{user}");
    write_password(&tx, &mut changes, &path, Some(&hash), None)?;
    tx.commit()?;
    Ok(password)
}

/// The names that people log in with.
fn names(conn: &Connection) -> Result<Vec<String>, Error> {
    let mut names = conn.prepare("SELECT substr(path, 7) FROM user ORDER BY path")?;
    let names = names.query_map([], |row| row.get(0))?;
    Ok(names.collect::<rusqlite::Result<_>>()?)
}
