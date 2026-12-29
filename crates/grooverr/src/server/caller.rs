//! Who calls.

use connectrpc::RequestContext;
use grooverr_proto::v1::Role;

use crate::server::error::{self, Error};

/// Who calls, and with which method. Only the step before all methods makes one, so nobody can write to the database without
/// that check (ADR-0012).
#[derive(Debug, Clone)]
pub struct Caller {
    who: Who,
    method: String,
}

#[derive(Debug, Clone)]
enum Who {
    /// Work in the background.
    Server,
    /// Somebody without a login: for `CreateSession`, and the first `CreateUser`.
    Nobody,
    User(SignedIn),
}

/// A user with a login.
#[derive(Debug, Clone)]
pub struct SignedIn {
    /// The path of the user.
    pub user: String,
    /// The role for this call. With an API key, that of the key if it is lower.
    pub role: Role,
    /// The path of the player of the user, if the profile is there.
    pub player: Option<String>,
    /// How the user is signed in. `None` during the call that makes the login.
    pub login: Option<Login>,
}

/// How a user is signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    /// In a browser, with the path of the session.
    Session(String),
    /// A program, with the path of the API key.
    ApiKey(String),
}

impl Caller {
    pub(in crate::server) fn user(method: String, user: SignedIn) -> Self {
        Self {
            who: Who::User(user),
            method,
        }
    }

    pub(in crate::server) fn nobody(method: String) -> Self {
        Self {
            who: Who::Nobody,
            method,
        }
    }

    /// For work in the background. What it writes is not an Activity.
    #[must_use]
    pub fn server() -> Self {
        Self {
            who: Who::Server,
            method: String::new(),
        }
    }

    /// The caller of this call.
    ///
    /// # Panics
    ///
    /// If the step before all methods did not run, which is a fault of ours.
    #[must_use]
    pub fn of(context: &RequestContext) -> &Self {
        let caller = context.extensions().get();
        caller.expect("the step before all methods adds the caller")
    }

    /// The same call, after the password of the user was checked, or the first user was made.
    ///
    /// # Panics
    ///
    /// If the call has a user already: nobody can become somebody else.
    #[must_use]
    pub fn signed_in_as(&self, user: &str) -> Self {
        assert!(
            matches!(self.who, Who::Nobody),
            "only somebody without a login can sign in"
        );
        let user = SignedIn {
            user: user.to_owned(),
            // The role was checked before, so the lowest one is enough.
            role: Role::MEMBER,
            player: None,
            login: None,
        };
        Self::user(self.method.clone(), user)
    }

    /// The user, or `None` for somebody without a login and for the server.
    #[must_use]
    pub fn signed_in(&self) -> Option<&SignedIn> {
        match &self.who {
            Who::User(user) => Some(user),
            Who::Nobody | Who::Server => None,
        }
    }

    /// The path of the session of this call, if it comes from a browser.
    #[must_use]
    pub fn session(&self) -> Option<&str> {
        match self.signed_in()?.login.as_ref()? {
            Login::Session(path) => Some(path),
            Login::ApiKey(_) => None,
        }
    }

    /// The path of the API key of this call, if a program sent it.
    #[must_use]
    pub fn api_key(&self) -> Option<&str> {
        match self.signed_in()?.login.as_ref()? {
            Login::ApiKey(path) => Some(path),
            Login::Session(_) => None,
        }
    }

    /// The real path for one with `me` or `current`, such as `users/me/sessions/current`. Any other stays as it is.
    ///
    /// # Errors
    ///
    /// `NOT_FOUND` if the caller has no such thing: a user without a player has no `players/me`.
    pub fn resolve(&self, path: &str) -> Result<String, Error> {
        let missing = || error::not_found(path);
        let user = self.signed_in();
        let path = if let Some(rest) = after(path, "users/me") {
            user.ok_or_else(missing)?.user.clone() + rest
        } else if let Some(rest) = after(path, "players/me") {
            user.and_then(|user| user.player.clone())
                .ok_or_else(missing)?
                + rest
        } else {
            path.to_owned()
        };
        let Some(collection) = path.strip_suffix("/current") else {
            return Ok(path);
        };
        let current = [self.session(), self.api_key()].into_iter().flatten();
        let mut current = current.filter(|login| {
            login
                .rsplit_once('/')
                .is_some_and(|(parent, _)| parent == collection)
        });
        current.next().map(ToOwned::to_owned).ok_or_else(missing)
    }

    /// The name of the method, such as `DeletePack`.
    #[must_use]
    pub fn method(&self) -> &str {
        &self.method
    }
}

/// What follows `parent` in a path below it.
fn after<'a>(path: &'a str, parent: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(parent)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn me_and_current_become_real_paths() {
        let caller = Caller::user(
            "GetUser".to_owned(),
            SignedIn {
                user: "users/alice".to_owned(),
                role: Role::MEMBER,
                player: None,
                login: Some(Login::Session("users/alice/sessions/3".to_owned())),
            },
        );
        for (path, expected) in [
            ("users/me", Some("users/alice")),
            ("users/me/access", Some("users/alice/access")),
            ("users/me/sessions/current", Some("users/alice/sessions/3")),
            ("users/me/api-keys/current", None),
            ("users/bob/sessions/current", None),
            ("users/melissa", Some("users/melissa")),
            ("players/me", None),
            ("packs/a-1", Some("packs/a-1")),
        ] {
            assert_eq!(caller.resolve(path).ok().as_deref(), expected, "{path}");
        }
    }
}
