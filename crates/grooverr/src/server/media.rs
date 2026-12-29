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
use rusqlite::{Connection, OptionalExtension};
use tower_http::services::ServeFile;

use crate::{
    app::App,
    server::{
        access,
        error::{self, Error},
        files::relative_in,
    },
};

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
    let login =
        access::sign_in(&app.db, "Media".to_owned(), request.headers(), Role::MEMBER).await;
    if let Err(error) = login {
        return ConnectError::from(error).into_response();
    }
    let Some((resource, kind)) = path.rsplit_once('/') else {
        return ConnectError::from(error::not_found(&path)).into_response();
    };
    let (resource, kind) = (resource.to_owned(), kind.to_owned());
    let shown = resource.clone();
    let found = app
        .db
        .read(move |conn| file_of(conn, &resource, &kind))
        .await;
    let found = match found {
        Ok(Some(found)) => found,
        Ok(None) => return ConnectError::from(error::not_found(&shown)).into_response(),
        Err(error) => return ConnectError::from(error).into_response(),
    };
    let mut file = ServeFile::new(&found);
    match file.try_call(request).await {
        Ok(response) => response.map(Body::new),
        Err(cause) => {
            ConnectError::from(error::storage_failed(&found, &cause)).into_response()
        }
    }
}

/// The file of a resource path and kind, if the resource has one.
fn file_of(conn: &Connection, resource: &str, kind: &str) -> Result<Option<PathBuf>, Error> {
    let parts = resource.split('/').collect::<Vec<_>>();
    let sql = if parts.len() == 2 && parts[0] == "packs" {
        let column = match kind {
            "banner" => "pack.banner",
            "background" => "pack.background",
            _ => return Ok(None),
        };
        format!(
            "SELECT library.folder, {column} AS file FROM pack
                JOIN library ON library.path = pack.library WHERE pack.path = ?"
        )
    } else if parts.len() == 4 && parts[0] == "packs" && parts[2] == "songs" {
        let column = match kind {
            "audio" => "song.music",
            "banner" => "song.banner",
            "background" => "song.background",
            "cdtitle" => "song.cdtitle",
            "jacket" => "song.jacket",
            _ => return Ok(None),
        };
        format!(
            "SELECT library.folder, {column} AS file FROM song
                JOIN library ON library.path = song.library WHERE song.path = ?"
        )
    } else {
        return Ok(None);
    };
    let found = conn
        .query_row(&sql, [resource], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })
        .optional()?;
    let Some((root, file)) = found else {
        return Ok(None);
    };
    let Some(file) = file else {
        return Ok(None);
    };
    let root = PathBuf::from(root);
    let path = root.join(file);
    if relative_in(&root, &path).is_none_or(|relative| relative.is_empty()) {
        return Ok(None);
    }
    Ok(Some(path))
}
