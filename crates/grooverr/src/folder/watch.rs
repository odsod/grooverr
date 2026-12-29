//! Sees when a file in a folder changes. A network disk often does not say so, and then the refresh in the night finds it.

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

/// The directories that are watched now. Without a watcher, none is.
#[derive(Debug, Default)]
pub struct Watched {
    directories: BTreeSet<String>,
    watcher: Option<RecommendedWatcher>,
}

/// Watches the directories of all folders, if they are other ones than before.
///
/// # Errors
///
/// If the database cannot be read. A directory that cannot be watched is only a warning.
pub async fn watch(app: &App, mut watched: Watched) -> Result<Watched, Error> {
    let directories = app.db.read(super::directories).await?;
    let directories = directories
        .into_iter()
        .filter(|directory| Path::new(directory).is_dir())
        .collect::<BTreeSet<_>>();
    if directories == watched.directories {
        return Ok(watched);
    }
    let signal = app.signals.folder_change.clone();
    blocking(move || {
        watched.watcher = start(&directories, signal)
            .inspect_err(|error| tracing::warn!(%error, "cannot watch the folders: new songs show after a refresh"))
            .ok();
        watched.directories = directories;
        Ok(watched)
    })
    .await
}

fn start(directories: &BTreeSet<String>, signal: Signal) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // Without the error, a change could be lost, so it counts as one.
        if event.map_or(true, |event| is_change(event.kind)) {
            signal.wake();
        }
    })?;
    for directory in directories {
        watcher.watch(Path::new(directory), RecursiveMode::Recursive)?;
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

/// Waits until the folders were quiet for some time, so that a pack is copied to the end, and wakes the refresh.
///
/// It also does this once after the start: what changed before the directories were watched is then found.
pub async fn wait_until_quiet(app: &App) {
    loop {
        tokio::select! {
            () = app.signals.folder_change.woken() => {}
            () = app.signals.stop.cancelled() => return,
            () = sleep(app.config.quiet_time) => break,
        }
    }
    app.signals.refresh.wake();
}
