//! Uploading an archive to a library, and the stream writer that a link uses too.

use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};

use axum::{
    Json,
    body::Body,
    http::{HeaderMap, header},
};
use connectrpc::ConnectError;
use futures_util::StreamExt;
use grooverr_proto::v1::{
    Download, Role,
    download::{Content, State, Type},
};

use super::{insert, unpack};
use crate::{
    app::App,
    server::{access, caller::Caller, error, secret, work::blocking},
};

/// POST `/uploads/{file_name}`: who may upload, and how large.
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
pub(crate) async fn upload(
    app: &App,
    caller: Caller,
    file_name: String,
    body: Body,
) -> Result<Download, error::Error> {
    let file_name = check_upload_name(&file_name)?;
    let Some(folder) = super::first_writable(app).await? else {
        let problem = app.db.read(super::no_writable_problem).await?;
        return Err(error::blocked_by_problem(problem));
    };
    let library_root = PathBuf::from(&folder);
    let uploads = library_root.join("._grooverr").join("uploads");
    let token = secret::random();
    let source_file = token[..16].to_owned();
    let temp = uploads.join(format!("incoming-{source_file}"));
    let source = uploads.join(&source_file);
    let dir = uploads.clone();
    let root = library_root.clone();
    let files = app.files.lock().await;
    let made = blocking(move || {
        files
            .create_dir(&dir)
            .map_err(|cause| error::storage_failed(&root, &cause))
    })
    .await;
    made?;
    let size = match save_body(body, temp.clone(), unpack::MAX_ARCHIVE_BYTES).await {
        Ok(size) => size,
        Err(error) => {
            forget(temp).await;
            return Err(match error {
                SaveError::TooLarge => upload_too_large(),
                SaveError::Input(why) => error::invalid_field("file_name", &why),
                SaveError::Storage(cause) => error::storage_failed(&library_root, &cause),
            });
        }
    };
    let user = caller.signed_in().map(|user| user.user.clone());
    let display_name = file_name.clone();
    let source_size = i64::try_from(size).map_err(|error| error::internal(&error))?;
    let files = app.files.lock().await;
    let temp_for_move = temp.clone();
    let source_for_move = source.clone();
    let uploads_for_move = uploads.clone();
    let moved = blocking({
        let files = files.clone();
        move || {
            files
                .rename(&temp_for_move, &source_for_move)
                .map_err(|cause| error::storage_failed(&uploads_for_move, &cause))
        }
    })
    .await;
    if let Err(error) = moved {
        drop(files);
        forget(temp).await;
        return Err(error);
    }
    let saved = app
        .db
        .write(&caller, {
            let source_file = source_file.clone();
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
                let id = insert(tx, &download, Some(&source_file))?;
                let path = format!("downloads/{id}");
                changes.create(&path, &display_name);
                super::get(tx, &path)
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
            forget(source).await;
            Err(error)
        }
    }
}

fn check_upload_name(name: &str) -> Result<String, error::Error> {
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

fn upload_too_large() -> error::Error {
    error::invalid_field("file_name", "The uploaded file must be at most 64 GiB.")
}

async fn forget(file: PathBuf) {
    let _: Result<(), error::Error> = blocking(move || {
        let _: io::Result<()> = fs::remove_file(&file);
        if let Some(parent) = file.parent() {
            let _: io::Result<()> = fs::remove_dir(parent);
            if let Some(root) = parent.parent() {
                let _: io::Result<()> = fs::remove_dir(root);
            }
        }
        Ok(())
    })
    .await;
}

/// Writes the chunks of a stream to a new file on a thread for slow work.
pub(crate) struct FileWriter {
    send: tokio::sync::mpsc::Sender<bytes::Bytes>,
    task: tokio::task::JoinHandle<io::Result<u64>>,
}

impl FileWriter {
    pub(crate) fn start(path: PathBuf) -> Self {
        let (send, mut receive) = tokio::sync::mpsc::channel::<bytes::Bytes>(8);
        let task = tokio::task::spawn_blocking(move || -> io::Result<u64> {
            let mut file = fs::File::create(&path)?;
            let mut total = 0_u64;
            while let Some(chunk) = receive.blocking_recv() {
                file.write_all(&chunk)?;
                total += chunk.len() as u64;
            }
            file.sync_all()?;
            Ok(total)
        });
        Self { send, task }
    }

    pub(crate) async fn send(&self, chunk: bytes::Bytes) -> bool {
        self.send.send(chunk).await.is_ok()
    }

    pub(crate) async fn finish(self) -> Result<io::Result<u64>, tokio::task::JoinError> {
        let Self { send, task } = self;
        drop(send);
        task.await
    }
}

enum SaveError {
    TooLarge,
    Input(String),
    Storage(io::Error),
}

async fn save_body(body: Body, path: PathBuf, cap: u64) -> Result<u64, SaveError> {
    let writer = FileWriter::start(path);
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
                if !writer.send(chunk).await {
                    break;
                }
            }
            Err(error) => {
                failed = Some(SaveError::Input(format!("The upload stopped: {error}.")));
                break;
            }
        }
    }
    let written = writer.finish().await;
    if let Some(failed) = failed {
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
