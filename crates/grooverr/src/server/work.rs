//! Work in the background (ADR-0028). No other code starts a task that lives longer than its call.

use std::{panic::AssertUnwindSafe, sync::Arc, time::Duration};

use futures_util::FutureExt;
use tokio::{sync::Notify, task::JoinHandle, time::sleep};
use tokio_util::sync::CancellationToken;

use crate::server::{
    call::error_of_panic,
    error::{self, Error},
};

/// Wakes the workers, and tells them to stop. A clone wakes the same ones.
#[derive(Debug, Clone, Default)]
pub struct Signals {
    /// The libraries must be read again.
    pub refresh: Signal,
    /// A file in a library changed. The refresh waits until the folder is quiet.
    pub library_change: Signal,
    /// The folders of the players, and those for playlists and courses, must be read again.
    pub small_folders: Signal,
    /// Something changed that can change what is in a projection.
    pub projections: Signal,
    /// There is a download to do.
    pub downloads: Signal,
    /// The server stops. A worker looks at it after each small step.
    pub stop: CancellationToken,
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

/// Starts a worker, which works once at the start, then each time that it is woken, and also after the time that `again`
/// gives.
///
/// After an error or a panic it waits for `restart_after` and works again.
pub fn start_worker<F: Future<Output = Result<(), Error>> + Send>(
    name: &'static str,
    signal: Signal,
    stop: CancellationToken,
    restart_after: Duration,
    again: impl Fn() -> Option<Duration> + Send + 'static,
    work: impl Fn() -> F + Send + Sync + 'static,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        while !stop.is_cancelled() {
            let wait = match AssertUnwindSafe(work()).catch_unwind().await {
                Ok(Ok(())) => again(),
                Ok(Err(error)) => {
                    tracing::error!(worker = name, %error, "a worker had an error");
                    Some(restart_after)
                }
                Err(panic) => {
                    tracing::error!(worker = name, error = %error_of_panic(&*panic), "a worker had a fault");
                    Some(restart_after)
                }
            };
            tokio::select! {
                () = stop.cancelled() => {}
                () = sleep(wait.unwrap_or_default()), if wait.is_some() => {}
                () = signal.woken() => {}
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::{sync::Semaphore, time::timeout};

    use super::*;

    const LIMIT: Duration = Duration::from_secs(5);

    /// A worker that says when a round starts, and waits until it may end it.
    struct Rounds {
        started: Arc<Semaphore>,
        may_end: Arc<Semaphore>,
        signal: Signal,
        stop: CancellationToken,
        worker: JoinHandle<()>,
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
                    Ok(())
                }
            }
        };
        let worker = start_worker(
            "test",
            signal.clone(),
            stop.clone(),
            Duration::ZERO,
            || None,
            work,
        );
        Rounds {
            started,
            may_end,
            signal,
            stop,
            worker,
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
