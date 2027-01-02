//! An archive that somebody uploads.

use std::{fs, io, path::PathBuf};

use axum::{
    Json,
    body::Body,
    http::{HeaderMap, header},
};
use bytes::Bytes;
use connectrpc::ConnectError;
use futures_util::StreamExt;
use grooverr_proto::v1::{Download, Role, download::Content};
use tokio::sync::mpsc::Sender;

use super::{HALF_UPLOAD, destination, get, insert, uploads, write_file};
use crate::{
    app::App,
    server::{
        access,
        caller::Caller,
        error::{self, Error},
        files::file_name,
        secret,
        unpack::MAX_ARCHIVE_BYTES,
        work::blocking,
    },
};

impl App {
    /// `POST /uploads/{file_name}?song_folder=...`: saves the archive in the library, and puts it in the queue.
    ///
    /// # Errors
    ///
    /// If the caller is no Editor, the name or the size is wrong, or the file cannot be saved.
    pub async fn upload_file(
        &self,
        headers: &HeaderMap,
        name: String,
        song_folder: Option<String>,
        body: Body,
    ) -> Result<Json<Download>, ConnectError> {
        let result: Result<Json<Download>, Error> = async {
            let method = "CreateDownload".to_owned();
            let caller = access::sign_in(&self.db, method, headers, Role::EDITOR).await?;
            let size = headers.get(header::CONTENT_LENGTH);
            let size = size.and_then(|size| size.to_str().ok()?.parse::<u64>().ok());
            check_size(size.unwrap_or_default())?;
            let name = file_name("file_name", Some(&name))?;
            let song_folder = song_folder.ok_or_else(|| {
                let why = "It must say where the songs go, such as `?song_folder=song-folders/...`. ListSongFolders has them.";
                error::invalid_field("song_folder", why)
            })?;
            let path = song_folder.clone();
            let directory = &self.db.read(move |conn| destination(conn, &path)).await?;
            let id = secret::random()[..16].to_owned();
            let half = uploads(directory).join(format!("{HALF_UPLOAD}{id}"));
            let file = uploads(directory).join(&id);
            let queued = async {
                let (send, write) = write_file(self, half.clone());
                let (read, written) = tokio::join!(read_chunks(body, send), write);
                read?;
                let bytes = written?.map_err(|error| error::storage_failed(directory, &error))?;
                let download = Download {
                    display_name: Some(name.clone()),
                    content: Some(Content::FileName(name)),
                    user: caller.signed_in().map(|user| user.user.clone()),
                    size_bytes: Some(bytes.cast_signed()),
                    song_folder: Some(song_folder.clone()),
                    ..Download::default()
                };
                self.queue(&caller, download, id, half.clone(), file.clone())
                    .await
            };
            let queued = queued.await;
            if queued.is_err() {
                let forget = move || {
                    for file in [half, file] {
                        let _: io::Result<()> = fs::remove_file(file);
                    }
                    Ok(())
                };
                blocking(forget).await?;
                // The worker of the downloads deletes the folders if they are empty now. Only it does so.
                self.signals.downloads.wake();
            }
            Ok(Json(queued?))
        }
        .await;
        result
            .map_err(ConnectError::from)
            .map_err(|error| error::add_page(error, "CreateDownload"))
    }

    async fn queue(
        &self,
        caller: &Caller,
        download: Download,
        id: String,
        half: PathBuf,
        file: PathBuf,
    ) -> Result<Download, Error> {
        // With the lock, so that nobody cleans the file away before the database has it.
        let files = self.files.lock().await;
        let rename = {
            let files = files.clone();
            move || {
                let renamed = files.rename(&half, &file);
                renamed.map_err(|error| error::storage_failed(&file, &error))
            }
        };
        blocking(rename).await?;
        let queued = self.db.write(caller, move |tx, changes| {
            let path = insert(tx, &download, Some(&id))?;
            changes.create(&path, download.display_name.as_deref().unwrap_or_default());
            get(tx, &path)
        });
        let queued = queued.await?;
        self.signals.downloads.wake();
        Ok(queued)
    }
}

fn check_size(bytes: u64) -> Result<(), Error> {
    if bytes <= MAX_ARCHIVE_BYTES {
        return Ok(());
    }
    let most = MAX_ARCHIVE_BYTES >> 30;
    let why = format!("The uploaded file must be at most {most} GiB.");
    Err(error::invalid_field("file_name", &why))
}

async fn read_chunks(body: Body, send: Sender<Bytes>) -> Result<(), Error> {
    let mut body = body.into_data_stream();
    let mut bytes = 0;
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|error| {
            error::invalid_field("file_name", &format!("The upload stopped: {error}."))
        })?;
        bytes += chunk.len() as u64;
        check_size(bytes)?;
        if send.send(chunk).await.is_err() {
            // The file cannot be written, and the write says why.
            break;
        }
    }
    Ok(())
}
