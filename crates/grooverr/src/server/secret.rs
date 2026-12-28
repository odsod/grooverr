//! Passwords, and the secrets of sessions and API keys. The database has only their hashes.

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use grooverr_core::id::sha256;
use rustix::rand::{GetRandomFlags, getrandom};
use tokio::sync::Semaphore;

use crate::server::error::{self, Error};

/// 32 random bytes, as text.
///
/// # Panics
///
/// If the system has no random numbers, because nothing would be secret then.
#[must_use]
pub fn random() -> String {
    let mut bytes = [0; 32];
    let filled = getrandom(&mut bytes, GetRandomFlags::empty())
        .expect("Linux has random numbers after it started");
    assert_eq!(filled, bytes.len(), "Linux gives up to 256 bytes at once");
    sha256(&bytes)
}

/// The hash of a random secret. It needs no salt, because nobody can guess the secret.
#[must_use]
pub fn hash(secret: &str) -> String {
    sha256(secret.as_bytes())
}

/// Each hash takes 19 MB and a core on purpose. So only a few at the same time, or many wrong logins would stop the server.
static HASHES: Semaphore = Semaphore::const_new(2);

/// The hash of a password.
///
/// # Errors
///
/// If the library cannot make a hash, which is a fault of ours.
pub async fn hash_password(password: String) -> Result<String, Error> {
    slowly(move || {
        let hash = Argon2::default().hash_password(password.as_bytes());
        Ok(hash.map_err(|error| error::internal(&error))?.to_string())
    })
    .await
}

/// If this is the password. Without a hash it takes as long, so that nobody can see which users exist.
///
/// # Errors
///
/// If the hash in the database cannot be read.
pub async fn is_password(password: String, hash: Option<String>) -> Result<bool, Error> {
    let Some(hash) = hash else {
        hash_password(password).await?;
        return Ok(false);
    };
    slowly(move || {
        let hash = PasswordHash::new(&hash).map_err(|error| error::internal(&error))?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok())
    })
    .await
}

async fn slowly<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    let _permit = HASHES
        .acquire()
        .await
        .expect("the semaphore is never closed");
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(|error| error::internal(&error))?
}
