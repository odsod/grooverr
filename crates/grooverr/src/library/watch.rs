//! Sees when a file in the library changes. A network disk often does not say so, and then the refresh in the night finds it.

use std::path::Path;

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher, event::ModifyKind};
use tokio::time::sleep;

use crate::{
    app::App,
    server::work::{Signal, blocking},
};

/// Watches the directory of the library, if nobody does yet. Nothing does if its disk is not there, so when it comes back, it is
/// watched again.
pub async fn watch(app: &App, watcher: Option<RecommendedWatcher>) -> Option<RecommendedWatcher> {
    let directory = app.config.packs_dir.clone();
    let signal = app.signals.folder_change.clone();
    let watcher = blocking(move || {
        if !directory.is_dir() {
            return Ok(None);
        }
        if watcher.is_some() {
            return Ok(watcher);
        }
        let watcher = start(&directory, signal);
        Ok(watcher
            .inspect_err(|error| tracing::warn!(%error, "cannot watch the library: new songs show after a refresh"))
            .ok())
    });
    watcher.await.ok().flatten()
}

fn start(directory: &Path, signal: Signal) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // Without the error, a change could be lost, so it counts as one.
        if event.map_or(true, |event| is_change(event.kind)) {
            signal.wake();
        }
    })?;
    watcher.watch(directory, RecursiveMode::Recursive)?;
    Ok(watcher)
}

/// To read a file is an event too, and so is a link to it. If they counted, each refresh would lead to the next one.
fn is_change(kind: EventKind) -> bool {
    !matches!(
        kind,
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(_))
    )
}

/// Waits until the library was quiet for some time, so that a pack is copied to the end, and wakes the refresh.
///
/// It also does this once after the start: what changed before it was watched is then found.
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
