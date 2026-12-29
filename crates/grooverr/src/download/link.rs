//! Gets an archive from the web: from a link, or from the site of an indexer.

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use bytes::Bytes;
use grooverr_indexers::Download;
use grooverr_proto::v1::{Release, problem::Reason, release::Type};
use rusqlite::{Transaction, params};
use tokio::sync::mpsc::Sender;

use super::{
    staging,
    worker::{Halt, at, failed, if_changed, while_active},
    write_file,
};
use crate::{
    app::App,
    indexer, release,
    server::{
        caller::Caller, files::check_writable, problems, unpack::MAX_ARCHIVE_BYTES, work::blocking,
    },
};

/// How often the progress is saved.
const PROGRESS_EVERY: Duration = Duration::from_secs(1);

/// Gets the file of a link.
pub(super) async fn from_url(app: &App, id: i64, url: &str) -> Result<PathBuf, Halt> {
    let response = while_active(app, id, app.web.get(url).send()).await?;
    let response = response
        .map_err(|error| site_down(&format!("The site of the link did not answer: {error}.")))?;
    let status = response.status();
    if !status.is_success() {
        let status = status.as_u16();
        return Err(site_down(&format!(
            "The site of the link answered with status {status}."
        )));
    }
    receive(app, id, response.into()).await
}

/// Gets the file of a release, and saves what the site says about it.
pub(super) async fn from_release(
    app: &App,
    id: i64,
    path: &str,
    release: Release,
) -> Result<PathBuf, Halt> {
    let size = release.size_bytes;
    let display_name = release.display_name.clone();
    let save = move |tx: &Transaction<'_>, _: &mut _| {
        let sql = "UPDATE download SET display_name = coalesce(?, display_name), size_bytes = coalesce(?, size_bytes)
            WHERE id = ?";
        Ok(tx.execute(sql, params![display_name, size, id])?)
    };
    if_changed(app.db.write(&Caller::server(), save).await?)?;
    check_size(size.and_then(|size| size.try_into().ok()))?;
    if release.r#type.and_then(|kind| kind.as_known()) == Some(Type::SONG) {
        let cached = while_active(app, id, release::preview::cached_archive(app, path)).await?;
        if let Some(cached) = cached {
            return receive_cached(app, id, &cached).await;
        }
    }
    let download = while_active(app, id, release::download(app, path, &release)).await??;
    receive(app, id, download).await
}

async fn receive_cached(app: &App, id: i64, cached: &Path) -> Result<PathBuf, Halt> {
    let size = at(std::fs::metadata(cached).map(|meta| meta.len()), cached)?;
    check_size(Some(size))?;
    set_progress(app, id, size, Some(size)).await?;
    let directory = &app.config.packs_dir;
    check_writable(directory).map_err(failed)?;
    let archive = staging(directory).join(id.to_string()).join("archive.zip");
    let from = cached.to_owned();
    let to = archive.clone();
    let files = app.files.unshared();
    let copied = blocking(move || {
        Ok(files
            .create_dir(to.parent().unwrap_or(&to))
            .and_then(|()| files.link_or_copy(&from, &to)))
    })
    .await?;
    at(copied, &archive)?;
    Ok(archive)
}

fn site_down(message: &str) -> Halt {
    failed(problems::new(Reason::SITE_DOWN, message))
}

fn check_size(bytes: Option<u64>) -> Result<(), Halt> {
    if bytes.is_none_or(|bytes| bytes <= MAX_ARCHIVE_BYTES) {
        return Ok(());
    }
    let most = MAX_ARCHIVE_BYTES >> 30;
    let what = format!("The archive is larger than {most} GiB.");
    Err(failed(problems::new(Reason::ARCHIVE_REFUSED, what)))
}

/// Saves the file in the library, on the disk where its songs go.
async fn receive(app: &App, id: i64, download: Download) -> Result<PathBuf, Halt> {
    let expected = download.size();
    check_size(expected)?;
    set_progress(app, id, 0, expected).await?;
    let directory = &app.config.packs_dir;
    check_writable(directory).map_err(failed)?;
    let archive = staging(directory).join(id.to_string()).join("archive.zip");
    let (send, write) = write_file(app, archive.clone());
    let (read, written) = tokio::join!(read_chunks(app, id, download, send), write);
    read?;
    let bytes = at(written?, &archive)?;
    if let Some(expected) = expected.filter(|expected| *expected != bytes) {
        return Err(site_down(&format!(
            "The site sent {bytes} bytes but said it would send {expected}."
        )));
    }
    set_progress(app, id, bytes, None).await?;
    Ok(archive)
}

async fn read_chunks(
    app: &App,
    id: i64,
    mut download: Download,
    send: Sender<Bytes>,
) -> Result<(), Halt> {
    let mut bytes = 0;
    let mut saved = Instant::now();
    loop {
        let chunk = while_active(app, id, download.chunk()).await?;
        let Some(chunk) = chunk.map_err(|failure| failed(indexer::problem(&failure)))? else {
            return Ok(());
        };
        bytes += chunk.len() as u64;
        check_size(Some(bytes))?;
        if send.send(chunk).await.is_err() {
            // The file cannot be written, and the write says why.
            return Ok(());
        }
        if saved.elapsed() >= PROGRESS_EVERY {
            set_progress(app, id, bytes, None).await?;
            saved = Instant::now();
        }
    }
}

async fn set_progress(app: &App, id: i64, bytes: u64, size: Option<u64>) -> Result<(), Halt> {
    let save = move |tx: &Transaction<'_>, _: &mut _| {
        let sql = "UPDATE download SET downloaded_bytes = ?, size_bytes = coalesce(?, size_bytes) WHERE id = ?";
        // Both are at most `MAX_ARCHIVE_BYTES`.
        let size = size.map(u64::cast_signed);
        Ok(tx.execute(sql, params![bytes.cast_signed(), size, id])?)
    };
    if_changed(app.db.write(&Caller::server(), save).await?)
}
