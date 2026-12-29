use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use grooverr_proto::v1::download::State;
use rusqlite::params;
use tokio_util::sync::CancellationToken;

use super::worker::{Step, at, blocking_step, check, failed, row_active, storage_problem};
use super::{
    archive_refused, first_writable, no_writable_problem, site_down, unpack, upload::FileWriter,
};
use crate::{
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        row,
        work::Signal,
    },
};

pub(super) async fn download(
    app: &App,
    id: i64,
    url: &str,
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
    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .build()
    {
        Ok(client) => client,
        Err(error) => return Err(Step::from(error::internal(&error))),
    };
    let request = client.get(url).send();
    tokio::pin!(request);
    let response = loop {
        tokio::select! {
            () = stop.cancelled() => return Err(Step::Stopped),
            result = &mut request => match result {
                Ok(response) => break response,
                Err(error) => {
                    return Err(failed(State::Downloading, site_down(format!(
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
            site_down(format!(
                "The site of the link answered with status {}.",
                status.as_u16()
            )),
        ));
    }
    let expected = response.content_length();
    if expected.is_some_and(|size| size > unpack::MAX_ARCHIVE_BYTES) {
        return Err(failed(State::Downloading, too_large()));
    }
    if let Some(size) = expected
        && !set_progress(app, id, 0, Some(size), State::Downloading).await?
    {
        return Err(Step::Stopped);
    }
    stream(app, id, response, expected, archive, wake, stop).await
}

async fn stream(
    app: &App,
    id: i64,
    mut response: reqwest::Response,
    expected: Option<u64>,
    archive: PathBuf,
    wake: &Signal,
    stop: &CancellationToken,
) -> Result<PathBuf, Step> {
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
            result = response.chunk() => result,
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
                failed_problem = Some(site_down(format!(
                    "The site stopped sending the file: {error}."
                )));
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
                    site_down(format!(
                        "The site sent {total} bytes but said it would send {expected}."
                    )),
                ));
            }
            if !set_progress(app, id, total, None, State::Downloading).await? {
                return Err(Step::Stopped);
            }
            Ok(archive)
        }
        Ok(Err(cause)) => Err(failed(
            State::Downloading,
            storage_problem(&archive, &cause),
        )),
        Err(error) => Err(Step::from(error::internal(&error))),
    }
}

pub(super) fn too_large() -> grooverr_proto::v1::Problem {
    archive_refused(format!(
        "The archive of the link is larger than {} GiB.",
        unpack::MAX_ARCHIVE_BYTES / (1024 * 1024 * 1024)
    ))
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
