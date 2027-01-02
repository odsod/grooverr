//! `DownloadService`: the queue of packs and songs on their way into the library.

pub mod clean;
mod commit;
mod link;
mod upload;
pub mod worker;

use std::{
    borrow::Cow,
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
};

use buffa_types::google::protobuf::Empty;
use bytes::Bytes;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    BatchCreateDownloadsRequest, BatchCreateDownloadsResponse, CreateDownloadRequest,
    DeleteDownloadRequest, Download, DownloadService, GetDownloadRequest, ListDownloadsRequest,
    ListDownloadsResponse, Release, RetryDownloadRequest,
    download::{Content, State, Type},
};
use percent_encoding::percent_decode_str;
use rusqlite::{Connection, OptionalExtension, Row, params};
use tokio::sync::mpsc::{self, Sender};

use crate::{
    app::App,
    pack, publication, release,
    server::{
        batch::Mistakes,
        caller::Caller,
        error::{self, Error},
        files::check_writable,
        filter::{self, Field, Kind, Table},
        page::Page,
        row, time,
        work::blocking,
    },
    site::answer,
    song_folder,
};

/// The folder in [`staging`] for the files that somebody uploaded.
const UPLOADS: &str = "uploads";
/// The names in [`UPLOADS`] of files that are not complete start with this.
const HALF_UPLOAD: &str = "incoming-";
/// How many chunks wait for the disk. If it is slower than the network, the network waits.
const CHUNKS: usize = 8;

const PACKS: &str = "COALESCE((SELECT json_group_array(pack.path ORDER BY pack.path)
    FROM download_pack JOIN pack ON pack.folder_name = download_pack.pack_folder COLLATE NOCASE
    WHERE download_pack.download = download.id AND iif(download.destination IS NULL, pack.is_first, pack.song_folder = download.destination)), '[]')";
const SONG: &str = "(SELECT song.path FROM song JOIN pack ON pack.id = song.pack
    WHERE download.song_folder IS NOT NULL
        AND iif(download.destination IS NULL, pack.is_first, pack.song_folder = download.destination)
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
    ],
    functions: &[],
    lists: &[],
};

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
        let new = self.new_download(asked(request)).await?;
        let mut created = self.create_downloads(&ctx, vec![new]).await?;
        Response::ok(created.pop().expect("one for each"))
    }

    async fn batch_create_downloads(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchCreateDownloadsRequest>,
    ) -> ServiceResult<BatchCreateDownloadsResponse> {
        let contents = request.to_owned_message().requests.into_iter();
        let asked = contents.map(asked).collect::<Vec<_>>();
        let mut mistakes = Mistakes::default();
        for (place, asked) in asked.iter().enumerate() {
            if let Some(Content::Release(path)) = &asked.content
                && site_of(path).is_none()
            {
                mistakes.add_missing(place, "download.release", path);
            }
        }
        mistakes.check()?;
        let mut new = Vec::with_capacity(asked.len());
        for asked in asked {
            new.push(self.new_download(asked).await?);
        }
        Response::ok(BatchCreateDownloadsResponse {
            results: self.create_downloads(&ctx, new).await?,
            ..BatchCreateDownloadsResponse::default()
        })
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

fn asked(request: CreateDownloadRequest) -> Download {
    request.download.into_option().expect("required")
}

/// The site of a release, if this version knows it.
fn site_of(release: &str) -> Option<String> {
    release::site_path(release).filter(|site| grooverr_sites::info(site).is_some())
}

impl App {
    /// What is known about a download before it starts.
    async fn new_download(&self, asked: Download) -> Result<Download, Error> {
        let content = asked.content.expect("required");
        let (name, size) = match &content {
            Content::Url(url) => (Some(display_name_of_url(url)), None),
            Content::Release(path) => {
                let site = site_of(path).ok_or_else(|| error::not_found(path))?;
                // The worker asks the site for the rest.
                let known = answer::release::<Release>(self, &site, path).await?;
                let known = known.map_or_else(Release::default, |answer| answer.value);
                (known.display_name, known.size_bytes)
            }
            Content::FileName(_) => unreachable!("a call cannot set it"),
        };
        Ok(Download {
            display_name: name,
            content: Some(content),
            song_folder: asked.song_folder,
            downloaded_bytes: Some(0),
            size_bytes: size,
            ..Download::default()
        })
    }

    /// Puts downloads in the list, all or none. One that is on its way already is not made again.
    async fn create_downloads(
        &self,
        ctx: &RequestContext,
        downloads: Vec<Download>,
    ) -> Result<Vec<Download>, Error> {
        let caller = Caller::of(ctx);
        let user = caller.signed_in().map(|user| user.user.clone());
        let created = self.db.write(caller, move |tx, changes| {
            let mut created = Vec::with_capacity(downloads.len());
            for mut download in downloads {
                download.user.clone_from(&user);
                let address = match &download.content {
                    Some(Content::Url(address) | Content::Release(address)) => address.clone(),
                    _ => unreachable!("a call cannot set it"),
                };
                let sql = "SELECT path FROM download WHERE ? IN (url, release)
                    AND state IN ('PENDING', 'DOWNLOADING', 'IMPORTING') ORDER BY id LIMIT 1";
                let existing = tx.query_row(sql, [&address], |row| row.get::<_, String>(0));
                if let Some(path) = existing.optional()? {
                    created.push(get(tx, &path)?);
                    continue;
                }
                download.song_folder = Some(destination_for(tx, &download)?);
                let path = insert(tx, &download, None)?;
                let name = download.display_name.as_deref();
                let id = address.rsplit('/').next().unwrap_or_default();
                changes.create(&path, name.unwrap_or(id));
                created.push(get(tx, &path)?);
            }
            Ok(created)
        });
        let created = created.await?;
        self.signals.downloads.wake();
        Ok(created)
    }
}

/// The song folder that the caller chose. If not, the one that has the pack already, or else the first one that is not read-only.
fn destination_for(conn: &Connection, download: &Download) -> Result<String, Error> {
    if let Some(chosen) = &download.song_folder {
        check_writable(&song_folder::directory_of(conn, chosen)?)?;
        return Ok(chosen.clone());
    }
    if let Some(Content::Release(release)) = &download.content
        && let Some(pack) = publication::pack_of(conn, release)?
        && let Some(own) = pack::get(conn, &pack)?.song_folder
        && check_writable(&song_folder::directory_of(conn, &own)?).is_ok()
    {
        return Ok(own);
    }
    let all = song_folder::directories(conn)?;
    let (path, directory) = song_folder::default_of(all, "download.song_folder")?;
    check_writable(&directory)?;
    Ok(path)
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
        song_folder: row.get("destination")?,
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
    let count = format!("SELECT count(*) FROM download WHERE {}", condition.sql);
    let limit = page.limit();
    let sql = format!(
        "{} WHERE {} ORDER BY download.id DESC {limit}",
        select(),
        condition.sql
    );
    let found = page.read(conn, &count, &sql, &condition.values, from_row)?;
    Ok(ListDownloadsResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListDownloadsResponse::default()
    })
}

/// Puts a new one in the queue, and gives its path.
pub(crate) fn insert(
    conn: &Connection,
    download: &Download,
    source_file: Option<&str>,
) -> Result<String, Error> {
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
            source_file, user, downloaded_bytes, size_bytes, create_time, update_time, destination)
        VALUES (?, ?, ?, '[]', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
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
            download.song_folder,
        ],
    )?;
    Ok(format!("downloads/{}", conn.last_insert_rowid()))
}

/// The last part of the address, as text that people read, or the host if there is none.
fn display_name_of_url(url: &str) -> String {
    let parsed = reqwest::Url::parse(url).ok();
    let name = parsed
        .as_ref()
        .and_then(reqwest::Url::path_segments)
        .and_then(|mut segments| segments.rfind(|part| !part.is_empty()));
    match name {
        Some(name) => percent_decode_str(name)
            .decode_utf8()
            .map_or_else(|_| name.to_owned(), Cow::into_owned),
        None => parsed
            .as_ref()
            .and_then(reqwest::Url::host_str)
            .unwrap_or("link")
            .to_owned(),
    }
}

/// Where downloads are unpacked. It is in the folder, so that a song can move to its place in one step. DeadSync leaves out
/// what starts with `._`, and so do our scans.
pub(crate) fn staging(directory: &Path) -> PathBuf {
    directory.join("._grooverr")
}

fn uploads(directory: &Path) -> PathBuf {
    staging(directory).join(UPLOADS)
}

/// Writes a new file, and its folder, from the chunks that are sent, until nobody sends more. Gives how many bytes it has.
fn write_file(
    app: &App,
    path: PathBuf,
) -> (
    Sender<Bytes>,
    impl Future<Output = Result<io::Result<u64>, Error>>,
) {
    let (send, mut chunks) = mpsc::channel::<Bytes>(CHUNKS);
    let write = async move {
        // With the lock, so that nobody cleans the folder away before the file is in it. Not longer, because the chunks can take
        // minutes.
        let files = app.files.lock().await;
        let open = move || {
            let folder = path.parent().unwrap_or(&path);
            Ok(files.create_dir(folder).and_then(|()| File::create(&path)))
        };
        let mut file = match blocking(open).await? {
            Ok(file) => file,
            Err(error) => return Ok(Err(error)),
        };
        let mut write = move || {
            let mut bytes = 0;
            while let Some(chunk) = chunks.blocking_recv() {
                file.write_all(&chunk)?;
                bytes += chunk.len() as u64;
            }
            file.sync_all()?;
            Ok(bytes)
        };
        blocking(move || Ok(write())).await
    };
    (send, write)
}

#[cfg(test)]
mod tests {
    use super::display_name_of_url;

    #[test]
    fn the_name_of_a_link_is_text_that_people_read() {
        for (url, name) in [
            ("https://example.com/Tide%20Pack.zip", "Tide Pack.zip"),
            (
                "https://example.com/a/Caf%C3%A9%20%E6%B3%A2.zip?b=c",
                "Café 波.zip",
            ),
            ("https://example.com/Café.zip", "Café.zip"),
            // Not text in UTF-8.
            ("https://example.com/Caf%E9%20.zip", "Caf%E9%20.zip"),
            ("https://example.com/100%.zip", "100%.zip"),
            ("https://example.com/", "example.com"),
        ] {
            assert_eq!(display_name_of_url(url), name, "{url}");
        }
    }
}
