use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use grooverr_proto::v1::download::State;
use tokio_util::sync::CancellationToken;

use super::link;
use super::unpack;
use super::upload::FileWriter;
use super::worker::{Step, at, blocking_step, check, failed, row_active};
use crate::{
    app::App,
    download::{first_writable, no_writable_problem, site_down},
    release::{self, FetchError},
    server::{error, work::Signal},
};

pub(super) async fn download(
    app: &App,
    id: i64,
    path: &str,
    declared_size: Option<i64>,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<PathBuf, Step> {
    let Some(folder) = first_writable(app).await? else {
        let problem = app.db.read(no_writable_problem).await?;
        return Err(failed(State::Downloading, problem));
    };
    let library_root = PathBuf::from(&folder);
    let temp_dir = library_root.join("._grooverr").join(id.to_string());
    let archive = temp_dir.join("archive.zip");
    let dir = temp_dir.clone();
    let root = library_root.clone();
    let files = app.files.unshared();
    blocking_step(move || at(files.create_dir(&dir), State::Downloading, &root)).await?;
    check(stop)?;
    if declared_size
        .is_some_and(|size| u64::try_from(size).is_ok_and(|size| size > unpack::MAX_ARCHIVE_BYTES))
    {
        return Err(failed(State::Downloading, link::too_large()));
    }
    let mut stream = match crate::release::download_for_worker(app, path).await {
        Ok(stream) => stream,
        Err(FetchError::NotFound) => {
            return Err(failed(
                State::Downloading,
                site_down(format!(
                    "The site no longer has `{path}`. Delete this download."
                )),
            ));
        }
        Err(FetchError::Site(problem)) => {
            return Err(failed(State::Downloading, *problem));
        }
        Err(FetchError::Fault(error)) => return Err(Step::Fault(error)),
    };
    let expected = stream.size();
    if expected.is_some_and(|size| size > unpack::MAX_ARCHIVE_BYTES) {
        return Err(failed(State::Downloading, link::too_large()));
    }
    if let Some(size) = expected
        && !link::set_progress(app, id, 0, Some(size), State::Downloading).await?
    {
        return Err(Step::Stopped);
    }
    let written = stream_file(app, id, &mut stream, archive.clone(), wake, stop).await?;
    if let Some(expected) = expected
        && written != expected
    {
        return Err(failed(
            State::Downloading,
            site_down(format!(
                "The site sent {written} bytes but said it would send {expected}."
            )),
        ));
    }
    if !link::set_progress(app, id, written, None, State::Downloading).await? {
        return Err(Step::Stopped);
    }
    Ok(archive)
}

async fn stream_file(
    app: &App,
    id: i64,
    stream: &mut grooverr_indexers::Download,
    archive: PathBuf,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<u64, Step> {
    let writer = FileWriter::start(archive.clone());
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
            result = stream.chunk() => result,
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
                    failed_problem = Some(link::too_large());
                    break;
                }
                if !writer.send(chunk).await {
                    break;
                }
                if last_progress.elapsed() >= Duration::from_secs(1) {
                    if !link::set_progress(app, id, downloaded, None, State::Downloading).await? {
                        stopped = true;
                        break;
                    }
                    last_progress = Instant::now();
                }
            }
            Ok(None) => break,
            Err(failure) => {
                failed_problem = Some(release::failure_problem(&failure));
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
        Ok(Ok(total)) => Ok(total),
        Ok(Err(cause)) => Err(failed(
            State::Downloading,
            super::worker::storage_problem(&archive, &cause),
        )),
        Err(error) => Err(Step::Fault(error::internal(&error))),
    }
}
