use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use bytes::Bytes;
use grooverr_indexers::{Download, Failure};
use grooverr_proto::v1::{Problem, download::State, problem::Reason};
use rusqlite::params;
use tokio_util::sync::CancellationToken;

use super::worker::{Step, at, blocking_step, check, failed, row_active, storage_problem};
use super::{staging, unpack, upload::FileWriter};
use crate::{
    app::App,
    indexer, library,
    release::{self, FetchError},
    server::{
        caller::Caller,
        error::{self, Error},
        problems, row,
        work::Signal,
    },
};

trait Chunks {
    type Error;

    fn expected(&self) -> Option<u64>;
    async fn next_chunk(&mut self) -> Result<Option<Bytes>, Self::Error>;
}

impl Chunks for reqwest::Response {
    type Error = reqwest::Error;

    fn expected(&self) -> Option<u64> {
        self.content_length()
    }

    async fn next_chunk(&mut self) -> Result<Option<Bytes>, Self::Error> {
        reqwest::Response::chunk(self).await
    }
}

impl Chunks for Download {
    type Error = Failure;

    fn expected(&self) -> Option<u64> {
        self.size()
    }

    async fn next_chunk(&mut self) -> Result<Option<Bytes>, Self::Error> {
        Download::chunk(self).await
    }
}

async fn prepare(app: &App, id: i64) -> Result<PathBuf, Step> {
    let writable = library::first_writable(app).await?;
    let library_root = writable.map_err(|problem| failed(State::Downloading, problem))?;
    let temp_dir = staging(&library_root).join(id.to_string());
    let archive = temp_dir.join("archive.zip");
    let dir = temp_dir.clone();
    let root = library_root.clone();
    let files = app.files.unshared();
    blocking_step(move || at(files.create_dir(&dir), State::Downloading, &root)).await?;
    Ok(archive)
}

pub(super) async fn download(
    app: &App,
    id: i64,
    url: &str,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<PathBuf, Step> {
    let archive = prepare(app, id).await?;
    check(stop)?;
    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .build()
    {
        Ok(client) => client,
        Err(error) => return Err(Step::from(error::internal(&error))),
    };
    let request = client.get(url).send();
    tokio::pin!(request);
    let mut response = loop {
        tokio::select! {
            () = stop.cancelled() => return Err(Step::Stopped),
            result = &mut request => match result {
                Ok(response) => break response,
                Err(error) => {
                    return Err(failed(State::Downloading, problems::new(Reason::SITE_DOWN, format!(
                        "The site of the link did not answer: {error}."
                    ))));
                }
            },
            () = wake.woken() => {
                if !row_active(app, id, State::Downloading).await? {
                    return Err(Step::Stopped);
                }
            }
        }
    };
    let status = response.status();
    if !status.is_success() {
        return Err(failed(
            State::Downloading,
            problems::new(
                Reason::SITE_DOWN,
                format!(
                    "The site of the link answered with status {}.",
                    status.as_u16()
                ),
            ),
        ));
    }
    receive(
        app,
        id,
        &archive,
        &mut response,
        |error| {
            problems::new(
                Reason::SITE_DOWN,
                format!("The site stopped sending the file: {error}."),
            )
        },
        wake,
        stop,
    )
    .await?;
    Ok(archive)
}

pub(super) async fn download_release(
    app: &App,
    id: i64,
    path: &str,
    declared_size: Option<i64>,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<PathBuf, Step> {
    let archive = prepare(app, id).await?;
    check(stop)?;
    if declared_size
        .is_some_and(|size| u64::try_from(size).is_ok_and(|size| size > unpack::MAX_ARCHIVE_BYTES))
    {
        return Err(failed(State::Downloading, too_large()));
    }
    let request = release::download_for_worker(app, path);
    tokio::pin!(request);
    let mut download = loop {
        tokio::select! {
            () = stop.cancelled() => return Err(Step::Stopped),
            result = &mut request => match result {
                Ok(download) => break download,
                Err(FetchError::NotFound) => {
                    return Err(failed(
                        State::Downloading,
                        problems::new(Reason::SITE_DOWN, format!(
                            "The site no longer has `{path}`. Delete this download."
                        )),
                    ));
                }
                Err(FetchError::Site(problem)) => {
                    return Err(failed(State::Downloading, *problem));
                }
                Err(FetchError::Fault(error)) => return Err(Step::Fault(error)),
            },
            () = wake.woken() => {
                if !row_active(app, id, State::Downloading).await? {
                    return Err(Step::Stopped);
                }
            }
        }
    };
    receive(
        app,
        id,
        &archive,
        &mut download,
        |failure| indexer::problem(&failure),
        wake,
        stop,
    )
    .await?;
    Ok(archive)
}

async fn receive<S: Chunks>(
    app: &App,
    id: i64,
    archive: &Path,
    source: &mut S,
    map_error: impl Fn(S::Error) -> Problem,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<(), Step> {
    let expected = source.expected();
    if expected.is_some_and(|size| size > unpack::MAX_ARCHIVE_BYTES) {
        return Err(failed(State::Downloading, too_large()));
    }
    if let Some(size) = expected
        && !set_progress(app, id, 0, Some(size), State::Downloading).await?
    {
        return Err(Step::Stopped);
    }
    let writer = FileWriter::start(archive.to_path_buf());
    let mut downloaded = 0_u64;
    let mut failed_problem = None;
    let mut stopped = false;
    let mut last_progress = Instant::now();
    loop {
        if stop.is_cancelled() {
            stopped = true;
            break;
        }
        let chunk = tokio::select! {
            () = stop.cancelled() => {
                stopped = true;
                break;
            }
            result = source.next_chunk() => result,
            () = wake.woken() => {
                if !row_active(app, id, State::Downloading).await? {
                    stopped = true;
                    break;
                }
                continue;
            }
        };
        match chunk {
            Ok(Some(chunk)) => {
                downloaded += chunk.len() as u64;
                if downloaded > unpack::MAX_ARCHIVE_BYTES {
                    failed_problem = Some(too_large());
                    break;
                }
                if !writer.send(chunk).await {
                    break;
                }
                if last_progress.elapsed() >= Duration::from_secs(1) {
                    if !set_progress(app, id, downloaded, None, State::Downloading).await? {
                        stopped = true;
                        break;
                    }
                    last_progress = Instant::now();
                }
            }
            Ok(None) => break,
            Err(error) => {
                failed_problem = Some(map_error(error));
                break;
            }
        }
    }
    let written = writer.finish().await;
    if stopped {
        return Err(Step::Stopped);
    }
    if let Some(problem) = failed_problem {
        return Err(failed(State::Downloading, problem));
    }
    match written {
        Ok(Ok(total)) => {
            if let Some(expected) = expected
                && total != expected
            {
                return Err(failed(
                    State::Downloading,
                    problems::new(
                        Reason::SITE_DOWN,
                        format!("The site sent {total} bytes but said it would send {expected}."),
                    ),
                ));
            }
            if !set_progress(app, id, total, None, State::Downloading).await? {
                return Err(Step::Stopped);
            }
            Ok(())
        }
        Ok(Err(cause)) => Err(failed(State::Downloading, storage_problem(archive, &cause))),
        Err(error) => Err(Step::from(error::internal(&error))),
    }
}

pub(super) fn too_large() -> Problem {
    problems::new(
        Reason::ARCHIVE_REFUSED,
        format!(
            "The archive of the link is larger than {} GiB.",
            unpack::MAX_ARCHIVE_BYTES / (1024 * 1024 * 1024)
        ),
    )
}

pub(super) async fn set_progress(
    app: &App,
    id: i64,
    downloaded: u64,
    size: Option<u64>,
    state: State,
) -> Result<bool, Error> {
    let downloaded = i64::try_from(downloaded).map_err(|error| error::internal(&error))?;
    let size = size
        .map(|size| i64::try_from(size).map_err(|error| error::internal(&error)))
        .transpose()?;
    app.db
        .write(&Caller::server(), move |tx, _| {
            let changed = tx.execute(
                "UPDATE download SET downloaded_bytes = ?, size_bytes = COALESCE(?, size_bytes)
                    WHERE id = ? AND state = ?",
                params![downloaded, size, id, row::name(state)],
            )? > 0;
            Ok(changed)
        })
        .await
}
