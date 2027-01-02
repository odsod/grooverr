//! The errors of calls (ADR-0013). There is one function for each `ErrorReason`, and no other code makes an error for a
//! client.
//!
//! A message is enough by itself: it says what is wrong, with the values, and what to do next.

use std::{fmt, io, path::Path, time::Duration};

use buffa::{Enumeration, Message, MessageName};
use connectrpc::{ConnectError, ErrorCode, ErrorDetail};
use grooverr_proto::{
    rpc::{BadRequest, ErrorInfo, RetryInfo, bad_request::FieldViolation},
    v1::{ErrorReason, Problem, Role},
};
use serde::Serialize;

use crate::server::{files::NotWritable, problems, secret};

/// Why a call failed, with all that the client needs to correct it.
#[derive(Debug)]
pub struct Error(Box<Details>);

#[derive(Debug)]
struct Details {
    code: ErrorCode,
    reason: ErrorReason,
    message: String,
    metadata: Vec<(&'static str, String)>,
    mistakes: Vec<Mistake>,
    problem: Option<Problem>,
    retry_after: Option<Duration>,
}

/// One field of a request that is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mistake {
    /// Where it is, such as `requests[4].song`.
    pub field: String,
    /// `UNKNOWN_FIELD` or `INVALID_FIELD`.
    pub reason: ErrorReason,
    /// What is allowed there.
    pub description: String,
    /// The nearest name that is there, for a field that is not.
    pub suggestion: Option<String>,
}

/// What would be deleted too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Children {
    /// How they are called, such as `sessions`.
    pub name: &'static str,
    /// How many there are.
    pub count: usize,
}

/// `UNKNOWN_FIELD` or `INVALID_FIELD`: fields of the request are wrong. It has all of them at once.
#[must_use]
pub fn invalid_fields(mistakes: Vec<Mistake>) -> Error {
    let list = mistakes
        .iter()
        .map(|mistake| match mistake.field.as_str() {
            "" => mistake.description.clone(),
            field => format!("`{field}`: {}", mistake.description),
        })
        .collect::<Vec<_>>()
        .join(" ");
    // An unknown field often explains the others.
    let unknown = mistakes
        .iter()
        .find(|mistake| mistake.reason == ErrorReason::UNKNOWN_FIELD);
    let first = unknown.or(mistakes.first());
    let reason = first.map_or(ErrorReason::INVALID_FIELD, |mistake| mistake.reason);
    let suggestion = first.and_then(|mistake| mistake.suggestion.clone());
    let mut error = Error::new(
        ErrorCode::InvalidArgument,
        reason,
        format!(
            "The request is wrong, and nothing was changed. {list} Correct it and send the call again."
        ),
    );
    error
        .0
        .metadata
        .extend(suggestion.map(|name| ("suggestion", name)));
    error.0.mistakes = mistakes;
    error
}

/// `INVALID_FIELD`, for one field that only the method can check.
#[must_use]
pub fn invalid_field(field: &str, description: &str) -> Error {
    invalid_fields(vec![Mistake {
        field: field.to_owned(),
        reason: ErrorReason::INVALID_FIELD,
        description: description.to_owned(),
        suggestion: None,
    }])
}

/// `INVALID_FILTER`: a `filter` or `order_by` that we do not support. `position` is the character where it is wrong.
#[must_use]
pub fn invalid_filter(
    field: &str,
    position: usize,
    description: &str,
    supported_fields: &[String],
) -> Error {
    let supported_fields = supported_fields.join(", ");
    let mut error = Error::new(
        ErrorCode::InvalidArgument,
        ErrorReason::INVALID_FILTER,
        format!(
            "The `{field}` is wrong at character {position}: {description} It supports: {supported_fields}. The comment \
             of `{field}` in the schema has examples."
        ),
    );
    error.0.metadata = vec![
        ("position", position.to_string()),
        ("supported_fields", supported_fields),
    ];
    error.0.mistakes = vec![Mistake {
        field: field.to_owned(),
        reason: ErrorReason::INVALID_FILTER,
        description: description.to_owned(),
        suggestion: None,
    }];
    error
}

/// `INVALID_PAGE_TOKEN`: it is not from this list, or the filter or order is another one.
#[must_use]
pub fn invalid_page_token() -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        ErrorReason::INVALID_PAGE_TOKEN,
        "The `page_token` is not from this list, or another value of the request is different now. Send the call \
         without it, to start again at the first page."
            .to_owned(),
    )
}

/// `NOT_FOUND`: there is no method with this name. It says the nearest and where the docs are.
#[must_use]
pub fn unknown_method(method: &str, nearest: Option<&str>) -> Error {
    let message = match nearest {
        Some(nearest) => {
            format!("There is no method `{method}`. Did you mean `{nearest}`? See /docs.")
        }
        None => format!("There is no method `{method}`. See /docs."),
    };
    let mut error = Error::new(ErrorCode::NotFound, ErrorReason::NOT_FOUND, message);
    error.0.metadata = vec![("method", method.to_owned())];
    if let Some(nearest) = nearest {
        error.0.metadata.push(("suggestion", nearest.to_owned()));
    }
    error
}

/// `NOT_FOUND`: there is nothing with this path.
#[must_use]
pub fn not_found(path: &str) -> Error {
    let list_method = list_method(path);
    let mut error = Error::new(
        ErrorCode::NotFound,
        ErrorReason::NOT_FOUND,
        format!(
            "Nothing was changed. There is no `{path}`. Find the right path with {list_method}."
        ),
    );
    error.0.metadata = vec![("path", path.to_owned()), ("list_method", list_method)];
    error
}

/// `ALREADY_EXISTS`: there is one with this name.
#[must_use]
pub fn already_exists(path: &str) -> Error {
    let mut error = Error::new(
        ErrorCode::AlreadyExists,
        ErrorReason::ALREADY_EXISTS,
        format!(
            "Nothing was changed. There is a `{path}` already. Use that one, or choose another name."
        ),
    );
    error.0.metadata = vec![("path", path.to_owned())];
    error
}

/// `ETAG_MISMATCH`: somebody else changed it since it was read.
#[must_use]
pub fn etag_mismatch(path: &str) -> Error {
    let mut error = Error::new(
        ErrorCode::Aborted,
        ErrorReason::ETAG_MISMATCH,
        format!(
            "Nothing was changed. Somebody changed `{path}` after you read it. Get it again, make your change in the \
             new one, and send that with its `etag`."
        ),
    );
    error.0.metadata = vec![("path", path.to_owned())];
    error
}

/// `HAS_CHILDREN`: other resources would be deleted too.
#[must_use]
pub fn has_children(path: &str, children: &[Children]) -> Error {
    let children = children.iter().filter(|children| children.count > 0);
    let children = children
        .map(|children| format!("{} {}", children.count, children.name))
        .collect::<Vec<_>>()
        .join(", ");
    let mut error = Error::new(
        ErrorCode::FailedPrecondition,
        ErrorReason::HAS_CHILDREN,
        format!(
            "Nothing was changed. `{path}` has {children}, which would be deleted too. Send `force` if they are meant \
             to go."
        ),
    );
    error.0.metadata = vec![("path", path.to_owned()), ("children", children)];
    error
}

/// `PLAYER_IN_USE`: a user or a link to a site would be left without a player.
#[must_use]
pub fn player_in_use(path: &str) -> Error {
    let mut error = Error::new(
        ErrorCode::FailedPrecondition,
        ErrorReason::PLAYER_IN_USE,
        format!(
            "Nothing was changed. This is the last profile of `{path}`, who has a user or `site_profiles`. Give the user \
             another `player` with UpdateUserAccess, or take the `site_profiles` away with UpdatePlayer, and try again."
        ),
    );
    error.0.metadata = vec![("path", path.to_owned())];
    error
}

/// `LAST_ADMIN`: nobody could manage the server any more.
#[must_use]
pub fn last_admin(path: &str) -> Error {
    Error::new(
        ErrorCode::FailedPrecondition,
        ErrorReason::LAST_ADMIN,
        format!(
            "Nothing was changed. `{path}` is the last Admin who can log in. Make another user Admin first, with a \
             password."
        ),
    )
}

/// `NO_USER`: the server is new.
#[must_use]
pub fn no_user() -> Error {
    Error::new(
        ErrorCode::Unauthenticated,
        ErrorReason::NO_USER,
        "Grooverr has no user yet. Ask the person for a name and a password, and call CreateUser with them, without a \
         login. That user is Admin."
            .to_owned(),
    )
}

/// `NOT_SIGNED_IN`: `why` says what is missing, as a sentence.
#[must_use]
pub fn not_signed_in(why: &str) -> Error {
    Error::new(
        ErrorCode::Unauthenticated,
        ErrorReason::NOT_SIGNED_IN,
        format!(
            "{why} A program sends an API key in the header `Authorization: Bearer <secret_value>`. A person logs in \
             with CreateSession."
        ),
    )
}

/// `WRONG_PASSWORD`: it does not say if the user exists.
#[must_use]
pub fn wrong_password() -> Error {
    Error::new(
        ErrorCode::Unauthenticated,
        ErrorReason::WRONG_PASSWORD,
        "The name or the password is wrong. Ask the person for them again.".to_owned(),
    )
}

/// `ROLE_TOO_LOW`: the caller may not do this.
#[must_use]
pub fn role_too_low(method: &str, required: Role) -> Error {
    let required = required.proto_name();
    let mut error = Error::new(
        ErrorCode::PermissionDenied,
        ErrorReason::ROLE_TOO_LOW,
        format!(
            "Nothing was changed. {method} needs the role `{required}` for this, and the user or the API key has a \
             lower one. Do not try again: tell the person that it needs `{required}`."
        ),
    );
    error.0.metadata = vec![("required_role", required.to_owned())];
    error
}

/// `BLOCKED_BY_PROBLEM`: something that the call needs is broken, such as a disk.
#[must_use]
pub fn blocked_by_problem(problem: Problem) -> Error {
    let message = problem.message.clone().unwrap_or_default();
    let mut error = Error::new(
        ErrorCode::FailedPrecondition,
        ErrorReason::BLOCKED_BY_PROBLEM,
        format!("Nothing was changed. {message}"),
    );
    error.0.problem = Some(problem);
    error
}

/// `READ_ONLY`: the directory is mounted so that nobody can write in it.
#[must_use]
pub fn read_only(directory: &Path) -> Error {
    let directory = directory.display().to_string();
    let mut error = Error::new(
        ErrorCode::FailedPrecondition,
        ErrorReason::READ_ONLY,
        format!(
            "Nothing was changed. `{directory}` is read-only, so Grooverr only looks at it. That is no fault."
        ),
    );
    error.0.metadata = vec![("directory", directory)];
    error
}

/// `READ_ONLY`, or `BLOCKED_BY_PROBLEM` if it must be corrected.
impl From<NotWritable> for Error {
    fn from(why: NotWritable) -> Self {
        match why {
            NotWritable::ReadOnly(directory) => read_only(&directory),
            NotWritable::Fault(problem) => blocked_by_problem(*problem),
        }
    }
}

/// `BLOCKED_BY_PROBLEM`, because a file in `folder` could not be read or written.
#[must_use]
pub fn storage_failed(folder: &Path, cause: &io::Error) -> Error {
    let folder = folder.display().to_string();
    let what = format!("cannot be used: {cause}");
    blocked_by_problem(problems::storage_failed(&folder, &what))
}

/// `FILE_CHANGED`: a file that Grooverr corrected changed again.
#[must_use]
pub fn file_changed(file: &Path) -> Error {
    let file = file.display().to_string();
    let mut error = Error::new(
        ErrorCode::FailedPrecondition,
        ErrorReason::FILE_CHANGED,
        format!(
            "Nothing was changed. `{file}` is not the original and not the corrected file. Send `force` to put the \
             original back: the change of the person is lost."
        ),
    );
    error.0.metadata = vec![("file", file)];
    error
}

/// `BUSY`: the same call can work after some time.
#[must_use]
pub fn busy(retry_after: Duration) -> Error {
    let mut error = Error::new(
        ErrorCode::Unavailable,
        ErrorReason::BUSY,
        format!(
            "Nothing was changed. The server is busy. Send the same call again after {} s.",
            retry_after.as_secs()
        ),
    );
    error.0.retry_after = Some(retry_after);
    error
}

/// `INTERNAL`: a fault of ours. The cause goes to the log, with the same `request_id` as in the error.
#[must_use]
pub fn internal(cause: &dyn fmt::Display) -> Error {
    let request_id = &secret::random()[..12];
    tracing::error!(request_id, %cause, "a call failed");
    let mut error = Error::new(
        ErrorCode::Internal,
        ErrorReason::INTERNAL,
        format!(
            "Grooverr has a fault. Try once more. If it fails again, tell the person to look for `{request_id}` in the \
             log of the server."
        ),
    );
    error.0.metadata = vec![("request_id", request_id.to_owned())];
    error
}

/// Adds the page of the method to a field error.
#[must_use]
pub fn add_page(mut error: ConnectError, method: &str) -> ConnectError {
    let field = error
        .details
        .iter()
        .any(|d| d.type_url == "google.rpc.BadRequest");
    if field
        && let Some(message) = &mut error.message
        && !message.contains(" See /docs/")
    {
        message.push_str(" See /docs/");
        message.push_str(method);
        message.push('.');
    }
    error
}

impl Error {
    fn new(code: ErrorCode, reason: ErrorReason, message: String) -> Self {
        Self(Box::new(Details {
            code,
            reason,
            message,
            metadata: Vec::new(),
            mistakes: Vec::new(),
            problem: None,
            retry_after: None,
        }))
    }

    /// Why the call failed.
    #[must_use]
    pub fn reason(&self) -> ErrorReason {
        self.0.reason
    }
}

impl Error {
    /// The path that is not there, if that is why the call failed.
    #[must_use]
    pub fn missing_path(&self) -> Option<&str> {
        let is_missing = self.0.reason == ErrorReason::NOT_FOUND;
        let (_, path) = self.0.metadata.iter().find(|(key, _)| *key == "path")?;
        is_missing.then_some(path)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.message)
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        internal(&error)
    }
}

impl From<Error> for ConnectError {
    fn from(error: Error) -> Self {
        let details = *error.0;
        let metadata = details.metadata.into_iter();
        let info = ErrorInfo {
            reason: details.reason.proto_name().to_owned(),
            domain: "grooverr.dance".to_owned(),
            metadata: metadata
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
            ..ErrorInfo::default()
        };
        let mut connect =
            ConnectError::new(details.code, details.message).with_detail(detail(&info));
        if !details.mistakes.is_empty() {
            let violations = details.mistakes.into_iter().map(|mistake| FieldViolation {
                field: mistake.field,
                description: mistake.description,
                ..FieldViolation::default()
            });
            connect = connect.with_detail(detail(&BadRequest {
                field_violations: violations.collect(),
                ..BadRequest::default()
            }));
        }
        if let Some(problem) = &details.problem {
            connect = connect.with_detail(detail(problem));
        }
        if let Some(retry_after) = details.retry_after {
            connect = connect.with_detail(detail(&RetryInfo {
                retry_delay: buffa_types::google::protobuf::Duration::from(retry_after).into(),
                ..RetryInfo::default()
            }));
        }
        connect
    }
}

/// With `debug`, so that somebody with only `curl` can read it.
fn detail<M: Message + MessageName + Serialize>(message: &M) -> ErrorDetail {
    let mut detail = ErrorDetail::from_message(M::FULL_NAME, message);
    detail.debug = serde_json::to_value(message).ok();
    detail
}

/// The method that lists what `path` is one of: `ListApiKeys` for `users/alice/api-keys/laptop-3f2a91`.
#[must_use]
pub fn list_method(path: &str) -> String {
    let segments = path.split('/').collect::<Vec<_>>();
    // A path ends with an ID. If not, it is a singleton, such as `users/alice/access`, and its parent can be listed.
    let collection = (segments.len() / 2 * 2).checked_sub(2);
    let collection = collection.map_or("", |place| segments[place]);
    let words = collection.split('-').map(|word| {
        let (first, rest) = word.split_at(word.len().min(1));
        first.to_uppercase() + rest
    });
    format!("List{}", words.collect::<String>())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use grooverr_proto::v1::problem::Reason;

    use super::*;

    #[test]
    fn every_error_has_its_parts() {
        let mistake = Mistake {
            field: "nam".to_owned(),
            reason: ErrorReason::UNKNOWN_FIELD,
            description: "There is no such field.".to_owned(),
            suggestion: Some("name".to_owned()),
        };
        let problem = Problem {
            reason: Some(Reason::UNEXPECTED.into()),
            message: Some("The disk is full.".to_owned()),
            ..Problem::default()
        };
        // Each with the metadata that the comments of `ErrorReason` promise.
        let errors = [
            (invalid_fields(vec![mistake]), vec!["suggestion"]),
            (invalid_field("name", "It is missing."), vec![]),
            (
                invalid_filter("filter", 3, "Wrong.", &["name".to_owned()]),
                vec!["position", "supported_fields"],
            ),
            (invalid_page_token(), vec![]),
            (not_found("packs/a-1"), vec!["path", "list_method"]),
            (already_exists("users/alice"), vec!["path"]),
            (etag_mismatch("playlists/a-1"), vec!["path"]),
            (
                has_children(
                    "users/alice",
                    &[Children {
                        name: "sessions",
                        count: 2,
                    }],
                ),
                vec!["children"],
            ),
            (last_admin("users/alice"), vec![]),
            (no_user(), vec![]),
            (not_signed_in("The call has no login."), vec![]),
            (wrong_password(), vec![]),
            (
                role_too_low("DeletePack", Role::ADMIN),
                vec!["required_role"],
            ),
            (blocked_by_problem(problem), vec![]),
            (player_in_use("players/ann"), vec!["path"]),
            (read_only(Path::new("/packs")), vec!["directory"]),
            (file_changed(Path::new("/packs/a/song.sm")), vec!["file"]),
            (busy(Duration::from_secs(5)), vec![]),
            (internal(&"on purpose"), vec!["request_id"]),
        ];
        let mut reasons = BTreeSet::new();
        for (error, metadata) in errors {
            let reason = error.reason();
            reasons.insert(reason.proto_name());
            let connect = ConnectError::from(error);
            let info = connect.details[0].debug.as_ref().unwrap();
            assert_eq!(
                (&info["reason"], &info["domain"]),
                (&reason.proto_name().into(), &"grooverr.dance".into())
            );
            for key in metadata {
                assert!(info["metadata"][key].is_string(), "{key}: {info}");
            }
            let other = connect
                .details
                .get(1)
                .map(|detail| detail.type_url.as_str());
            let expected = match reason {
                ErrorReason::UNKNOWN_FIELD
                | ErrorReason::INVALID_FIELD
                | ErrorReason::INVALID_FILTER => Some("google.rpc.BadRequest"),
                ErrorReason::BLOCKED_BY_PROBLEM => Some("grooverr.v1.Problem"),
                ErrorReason::BUSY => Some("google.rpc.RetryInfo"),
                _ => None,
            };
            assert_eq!(other, expected);
        }
        let all = ErrorReason::values()
            .iter()
            .skip(1)
            .map(Enumeration::proto_name);
        assert_eq!(reasons, all.collect());
    }

    #[test]
    fn a_path_names_its_list_method() {
        for (path, method) in [
            ("packs/a-1", "ListPacks"),
            ("packs/a-1/songs/b-2", "ListSongs"),
            ("users/alice/api-keys/laptop-3f2a91", "ListApiKeys"),
            ("users/alice/access", "ListUsers"),
            ("series/a-1", "ListSeries"),
        ] {
            assert_eq!(list_method(path), method);
        }
    }
}
