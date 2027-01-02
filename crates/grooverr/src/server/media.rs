//! The addresses and files of resources that are not calls, such as images and music.

use std::path::PathBuf;

use axum::{
    Router,
    body::Body,
    extract::{Path, Request, State},
    response::{IntoResponse, Response},
    routing::get,
};
use connectrpc::ConnectError;
use grooverr_proto::v1::Role;
use rusqlite::{Connection, OptionalExtension, Params};
use tower_http::services::ServeFile;

use crate::{
    app::App,
    server::{
        access,
        error::{self, Error},
        files::relative_in,
    },
};

/// Where a file of a resource is.
#[derive(Debug)]
pub struct MediaFile {
    /// It must be in this directory, such as that of the song folder.
    pub root: PathBuf,
    /// Its path in it.
    pub file: String,
}

/// Finds a file of a resource with SQL that gives the directory, and its path in it. Nothing if the resource does not have that file.
///
/// # Errors
///
/// If the database cannot be read.
pub fn find(conn: &Connection, sql: &str, values: impl Params) -> Result<Option<MediaFile>, Error> {
    let found = conn.query_row(sql, values, |row| {
        let root = row.get::<_, String>(0)?.into();
        let file = row.get::<_, Option<String>>(1)?;
        Ok(file.map(|file| MediaFile { root, file }))
    });
    Ok(found.optional()?.flatten())
}

/// The address of a file of a resource, such as `/media/packs/a-1/banner`.
#[must_use]
pub fn url(path: &str, kind: &str) -> String {
    format!("/media/{path}/{kind}")
}

/// Serves the files of packs and songs. It has the same login check as a call.
pub fn router(app: &App) -> Router {
    Router::new()
        .route("/media/{*path}", get(serve))
        .with_state(app.clone())
}

async fn serve(State(app): State<App>, Path(path): Path<String>, request: Request) -> Response {
    let login = access::sign_in(&app.db, "Media".to_owned(), request.headers(), Role::MEMBER).await;
    if let Err(error) = login {
        return ConnectError::from(error).into_response();
    }
    let Some((resource, kind)) = path.rsplit_once('/') else {
        return ConnectError::from(error::not_found(&path)).into_response();
    };
    let found = match app.media_file(resource, kind).await {
        Ok(found) => found,
        Err(error) => return ConnectError::from(error).into_response(),
    };
    // A simfile from the web can name any file of the server.
    let file = found.root.join(&found.file);
    if relative_in(&found.root, &file).is_none_or(|relative| relative.is_empty()) {
        return ConnectError::from(error::not_found(resource)).into_response();
    }
    match ServeFile::new(&file).try_call(request).await {
        Ok(response) => response.map(Body::new),
        Err(cause) => ConnectError::from(error::storage_failed(&file, &cause)).into_response(),
    }
}
