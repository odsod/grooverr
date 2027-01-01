//! The command that lets a user back in who forgot the password (ADR-0012).

use std::path::Path;

use anyhow::Result;
use rusqlite::TransactionBehavior;

use crate::{
    server::{
        database::{self, Changes},
        secret,
    },
    user::{check_name, write_password},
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
    check_name(&conn, user)?;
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
