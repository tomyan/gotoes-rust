//! The shared reader's task: on each wake-up or poll, advance the
//! watermark and read the new rows into the buffer, then record a
//! checkpoint when one is due; and the task that opens a `LISTEN`
//! connection that could not be opened at start. Go: `run`,
//! `waitForWakeUp` (`shared_reader.go`) and `retryListen` at commit
//! d9c89c7. Its failures are `failure.rs`'s.

use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use gotoes::Clock;
use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::Store;
use super::failure::{FailedAdvance, Problems, Running};
use super::start::Waking;
use crate::listener::{Listener, Target};
use crate::reader_problem::{Timestamp, reader_retry_delay};
use crate::reader_reports::Reports;
use crate::shared_reader::SharedReader;
use crate::{ConnectionSource, ReadError};

/// How often the reader looks at the table when no notification arrives:
/// the fallback when one is missed or the listener is reconnecting. Go:
/// `livePollInterval`, chosen, not measured. It is a wait on Tokio's
/// timer, not on the store's clock: it is the reader's cadence, not a time
/// the application reads.
pub(crate) const LIVE_POLL_INTERVAL: Duration = Duration::from_millis(100);

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// Spawns the reader's task on `runtime`, and, when the `LISTEN`
    /// connection did not open at start, the task that opens it. Go:
    /// `begin`.
    pub(super) fn spawn_reader(
        &self,
        runtime: &Handle,
        reader: Arc<SharedReader>,
        waking: Waking,
        start_failure: Option<(ReadError, Timestamp)>,
    ) -> Vec<JoinHandle<()>> {
        let mut tasks = Vec::with_capacity(2);
        let Waking { wake, listener } = waking;
        // The `LISTEN` connection's task is the store's, so that `close`
        // waits for it to end, and the connection to close.
        let listening = if let Some(mut listener) = listener {
            listener.task.take()
        } else {
            let target = self.listen_target(Arc::clone(&wake));
            Some(runtime.spawn(listen_again(target, self.parts.clock.clone())))
        };
        let stop_listening = listening.as_ref().map(JoinHandle::abort_handle);
        tasks.extend(listening);
        let store = self.handle();
        tasks.push(runtime.spawn(async move {
            let reports = Reports;
            let running = Running {
                reader: &reader,
                wake: &wake,
                stop_listening,
                reports: &reports,
            };
            store.run(&running, start_failure).await;
        }));
        tasks
    }

    /// The reader's loop, until the task is dropped or an unrecoverable
    /// failure ends the reader. A recoverable failure of the proof at
    /// start is handled first, as the first failed attempt. Go: `run`.
    async fn run(&self, running: &Running<'_>, start_failure: Option<(ReadError, Timestamp)>) {
        let mut problems = Problems::default();
        if let Some((failure, at)) = start_failure {
            let failed = FailedAdvance {
                failure,
                at,
                progressed: false,
            };
            let handled = self
                .handle_read_failure(running, &mut problems, failed)
                .await;
            if handled.is_break() {
                return;
            }
        }
        loop {
            if self.advance(running, &mut problems).await.is_break() {
                return;
            }
            wait_for_wake_up(running.wake).await;
        }
    }

    /// One advance to the tip, then, when it succeeded, the checkpoint if
    /// one is due; a failed advance is handled, which waits out a
    /// recoverable one's back-off. `Break` when the reader has ended. Go:
    /// the body of `run`'s loop before its wait.
    async fn advance(&self, running: &Running<'_>, problems: &mut Problems) -> ControlFlow<()> {
        let from = running.reader.current();
        match self.advance_to_tip(running.reader).await {
            Ok(()) => {
                problems.reads.end();
                self.checkpoint_if_due(running, problems).await
            }
            Err(failure) => {
                let failed = FailedAdvance {
                    at: self.timestamp(),
                    progressed: running.reader.current() > from,
                    failure: failure.into_read_error(),
                };
                self.handle_read_failure(running, problems, failed).await
            }
        }
    }
}

/// Waits for a notification or the poll interval. Go: `waitForWakeUp`,
/// whose drain of queued notifications is `Notify`'s single permit.
async fn wait_for_wake_up(wake: &Notify) {
    tokio::select! {
        () = wake.notified() => {}
        () = tokio::time::sleep(LIVE_POLL_INTERVAL) => {}
    }
}

/// Opens the `LISTEN` connection that could not be opened at start, trying
/// again 1 s later, doubling to a minute, each wait on the store's clock,
/// until it opens; then keeps it on this task, which wakes the reader
/// through the target. Go: `retryListen` on `readerRetryDelay`.
async fn listen_again(target: Target, clock: impl Clock) {
    let mut attempt = 1;
    loop {
        clock.sleep(reader_retry_delay(attempt)).await;
        // Go warns of the failure at start and of none of its retries.
        let _failure = Listener::listen(target.clone()).await;
        attempt += 1;
    }
}

#[cfg(test)]
mod tests;
