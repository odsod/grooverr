//! Sees when a file in a library changes. A network disk often does not say so, and then the refresh in the night finds it.

use std::{collections::BTreeSet, path::Path};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher, event::ModifyKind};
use tokio::time::sleep;

use crate::{
    app::App,
    server::{
        error::Error,
        work::{Signal, blocking},
    },
};

/// The folders that are watched now. Without a watcher, none is.
#[derive(Debug, Default)]
pub struct Watched {
    folders: BTreeSet<String>,
    watcher: Option<RecommendedWatcher>,
}

/// Watches the folders of all libraries, if they are other ones than before.
///
/// # Errors
///
/// If the database cannot be read. A folder that cannot be watched is only a warning.
pub async fn watch(app: &App, mut watched: Watched) -> Result<Watched, Error> {
    let folders = app.db.read(super::folders).await?;
    let folders = folders
        .into_iter()
        .filter(|folder| Path::new(folder).is_dir())
        .collect::<BTreeSet<_>>();
    if folders == watched.folders {
        return Ok(watched);
    }
    let signal = app.signals.library_change.clone();
    blocking(move || {
        watched.watcher = start(&folders, signal)
            .inspect_err(|error| tracing::warn!(%error, "cannot watch the libraries: new songs show after a refresh"))
            .ok();
        watched.folders = folders;
        Ok(watched)
    })
    .await
}

fn start(folders: &BTreeSet<String>, signal: Signal) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // Without the error, a change could be lost, so it counts as one.
        if event.map_or(true, |event| is_change(event.kind)) {
            signal.wake();
        }
    })?;
    for folder in folders {
        watcher.watch(Path::new(folder), RecursiveMode::Recursive)?;
    }
    Ok(watcher)
}

/// To read a file is an event too, and so is a link to it. If they counted, each refresh would lead to the next one.
fn is_change(kind: EventKind) -> bool {
    !matches!(
        kind,
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(_))
    )
}

/// Waits until the libraries were quiet for some time, so that a pack is copied to the end, and wakes the refresh.
///
/// It also does this once after the start: what changed before the folders were watched is then found.
///
/// # Errors
///
/// Never. A worker can have one.
pub async fn wait_until_quiet(app: &App) -> Result<(), Error> {
    loop {
        tokio::select! {
            () = app.signals.library_change.woken() => {}
            () = app.signals.stop.cancelled() => return Ok(()),
            () = sleep(app.config.quiet_time) => break,
        }
    }
    app.signals.refresh.wake();
    Ok(())
}
