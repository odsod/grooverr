//! An archive that somebody uploads.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use axum::{
    Json,
    body::Body,
    http::{HeaderMap, header},
};
use bytes::Bytes;
use connectrpc::ConnectError;
use futures_util::StreamExt;
use grooverr_proto::v1::{Download, Role, download::Content};
use tokio::sync::mpsc::{self, Sender};

use super::{CHUNKS, HALF_UPLOAD, get, insert, unpack::MAX_ARCHIVE_BYTES, uploads, write_chunks};
use crate::{
    app::App,
    library,
    server::{
        access,
        caller::Caller,
        error::{self, Error},
        files::file_name,
        secret,
        work::blocking,
    },
};

impl App {
    /// `POST /uploads/{file_name}`: saves the archive in the first library that can be written, and puts it in the queue.
    ///
    /// # Errors
    ///
    /// If the caller is no Editor, the name or the size is wrong, or the file cannot be saved.
    pub async fn upload_file(
        &self,
        headers: &HeaderMap,
        name: String,
        body: Body,
    ) -> Result<Json<Download>, ConnectError> {
        let method = "CreateDownload".to_owned();
        let caller = access::sign_in(&self.db, method, headers, Role::EDITOR).await?;
        let size = headers.get(header::CONTENT_LENGTH);
        let size = size.and_then(|size| size.to_str().ok()?.parse::<u64>().ok());
        check_size(size.unwrap_or_default())?;
        let name = file_name("file_name", Some(&name))?;
        let library = library::first_writable(self).await?;
        let library = library.map_err(error::blocked_by_problem)?;
        let id = secret::random()[..16].to_owned();
        let half = uploads(&library).join(format!("{HALF_UPLOAD}{id}"));
        let file = uploads(&library).join(&id);
        let queued = async {
            let bytes = self.save(&library, half.clone(), body).await?;
            self.queue(&caller, name, bytes, id, half.clone(), file.clone())
                .await
        };
        let queued = queued.await;
        if queued.is_err() {
            blocking(move || Ok([half, file].map(|file| forget(&file)))).await?;
        }
        Ok(Json(queued?))
    }

    /// Gives how many bytes the file has.
    async fn save(&self, library: &Path, file: PathBuf, body: Body) -> Result<u64, Error> {
        let (send, chunks) = mpsc::channel(CHUNKS);
        let (files, folder) = (self.files.unshared(), uploads(library));
        let write = blocking(move || {
            Ok(files
                .create_dir(&folder)
                .and_then(|()| write_chunks(&file, chunks)))
        });
        let (read, written) = tokio::join!(read_chunks(body, send), write);
        read?;
        written?.map_err(|error| error::storage_failed(library, &error))
    }

    async fn queue(
        &self,
        caller: &Caller,
        name: String,
        bytes: u64,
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
        let download = Download {
            display_name: Some(name.clone()),
            content: Some(Content::FileName(name.clone())),
            user: caller.signed_in().map(|user| user.user.clone()),
            size_bytes: Some(bytes.cast_signed()),
            ..Download::default()
        };
        let queued = self.db.write(caller, move |tx, changes| {
            let path = insert(tx, &download, Some(&id))?;
            changes.create(&path, &name);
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

/// Deletes the file, and the hidden folders if nothing else is in them.
fn forget(file: &Path) {
    let _: io::Result<()> = fs::remove_file(file);
    for folder in file.ancestors().skip(1).take(2) {
        let _: io::Result<()> = fs::remove_dir(folder);
    }
}
