//! Work in the background (ADR-0028). No other code starts a task that lives longer than its call.

use std::{collections::HashMap, panic::AssertUnwindSafe, sync::Arc, time::Duration};

use futures_util::FutureExt;
use grooverr_proto::v1::{Problem, problem::Reason};
use rusqlite::Transaction;
use tokio::{
    sync::{Notify, watch},
    task::JoinHandle,
    time::sleep,
};
use tokio_util::sync::CancellationToken;

use crate::server::{
    call::error_of_panic,
    caller::Caller,
    database::Db,
    error::{self, Error},
    problems,
};

/// Wakes the workers, and tells them to stop. A clone wakes the same ones.
#[derive(Debug, Clone)]
pub struct Signals {
    /// The folders must be read again.
    pub refresh: Signal,
    /// A file in a folder changed. The refresh waits until the folder is quiet.
    pub folder_change: Signal,
    /// The folders of the players, and those for playlists and courses, must be read again.
    pub small_folders: Signal,
    /// There is a download to do.
    pub downloads: Signal,
    /// A song may have no measurement of its sync.
    pub measurement: Signal,
    /// The catalogue may need to be made again.
    pub catalogue: Signal,
    /// The records of a play changed.
    pub plays: Signal,
    /// One signal for each site worker, by the path of the site.
    pub sites: HashMap<String, Signal>,
    /// The server stops. A worker looks at it after each small step.
    pub stop: CancellationToken,
}

impl Default for Signals {
    fn default() -> Self {
        Self {
            refresh: Signal::default(),
            folder_change: Signal::default(),
            small_folders: Signal::default(),
            downloads: Signal::default(),
            measurement: Signal::default(),
            catalogue: Signal::default(),
            plays: Signal::default(),
            sites: grooverr_sites::sites()
                .map(|info| (info.path(), Signal::default()))
                .collect(),
            stop: CancellationToken::new(),
        }
    }
}

impl Signals {
    /// Wakes the worker of the site with this path.
    pub fn wake_site(&self, path: &str) {
        if let Some(signal) = self.sites.get(path) {
            signal.wake();
        }
    }
}

/// Wakes one worker. It has nothing in it: the worker looks for itself what there is to do.
#[derive(Debug, Clone, Default)]
pub struct Signal(Arc<Notify>);

impl Signal {
    /// Wakes the worker. During its work, this leads to one more round, and ten times also to one.
    pub fn wake(&self) {
        self.0.notify_one();
    }

    /// Waits until somebody wakes it, or did since the last time.
    pub async fn woken(&self) {
        self.0.notified().await;
    }
}

/// How far a round of work is. The work reports it, and does not know if somebody listens.
#[derive(Debug, Default)]
pub struct Progress(watch::Sender<Done>);

/// What a round has done until now.
#[derive(Debug, Clone, Default)]
pub struct Done {
    /// There is something to do. Before that, the round only looked.
    pub started: bool,
    /// Somebody asked for it.
    pub requested: bool,
    /// How many are done.
    pub count: usize,
    /// How many there are to do, if it is known.
    pub total: Option<usize>,
}

impl Progress {
    /// There is something to do.
    pub fn start(&self, requested: bool) {
        self.0.send_modify(|done| {
            done.started = true;
            done.requested |= requested;
        });
    }

    /// Now it is known how many there are to do.
    pub fn set_total(&self, total: usize) {
        self.0.send_modify(|done| done.total = Some(total));
    }

    /// So many more are done.
    pub fn add(&self, count: usize) {
        self.0.send_modify(|done| done.count += count);
    }

    /// What is done now.
    #[must_use]
    pub fn done(&self) -> Done {
        self.0.borrow().clone()
    }

    /// Tells of each change from now on.
    #[must_use]
    pub fn listen(&self) -> watch::Receiver<Done> {
        self.0.subscribe()
    }
}

/// What came of a round of work.
#[derive(Debug)]
pub struct Outcome {
    /// How it ended.
    pub end: End,
    /// What it did to the songs of the library, if it reads them.
    pub songs: Option<Songs>,
    /// When there is something to do again, without a signal.
    pub next: Option<Duration>,
}

/// How a round of work ended.
#[derive(Debug)]
pub enum End {
    /// Nothing is left to do.
    Done,
    /// It could not be done, or not all of it.
    Failed(Vec<Problem>),
    /// The server stops. The next start goes on with what is left.
    Stopped,
}

/// How many songs of the library a round found new, changed or gone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Songs {
    /// They came into the library.
    pub new: usize,
    /// They had other files before.
    pub changed: usize,
    /// They are gone.
    pub deleted: usize,
}

/// Runs slow work with files or SQL on a thread for it, and not on one that answers calls.
///
/// # Errors
///
/// The error of `work`, or `INTERNAL` after a panic.
pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => done,
        Err(stopped) => Err(error::internal(&stopped)),
    }
}

/// Starts a worker, which works once at the start, then each time that it is woken, and also after the time that `work`
/// gives back.
///
/// After an error or a panic it waits for `restart_after` and works again. Until a round is good, the server has a problem. An
/// error counts as a panic does, because a panic in [`blocking`] is one.
pub fn start_worker<F: Future<Output = Result<Option<Duration>, Error>> + Send>(
    name: &'static str,
    signal: Signal,
    stop: CancellationToken,
    restart_after: Duration,
    db: Db,
    work: impl Fn() -> F + Send + Sync + 'static,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        // One can be left from the last time that the server ran.
        let mut has_problem = true;
        while !stop.is_cancelled() {
            let done = AssertUnwindSafe(work()).catch_unwind().await;
            let done = done.unwrap_or_else(|panic| Err(error_of_panic(&*panic)));
            if let Err(error) = &done {
                tracing::error!(worker = name, %error, "a worker failed");
            }
            if done.is_err() || has_problem {
                has_problem = done.is_err();
                set_problem(&db, name, has_problem).await;
            }
            let wait = done.unwrap_or(Some(restart_after));
            tokio::select! {
                () = stop.cancelled() => {}
                () = sleep(wait.unwrap_or_default()), if wait.is_some() => {}
                () = signal.woken() => {}
            }
        }
    })
}

async fn set_problem(db: &Db, worker: &str, failed: bool) {
    let what = format!(
        "The work in the background for `{worker}` failed. Grooverr tries it again. The log has more."
    );
    let problem = failed.then(|| problems::new(Reason::UNEXPECTED, what));
    let key = format!("worker/{worker}");
    let set = move |tx: &Transaction<'_>, _: &mut _| problems::set(tx, &key, problem.as_slice());
    if let Err(error) = db.write(&Caller::server(), set).await {
        tracing::warn!(worker, %error, "cannot record the problem of a worker");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::{sync::Semaphore, time::timeout};

    use super::*;
    use crate::server::schema::Schema;

    const LIMIT: Duration = Duration::from_secs(5);

    /// A worker that says when a round starts, and waits until it may end it.
    struct Rounds {
        started: Arc<Semaphore>,
        may_end: Arc<Semaphore>,
        signal: Signal,
        stop: CancellationToken,
        worker: JoinHandle<()>,
        _folder: tempfile::TempDir,
    }

    fn start(panics: usize) -> Rounds {
        let (started, may_end) = (Arc::new(Semaphore::new(0)), Arc::new(Semaphore::new(0)));
        let (signal, stop) = (Signal::default(), CancellationToken::new());
        let round = Arc::new(AtomicUsize::new(0));
        let work = {
            let (started, may_end) = (Arc::clone(&started), Arc::clone(&may_end));
            move || {
                let (started, may_end, round) = (
                    Arc::clone(&started),
                    Arc::clone(&may_end),
                    Arc::clone(&round),
                );
                async move {
                    started.add_permits(1);
                    may_end.acquire().await.unwrap().forget();
                    assert!(
                        round.fetch_add(1, Ordering::Relaxed) >= panics,
                        "on purpose"
                    );
                    Ok(None)
                }
            }
        };
        let folder = tempfile::tempdir().unwrap();
        let db = Db::open(folder.path(), Arc::new(Schema::load().unwrap())).unwrap();
        let worker = start_worker(
            "test",
            signal.clone(),
            stop.clone(),
            Duration::ZERO,
            db,
            work,
        );
        Rounds {
            started,
            may_end,
            signal,
            stop,
            worker,
            _folder: folder,
        }
    }

    impl Rounds {
        async fn started(&self) {
            timeout(LIMIT, self.started.acquire())
                .await
                .unwrap()
                .unwrap()
                .forget();
        }
    }

    #[tokio::test]
    async fn many_signals_during_the_work_are_one_more_round() {
        let rounds = start(0);
        rounds.started().await;
        for _ in 0..10 {
            rounds.signal.wake();
        }
        rounds.may_end.add_permits(10);
        rounds.started().await;
        rounds.stop.cancel();
        timeout(LIMIT, rounds.worker).await.unwrap().unwrap();
        assert_eq!(rounds.started.available_permits(), 0);
    }

    #[tokio::test]
    async fn a_panic_is_not_the_end() {
        let rounds = start(1);
        rounds.may_end.add_permits(10);
        rounds.started().await;
        rounds.started().await;
        rounds.stop.cancel();
        timeout(LIMIT, rounds.worker).await.unwrap().unwrap();
    }
}
