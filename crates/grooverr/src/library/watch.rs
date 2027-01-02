//! Sees when a file in a song folder changes. A network disk often does not say so, and then the refresh in the night finds it.

use std::path::PathBuf;

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher, event::ModifyKind};
use tokio::time::sleep;

use crate::{
    app::App,
    server::{
        error::Error,
        work::{Signal, blocking},
    },
    song_folder,
};

/// What looks at the directories of the song folders.
#[derive(Debug)]
pub struct Watched {
    directories: Vec<PathBuf>,
    _watcher: Option<RecommendedWatcher>,
}

/// Watches the directories of all song folders. One whose disk is not there is left out, so when it comes back, it is watched again.
///
/// # Errors
///
/// If the database cannot be read.
pub async fn watch(app: &App, watched: Option<Watched>) -> Result<Watched, Error> {
    let all = app.db.read(song_folder::directories).await?;
    let signal = app.signals.folder_change.clone();
    blocking(move || {
        let directories = all.into_iter().map(|(_, directory)| directory);
        let directories = directories.filter(|directory| directory.is_dir());
        let directories = directories.collect::<Vec<_>>();
        if let Some(watched) = watched.filter(|watched| watched.directories == directories) {
            return Ok(watched);
        }
        let started = start(&directories, signal).inspect_err(
            |error| tracing::warn!(%error, "cannot watch the song folders: new songs show after a refresh"),
        );
        Ok(Watched {
            directories,
            _watcher: started.ok(),
        })
    })
    .await
}

fn start(directories: &[PathBuf], signal: Signal) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // Without the error, a change could be lost, so it counts as one.
        if event.map_or(true, |event| is_change(event.kind)) {
            signal.wake();
        }
    })?;
    for directory in directories {
        watcher.watch(directory, RecursiveMode::Recursive)?;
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

/// Waits until all song folders were quiet for some time, so that a pack is copied to the end, and wakes the refresh.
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
