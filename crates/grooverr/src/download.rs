//! `DownloadService`: the queue of packs and songs on their way into a library.

pub(crate) mod clean;
pub(crate) mod commit;
pub(crate) mod link;
pub(crate) mod release_download;
pub(crate) mod unpack;
pub(crate) mod upload;
pub(crate) mod worker;

use std::path::Path;

use axum::{Json, body::Body, http::HeaderMap};
use buffa_types::google::protobuf::Empty;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreateDownloadRequest, DeleteDownloadRequest, Download, DownloadService, GetDownloadRequest,
    ListDownloadsRequest, ListDownloadsResponse, Problem, RetryDownloadRequest,
    download::{Content, State, Type},
    problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};

use crate::{
    app::App,
    indexer, release,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Table},
        page::{self, Page},
        problems, row, time,
        work::blocking,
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
        let (content, display_name, size_bytes, indexer_path, fallback) = match content {
            Content::Url(url) => {
                let name = display_name_of_url(&url);
                let fallback = name.clone();
                (Content::Url(url), Some(name), None, None, fallback)
            }
            Content::Release(path) => {
                let indexer_path = release::indexer_path(&path);
                let cached = self.releases.get(&path);
                let display_name = cached
                    .as_ref()
                    .and_then(|release| release.display_name.clone());
                let size_bytes = cached.as_ref().and_then(|release| release.size_bytes);
                let fallback = path.rsplit('/').next().unwrap_or(&path).to_owned();
                (
                    Content::Release(path),
                    display_name,
                    size_bytes,
                    indexer_path,
                    fallback,
                )
            }
            Content::FileName(_) => return Err(error::not_built()),
        };
        let writable = first_writable(self).await?.is_some();
        let caller = Caller::of(&ctx).clone();
        let user = caller.signed_in().map(|user| user.user.clone());
        let created = self.db.write(&caller, move |tx, changes| {
            if let Content::Release(path) = &content {
                let indexer_path = indexer_path
                    .as_deref()
                    .ok_or_else(|| error::not_found(path))?;
                indexer::get(tx, indexer_path)?;
            }
            let existing = match &content {
                Content::Url(url) => tx.query_row(
                    "SELECT path FROM download WHERE type = ? AND url = ? AND
                        state IN ('PENDING', 'DOWNLOADING', 'IMPORTING') ORDER BY id LIMIT 1",
                    params![row::name(Type::Link), url],
                    |row| row.get::<_, String>(0),
                ),
                Content::Release(path) => tx.query_row(
                    "SELECT path FROM download WHERE type = ? AND release = ? AND
                        state IN ('PENDING', 'DOWNLOADING', 'IMPORTING') ORDER BY id LIMIT 1",
                    params![row::name(Type::Release), path],
                    |row| row.get::<_, String>(0),
                ),
                Content::FileName(_) => return Ok((Download::default(), false)),
            }
            .optional()?;
            if let Some(path) = existing {
                return Ok((get(tx, &path)?, false));
            }
            if !writable {
                return Err(error::blocked_by_problem(no_writable_problem(tx)?));
            }
            let kind = match &content {
                Content::Release(_) => Type::Release,
                _ => Type::Link,
            };
            let download = Download {
                display_name: display_name.clone(),
                r#type: Some(kind.into()),
                state: Some(State::PENDING.into()),
                content: Some(content.clone()),
                user,
                downloaded_bytes: Some(0),
                size_bytes,
                ..Download::default()
            };
            let id = insert(tx, &download, None)?;
            let path = format!("downloads/{id}");
            changes.create(&path, display_name.as_deref().unwrap_or(&fallback));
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
                        downloaded_bytes = CASE WHEN type IN (?, ?) THEN 0 ELSE NULL END
                    WHERE id = ? AND state = ?",
                        params![
                            row::name(State::PENDING),
                            time::now(),
                            row::name(Type::Link),
                            row::name(Type::Release),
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
        upload::upload_route(self, headers, file_name, body).await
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
pub(crate) fn insert(
    conn: &Connection,
    download: &Download,
    source_file: Option<&str>,
) -> Result<i64, Error> {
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
        "INSERT INTO download (display_name, type, state, problems, release, url, file_name,
            source_file, user, downloaded_bytes, size_bytes, create_time, update_time)
        VALUES (?, ?, ?, '[]', ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            download.display_name.as_deref(),
            row::name(kind),
            row::name(State::PENDING),
            release,
            url,
            file_name,
            source_file,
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

/// The first library that can be written, in the order that they were added.
pub(crate) async fn first_writable(app: &App) -> Result<Option<String>, Error> {
    let folders = app
        .db
        .read(|conn| {
            let mut libraries =
                conn.prepare("SELECT folder FROM library ORDER BY create_time, path")?;
            let folders = libraries.query_map([], |row| row.get::<_, String>(0))?;
            Ok(folders.collect::<Result<Vec<_>, _>>()?)
        })
        .await?;
    blocking(move || {
        Ok(folders.into_iter().find(|folder| {
            rustix::fs::access(Path::new(folder), rustix::fs::Access::WRITE_OK).is_ok()
        }))
    })
    .await
}

/// Why no library can take a download now.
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
