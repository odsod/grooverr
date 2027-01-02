//! What is wrong with the server itself, and not with one resource, such as a pack that is in two series.

use std::path::Path;

use grooverr_proto::v1::{Problem, problem::Reason};
use rusqlite::Connection;

use crate::server::error::{self, Error};

/// Sets the problems with this key, in place of the older ones. An empty list takes them away.
///
/// # Errors
///
/// If the database cannot be written.
pub fn set(conn: &Connection, key: &str, problems: &[Problem]) -> Result<(), Error> {
    if problems.is_empty() {
        conn.execute("DELETE FROM server_problem WHERE key = ?", [key])?;
        return Ok(());
    }
    conn.execute(
        "INSERT INTO server_problem (key, problems) VALUES (?, ?)
            ON CONFLICT (key) DO UPDATE SET problems = excluded.problems WHERE problems <> excluded.problems",
        [key, &to_json(problems)?],
    )?;
    Ok(())
}

/// One with only a reason and a message.
#[must_use]
pub fn new(reason: Reason, message: impl Into<String>) -> Problem {
    Problem {
        reason: Some(reason.into()),
        message: Some(message.into()),
        ..Problem::default()
    }
}

/// `STORAGE_FAILED`: a directory is not as it must be. `what` goes on after its name, such as `cannot be read`.
#[must_use]
pub fn storage_failed(directory: &str, what: &str) -> Problem {
    Problem {
        directory: Some(directory.to_owned()),
        ..new(Reason::STORAGE_FAILED, format!("`{directory}` {what}."))
    }
}

/// `NOT_WRITABLE`: the rights of the files do not let Grooverr write. It names the number of the user who owns the directory, and
/// of the one who runs Grooverr.
#[must_use]
pub fn not_writable(directory: &str, owner: u32, own: u32) -> Problem {
    let fix = if owner == own {
        format!("Its user {own} has no right to write there. Give it that right")
    } else {
        format!(
            "It belongs to the user {owner}, and Grooverr runs as the user {own}. Start Grooverr as the user {owner}"
        )
    };
    let message = format!(
        "Grooverr may only read `{directory}`. {fix}, or mount the directory as read-only if it must not change."
    );
    Problem {
        directory: Some(directory.to_owned()),
        ..new(Reason::NOT_WRITABLE, message)
    }
}

/// The problem if nothing is left where something was before.
///
/// This is the one rule for all folders of the user (ADR-0025): it is not a change, whatever else is there, because a disk
/// that is not mounted looks the same. Whoever gets the problem keeps what the index has.
///
/// `what` is what was looked for, such as `songs`. `before` and `now` say if there were and are any.
#[must_use]
pub fn nothing_left(directory: &Path, what: &str, before: bool, now: bool) -> Option<Problem> {
    let what = format!("has no {what}, but had some before. Is its disk there");
    (before && !now).then(|| storage_failed(&directory.display().to_string(), &what))
}

/// `WRONG_DIRECTORY`: the directory of the packs is probably another one. `what` goes on after its name.
#[must_use]
pub fn wrong_directory(directory: &str, what: &str) -> Problem {
    Problem {
        directory: Some(directory.to_owned()),
        ..new(Reason::WRONG_DIRECTORY, format!("`{directory}` {what}."))
    }
}

/// `SONGS_IGNORED`: the game leaves out songs that are too deep in a pack. `reason` is what DeadSync says.
#[must_use]
pub fn songs_ignored(directory: &str, reason: &str) -> Problem {
    let message = format!(
        "The game leaves out songs in `{directory}`, because they are not directly in the pack. DeadSync says: {reason}. To play them, move them into a pack of their own."
    );
    Problem {
        directory: Some(directory.to_owned()),
        ..new(Reason::SONGS_IGNORED, message)
    }
}

/// `INVALID_FILE`: a file cannot be read, or not all of it.
#[must_use]
pub fn invalid_file(file: &str, what: &str) -> Problem {
    Problem {
        file: Some(file.to_owned()),
        ..new(Reason::INVALID_FILE, format!("`{file}` {what}."))
    }
}

/// `CONFLICT_COPY`: a file sync tool kept two versions of a file. `what` is a sentence about what is in the copy.
#[must_use]
pub fn conflict_copy(file: &Path, what: &str) -> Problem {
    let file = file.display().to_string();
    let message = format!("`{file}` is a conflict copy. {what}");
    Problem {
        file: Some(file),
        ..new(Reason::CONFLICT_COPY, message)
    }
}

/// For a column `problems`, which [`crate::server::row::problems`] reads.
///
/// # Errors
///
/// Never for a problem of ours.
pub fn to_json(problems: &[Problem]) -> Result<String, Error> {
    serde_json::to_string(problems).map_err(|error| error::internal(&error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_library_ac17_the_folder_of_another_user_names_both_users() {
        let message = not_writable("/data", 1000, 1001).message.unwrap();
        let both = "belongs to the user 1000, and Grooverr runs as the user 1001. Start Grooverr as the user 1000";
        assert!(message.contains(both), "{message}");
    }
}
