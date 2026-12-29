//! `DownloadService`: the queue of packs and songs on their way into a library.

pub(crate) mod unpack;
pub(crate) mod worker;

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use axum::{
    Json,
    body::Body,
    http::{HeaderMap, header},
};
use buffa_types::google::protobuf::Empty;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use futures_util::StreamExt;
use grooverr_proto::v1::{
    CreateDownloadRequest, DeleteDownloadRequest, Download, DownloadService, GetDownloadRequest,
    ListDownloadsRequest, ListDownloadsResponse, Problem, RetryDownloadRequest, Role,
    download::{Content, State, Type},
    problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};

use crate::{
    app::App,
    library,
    server::{
        access,
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Table},
        page::{self, Page},
        problems, row, secret, time,
    },
};

const PACKS: &str = "COALESCE((SELECT json_group_array(pack.path ORDER BY pack.path)
    FROM download_pack JOIN pack ON pack.folder_name = download_pack.pack_folder COLLATE NOCASE
    WHERE download_pack.download = download.id), '[]')";
const PACK_COUNT: &str = "(SELECT count(*) FROM download_pack
    JOIN pack ON pack.folder_name = download_pack.pack_folder COLLATE NOCASE
    WHERE download_pack.download = download.id)";
const SONG: &str = "(SELECT song.path FROM song JOIN pack ON pack.id = song.pack
    WHERE download.song_folder IS NOT NULL
        AND song.folder_name = download.song_folder COLLATE NOCASE
        AND song.pack_folder = download.pack_folder COLLATE NOCASE LIMIT 1)";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "download.display_name",
            kind: Kind::Text,
        },
        Field {
            name: "url",
            sql: "download.url",
            kind: Kind::Text,
        },
        Field {
            name: "file_name",
            sql: "download.file_name",
            kind: Kind::Text,
        },
        Field {
            name: "type",
            sql: "download.type",
            kind: Kind::Name(filter::names::<Type>),
        },
        Field {
            name: "state",
            sql: "download.state",
            kind: Kind::Name(filter::names::<State>),
        },
        Field {
            name: "create_time",
            sql: "download.create_time",
            kind: Kind::Time,
        },
        Field {
            name: "release",
            sql: "download.release",
            kind: Kind::Path(None),
        },
        Field {
            name: "user",
            sql: "download.user",
            kind: Kind::Path(Some(("user", "path"))),
        },
        Field {
            name: "song",
            sql: SONG,
            kind: Kind::Path(Some(("song", "path"))),
        },
        Field {
            name: "packs",
            sql: PACKS,
            kind: Kind::Texts,
        },
        Field {
            name: "packs.size()",
            sql: PACK_COUNT,
            kind: Kind::Number,
        },
    ],
    functions: &[],
    lists: &[],
};

/// A problem for a link whose site does not answer or does not give the file.
pub(crate) fn site_down(message: impl Into<String>) -> Problem {
    Problem {
        reason: Some(Reason::SITE_DOWN.into()),
        message: Some(message.into()),
        ..Problem::default()
    }
}

/// A problem for a fault of ours.
pub(crate) fn unexpected(message: impl Into<String>) -> Problem {
    Problem {
        reason: Some(Reason::UNEXPECTED.into()),
        message: Some(message.into()),
        ..Problem::default()
    }
}

/// The archive could not be opened or is not safe.
pub(crate) fn archive_refused(message: impl Into<String>) -> Problem {
    Problem {
        reason: Some(Reason::ARCHIVE_REFUSED.into()),
        message: Some(message.into()),
        ..Problem::default()
    }
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl DownloadService for App {
    async fn get_download(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetDownloadRequest>,
    ) -> ServiceResult<Download> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_downloads(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListDownloadsRequest>,
    ) -> ServiceResult<ListDownloadsResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, &page);
        Response::ok(self.db.read(read).await?)
    }

    async fn create_download(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateDownloadRequest>,
    ) -> ServiceResult<Download> {
        let request = request.to_owned_message();
        let download = request.download.into_option().expect("required");
        let content = download.content.expect("required");
        let (url, display_name) = match content {
            Content::Url(url) => {
                let name = display_name_of_url(&url);
                (url, name)
            }
            Content::Release(_) | Content::FileName(_) => return Err(error::not_built()),
        };
        ensure_initial_refresh(self).await?;
        let caller = Caller::of(&ctx).clone();
        let user = caller.signed_in().map(|user| user.user.clone());
        let created = self.db.write(&caller, move |tx, changes| {
            let existing = "SELECT path FROM download WHERE type = ? AND url = ? AND
                state IN ('PENDING', 'DOWNLOADING', 'IMPORTING') ORDER BY id LIMIT 1";
            let existing = tx
                .query_row(existing, params![row::name(Type::Link), &url], |row| {
                    row.get::<_, String>(0)
                })
                .optional()?;
            if let Some(path) = existing {
                return Ok((get(tx, &path)?, false));
            }
            if first_writable(tx)?.is_none() {
                return Err(error::blocked_by_problem(no_writable_problem(tx)?));
            }
            let download = Download {
                display_name: Some(display_name.clone()),
                r#type: Some(Type::Link.into()),
                state: Some(State::PENDING.into()),
                content: Some(Content::Url(url)),
                user,
                downloaded_bytes: Some(0),
                ..Download::default()
            };
            let id = insert(tx, &download)?;
            let path = format!("downloads/{id}");
            changes.create(&path, &display_name);
            get(tx, &path).map(|download| (download, true))
        });
        let (download, created) = created.await?;
        if created {
            self.signals.downloads.wake();
        }
        Response::ok(download)
    }

    async fn retry_download(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RetryDownloadRequest>,
    ) -> ServiceResult<Download> {
        let path = request.to_owned_message().path.expect("required");
        let caller = Caller::of(&ctx).clone();
        let (download, changed) = self
            .db
            .write(&caller, {
                let path = path.clone();
                move |tx, changes| {
                    let found = tx
                        .query_row(
                            "SELECT id, display_name FROM download WHERE path = ?",
                            [&path],
                            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?)),
                        )
                        .optional()?;
                    let Some((id, display_name)) = found else {
                        return Err(error::not_found(&path));
                    };
                    let changed = tx.execute(
                        "UPDATE download SET state = ?, problems = '[]', update_time = ?,
                        downloaded_bytes = CASE WHEN type = ? THEN 0 ELSE NULL END
                    WHERE id = ? AND state = ?",
                        params![
                            row::name(State::PENDING),
                            time::now(),
                            row::name(Type::Link),
                            id,
                            row::name(State::FAILED)
                        ],
                    )? > 0;
                    if changed {
                        changes.update(
                            &path,
                            display_name.as_deref().unwrap_or_default(),
                            vec![
                                "state".to_owned(),
                                "problems".to_owned(),
                                "downloaded_bytes".to_owned(),
                            ],
                        );
                    }
                    get(tx, &path).map(|download| (download, changed))
                }
            })
            .await?;
        if changed {
            self.signals.downloads.wake();
        }
        Response::ok(download)
    }

    async fn delete_download(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteDownloadRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        let caller = Caller::of(&ctx).clone();
        self.db
            .write(&caller, {
                let path = path.clone();
                move |tx, changes| {
                    let display_name = tx
                        .query_row(
                            "SELECT display_name FROM download WHERE path = ?",
                            [&path],
                            |row| row.get::<_, Option<String>>(0),
                        )
                        .optional()?
                        .ok_or_else(|| error::not_found(&path))?;
                    tx.execute("DELETE FROM download WHERE path = ?", [&path])?;
                    changes.delete(&path, display_name.as_deref().unwrap_or_default());
                    Ok(())
                }
            })
            .await?;
        self.signals.downloads.wake();
        Response::ok(Empty::default())
    }
}

impl App {
    /// Empties the hidden folders at start, except uploads that wait. See [`worker::startup`].
    pub(crate) async fn start_downloads(&self) -> Result<(), Error> {
        worker::startup(self).await
    }

    /// Handles `POST /uploads/{file_name}`. See [`upload_route`].
    pub(crate) async fn upload_file(
        &self,
        headers: &HeaderMap,
        file_name: String,
        body: Body,
    ) -> Result<Json<Download>, ConnectError> {
        upload_route(self, headers, file_name, body).await
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Download> {
    let content = if let Some(release) = row.get::<_, Option<String>>("release")? {
        Some(Content::Release(release))
    } else if let Some(url) = row.get::<_, Option<String>>("url")? {
        Some(Content::Url(url))
    } else {
        row.get::<_, Option<String>>("file_name")?
            .map(Content::FileName)
    };
    Ok(Download {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        r#type: row::value(row, "type")?,
        state: row::value(row, "state")?,
        problems: row::problems(row)?,
        content,
        user: row.get("user")?,
        downloaded_bytes: row.get("downloaded_bytes")?,
        size_bytes: row.get("size_bytes")?,
        packs: row::json::<Vec<String>>(row, "packs")?.unwrap_or_default(),
        song: row.get("song")?,
        ..Download::default()
    })
}

fn select() -> String {
    format!("SELECT download.*, {PACKS} AS packs, {SONG} AS song FROM download")
}

/// Reads one download.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn get(conn: &Connection, path: &str) -> Result<Download, Error> {
    let sql = format!("{} WHERE download.path = ?", select());
    let download = conn.query_row(&sql, [path], from_row).optional()?;
    download.ok_or_else(|| error::not_found(path))
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    page: &Page,
) -> Result<ListDownloadsResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let sql = format!("SELECT count(*) FROM download WHERE {}", condition.sql);
    let total = conn.query_row(&sql, params_from_iter(&condition.values), |row| row.get(0))?;
    let sql = format!(
        "{} WHERE {} ORDER BY download.id DESC LIMIT {} OFFSET {}",
        select(),
        condition.sql,
        page.size,
        page.offset
    );
    let mut downloads = conn.prepare(&sql)?;
    let downloads = downloads.query_map(params_from_iter(&condition.values), from_row)?;
    let results = downloads.collect::<Result<_, _>>()?;
    Ok(ListDownloadsResponse {
        results,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListDownloadsResponse::default()
    })
}

/// Saves a new download row and gives its ID.
///
/// # Errors
///
/// If the database cannot be written.
pub(crate) fn insert(conn: &Connection, download: &Download) -> Result<i64, Error> {
    let (kind, release, url, file_name) = match download
        .content
        .as_ref()
        .expect("a download has its content")
    {
        Content::Release(release) => (Type::Release, Some(release.as_str()), None, None),
        Content::Url(url) => (Type::Link, None, Some(url.as_str()), None),
        Content::FileName(file_name) => (Type::Upload, None, None, Some(file_name.as_str())),
    };
    let now = time::now();
    conn.execute(
        "INSERT INTO download (display_name, type, state, problems, release, url, file_name, user,
            downloaded_bytes, size_bytes, create_time, update_time)
        VALUES (?, ?, ?, '[]', ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            download.display_name.as_deref(),
            row::name(kind),
            row::name(State::PENDING),
            release,
            url,
            file_name,
            download.user.as_deref(),
            download.downloaded_bytes,
            download.size_bytes,
            &now,
            &now,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Changes its state if it still has the old one.
///
/// # Errors
///
/// If the database cannot be written.
pub(crate) fn update_state(
    conn: &Connection,
    id: i64,
    from: State,
    to: State,
    problems: &[Problem],
) -> Result<bool, Error> {
    let problems = problems::to_json(problems)?;
    let changed = conn.execute(
        "UPDATE download SET state = ?, problems = ?, update_time = ? WHERE id = ? AND state = ?",
        params![row::name(to), problems, time::now(), id, row::name(from)],
    )? > 0;
    Ok(changed)
}

/// The first library that can be written, in the order that they were added.
///
/// # Errors
///
/// If the database cannot be read.
pub(crate) fn first_writable(conn: &Connection) -> Result<Option<(String, String)>, Error> {
    let sql = "SELECT library.path, library.folder FROM library
        JOIN library_state ON library_state.library = library.path
        WHERE library_state.writable = 1 ORDER BY library.create_time, library.path";
    let mut libraries = conn.prepare(sql)?;
    let rows = libraries.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    for row in rows {
        let (path, folder) = row?;
        if rustix::fs::access(Path::new(&folder), rustix::fs::Access::WRITE_OK).is_ok() {
            return Ok(Some((path, folder)));
        }
    }
    Ok(None)
}

/// Why no library can take a download now.
///
/// # Errors
///
/// If the database cannot be read.
pub(crate) fn no_writable_problem(conn: &Connection) -> Result<Problem, Error> {
    let folder = conn
        .query_row(
            "SELECT folder FROM library ORDER BY create_time, path LIMIT 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let problem = match folder {
        Some(folder) => problems::storage_failed(
            &folder,
            "cannot be written, and there is no other library that can be written",
        ),
        None => problems::storage_failed(
            "libraries",
            "are empty: add a library folder that can be written",
        ),
    };
    Ok(problem)
}

/// Reads the libraries once before a download names a folder or a pack.
///
/// # Errors
///
/// If the library cannot be read, or the database cannot be written.
pub(crate) async fn ensure_initial_refresh(app: &App) -> Result<(), Error> {
    let unread = app
        .db
        .read(|conn| {
            let sql = "SELECT EXISTS (SELECT 1 FROM library
                LEFT JOIN library_state ON library_state.library = library.path
                WHERE library_state.refresh_time IS NULL)";
            Ok(conn.query_row(sql, [], |row| row.get::<_, bool>(0))?)
        })
        .await?;
    if unread && !app.signals.stop.is_cancelled() {
        library::refresh::run(app).await?;
    }
    Ok(())
}

/// POST `/uploads/{file_name}`: who may upload, and how large.
///
/// # Errors
///
/// What the login check, the size check and [`upload`] give.
pub(crate) async fn upload_route(
    app: &App,
    headers: &HeaderMap,
    file_name: String,
    body: Body,
) -> Result<Json<Download>, ConnectError> {
    let caller =
        access::sign_in(&app.db, "CreateDownload".to_owned(), headers, Role::EDITOR).await?;
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    if declared.is_some_and(|size| size > unpack::MAX_ARCHIVE_BYTES) {
        return Err(upload_too_large().into());
    }
    Ok(Json(upload(app, caller, file_name, body).await?))
}

/// Saves an uploaded archive and puts it in the queue.
///
/// # Errors
///
/// `INVALID_FIELD` for a bad name or the cap, `BLOCKED_BY_PROBLEM` without a writable library, or
/// `INTERNAL`.
pub(crate) async fn upload(
    app: &App,
    caller: Caller,
    file_name: String,
    body: Body,
) -> Result<Download, Error> {
    let file_name = check_upload_name(&file_name)?;
    ensure_initial_refresh(app).await?;
    let writable = app
        .db
        .read(|conn| {
            if let Some(writable) = first_writable(conn)? {
                return Ok(Some(writable));
            }
            Ok(None)
        })
        .await?;
    let Some((_, folder)) = writable else {
        let problem = app.db.read(no_writable_problem).await?;
        return Err(error::blocked_by_problem(problem));
    };
    let library_root = PathBuf::from(&folder);
    let uploads = library_root.join("._grooverr").join("uploads");
    let token = secret::random();
    let temp = uploads.join(format!("incoming-{}", &token[..16]));
    {
        let files = app.files.lock().await;
        files
            .create_dir(&uploads)
            .map_err(|cause| error::storage_failed(&library_root, &cause))?;
        fs::File::create(&temp).map_err(|cause| error::storage_failed(&library_root, &cause))?
    };
    let size = match save_body(body, temp.clone(), unpack::MAX_ARCHIVE_BYTES).await {
        Ok(size) => size,
        Err(SaveError::TooLarge) => {
            forget_file(&temp);
            return Err(upload_too_large());
        }
        Err(SaveError::Input(why)) => {
            forget_file(&temp);
            return Err(error::invalid_field("file_name", &why));
        }
        Err(SaveError::Storage(cause)) => {
            forget_file(&temp);
            return Err(error::storage_failed(&library_root, &cause));
        }
    };
    let user = caller.signed_in().map(|user| user.user.clone());
    let display_name = file_name.clone();
    let source_size = i64::try_from(size).map_err(|error| error::internal(&error))?;
    let files = app.files.lock().await;
    let saved = app
        .db
        .write(&caller, {
            let temp = temp.clone();
            let uploads = uploads.clone();
            let files = files.clone();
            move |tx, changes| {
                let download = Download {
                    display_name: Some(display_name.clone()),
                    r#type: Some(Type::Upload.into()),
                    state: Some(State::PENDING.into()),
                    content: Some(Content::FileName(display_name.clone())),
                    user: user.clone(),
                    size_bytes: Some(source_size),
                    ..Download::default()
                };
                let id = insert(tx, &download)?;
                let source = uploads.join(id.to_string());
                files
                    .rename(&temp, &source)
                    .map_err(|cause| error::storage_failed(&uploads, &cause))?;
                let path = format!("downloads/{id}");
                changes.create(&path, &display_name);
                get(tx, &path)
            }
        })
        .await;
    drop(files);
    match saved {
        Ok(download) => {
            app.signals.downloads.wake();
            Ok(download)
        }
        Err(error) => {
            forget_file(&temp);
            Err(error)
        }
    }
}

fn check_upload_name(name: &str) -> Result<String, Error> {
    let name = name.trim();
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || name.len() > 255
        || name
            .chars()
            .any(|character| character.is_control() || character == '/' || character == '\\');
    if bad {
        return Err(error::invalid_field(
            "file_name",
            "It must be the name of one file, with at most 255 bytes and no slashes or control characters.",
        ));
    }
    Ok(name.to_owned())
}

fn upload_too_large() -> Error {
    error::invalid_field("file_name", "The uploaded file must be at most 64 GiB.")
}

fn display_name_of_url(url: &str) -> String {
    let parsed = reqwest::Url::parse(url).ok();
    let name = parsed
        .as_ref()
        .and_then(reqwest::Url::path_segments)
        .and_then(|mut segments| segments.rfind(|part| !part.is_empty()));
    match name {
        Some(name) => name.to_owned(),
        None => parsed
            .as_ref()
            .and_then(reqwest::Url::host_str)
            .unwrap_or("link")
            .to_owned(),
    }
}

fn forget_file(file: &Path) {
    let _: io::Result<()> = fs::remove_file(file);
    if let Some(parent) = file.parent() {
        let _: io::Result<()> = fs::remove_dir(parent);
        if let Some(root) = parent.parent() {
            let _: io::Result<()> = fs::remove_dir(root);
        }
    }
}

enum SaveError {
    TooLarge,
    Input(String),
    Storage(io::Error),
}

async fn save_body(body: Body, path: PathBuf, cap: u64) -> Result<u64, SaveError> {
    let (send, mut receive) = tokio::sync::mpsc::channel::<bytes::Bytes>(8);
    let writer = tokio::task::spawn_blocking(move || -> io::Result<u64> {
        let mut file = fs::File::create(&path)?;
        let mut total = 0_u64;
        while let Some(chunk) = receive.blocking_recv() {
            file.write_all(&chunk)?;
            total += chunk.len() as u64;
        }
        file.sync_all()?;
        Ok(total)
    });
    let mut stream = body.into_data_stream();
    let mut received = 0_u64;
    let mut failed: Option<SaveError> = None;
    while let Some(frame) = stream.next().await {
        match frame {
            Ok(chunk) => {
                received += chunk.len() as u64;
                if received > cap {
                    failed = Some(SaveError::TooLarge);
                    break;
                }
                if send.send(chunk).await.is_err() {
                    break;
                }
            }
            Err(error) => {
                failed = Some(SaveError::Input(format!("The upload stopped: {error}.")));
                break;
            }
        }
    }
    drop(send);
    let written = writer.await;
    if let Some(failed) = failed {
        let _ = written;
        return Err(failed);
    }
    match written {
        Ok(Ok(total)) => Ok(total),
        Ok(Err(error)) => Err(SaveError::Storage(error)),
        Err(error) => Err(SaveError::Input(format!(
            "The upload could not be saved: {error}."
        ))),
    }
}
