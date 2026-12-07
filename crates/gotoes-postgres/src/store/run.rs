//! The shared reader's task: on each wake-up or poll, advance the
//! watermark and read the new rows into the buffer, then record a
//! checkpoint when one is due; and the task that opens a `LISTEN`
//! connection that could not be opened at start. Go: `run`,
//! `waitForWakeUp`, `checkpointIfDue` (`shared_reader.go`,
//! `shared_reader_failure.go`) and `retryListen` at commit d9c89c7, less
//! the reports to `OnReaderError` and `Health` (slice E6).

use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use gotoes::Clock;
use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::PostgresStore;
use super::start::Waking;
use crate::error::read::ReadFailure;
use crate::error_class::is_unrecoverable_read;
use crate::listener::{Listener, Target};
use crate::reader_problem::reader_retry_delay;
use crate::shared_reader::SharedReader;
use crate::{ConnectionSource, ReadError};

/// How often the reader looks at the table when no notification arrives:
/// the fallback when one is missed or the listener is reconnecting. Go:
/// `livePollInterval`, chosen, not measured. It is a wait on Tokio's
/// timer, not on the store's clock: it is the reader's cadence, not a time
/// the application reads.
pub(crate) const LIVE_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The failed attempts of one problem since it began or since one moved the
/// watermark before it failed, and when the next attempt may be made. Go:
/// `readerProblem`'s `backOff` and `checkpointRetryAt`.
#[derive(Debug, Default)]
struct Problem {
    attempts: u32,
    retry_at: Option<Instant>,
}

impl Problem {
    /// Records a failed attempt and returns the wait before the next; an
    /// attempt that `progressed`, moving the watermark before it failed,
    /// starts the count again, so a reader still making progress tries
    /// again after the first wait. Go: `readerProblem.record`.
    fn failed(&mut self, progressed: bool) -> Duration {
        if progressed {
            self.attempts = 0;
        }
        self.attempts = self.attempts.saturating_add(1);
        let delay = reader_retry_delay(self.attempts);
        self.retry_at = Some(Instant::now() + delay);
        delay
    }

    /// Whether the next attempt may be made now.
    fn due(&self) -> bool {
        self.retry_at
            .is_none_or(|retry_at| Instant::now() >= retry_at)
    }
}

impl<S, C> PostgresStore<S, C>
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
        start_failed: bool,
    ) -> Vec<JoinHandle<()>> {
        let mut tasks = Vec::with_capacity(2);
        let Waking { wake, listener } = waking;
        // The `LISTEN` connection's task is the store's, so that `close`
        // waits for it to end, and the connection to close.
        let listening = if let Some(mut listener) = listener {
            listener.task.take()
        } else {
            let target = self.listen_target(Arc::clone(&wake));
            Some(runtime.spawn(listen_again(target)))
        };
        let stop_listening = listening.as_ref().map(JoinHandle::abort_handle);
        tasks.extend(listening);
        let store = self.handle();
        tasks.push(runtime.spawn(async move {
            store.run(&reader, &wake, start_failed).await;
            // The reader failed for good: its `LISTEN` connection closes,
            // as Go's `fail` closes it.
            if let Some(listening) = stop_listening {
                listening.abort();
            }
        }));
        tasks
    }

    /// The reader's loop, until the task is dropped or an unrecoverable
    /// failure ends the reader. Go: `run`.
    async fn run(&self, reader: &SharedReader, wake: &Notify, start_failed: bool) {
        let mut reads = Problem::default();
        let mut checkpoints = Problem::default();
        if start_failed {
            tokio::time::sleep(reads.failed(false)).await;
        }
        loop {
            // After a failed advance and its back-off, as after a success,
            // the reader waits for the next wake-up. Go: `run`.
            if self
                .advance(reader, &mut reads, &mut checkpoints)
                .await
                .is_break()
            {
                return;
            }
            wait_for_wake_up(wake).await;
        }
    }

    /// One advance to the tip, then, when it succeeded, the checkpoint if
    /// one is due. After a recoverable failure, waits out its back-off.
    /// `Break` when an unrecoverable failure ended the reader. Go: the
    /// advance of `run`, `handleReadFailure` and `checkpointIfDue`.
    async fn advance(
        &self,
        reader: &SharedReader,
        reads: &mut Problem,
        checkpoints: &mut Problem,
    ) -> ControlFlow<()> {
        let from = reader.current();
        let Err(failure) = self.advance_to_tip(reader).await else {
            *reads = Problem::default();
            return match self.checkpoint_if_due(reader, checkpoints).await {
                Ok(()) => ControlFlow::Continue(()),
                Err(failure) => {
                    reader.fail(&self.parts.table_name, failure);
                    ControlFlow::Break(())
                }
            };
        };
        let failure = failure.into_read_error();
        if is_unrecoverable_read(&failure) {
            reader.fail(&self.parts.table_name, failure);
            return ControlFlow::Break(());
        }
        tokio::time::sleep(reads.failed(reader.current() > from)).await;
        ControlFlow::Continue(())
    }

    /// Records the watermark checkpoint when one is due and the last failed
    /// write's back-off has passed. A failure that is not unrecoverable is
    /// tried again after its back-off; an unrecoverable one is returned,
    /// and ends the reader. Go: `checkpointIfDue` on a writable store.
    async fn checkpoint_if_due(
        &self,
        reader: &SharedReader,
        checkpoints: &mut Problem,
    ) -> Result<(), ReadError> {
        let Some(proven) = reader.current() else {
            return Ok(());
        };
        if !checkpoints.due() {
            return Ok(());
        }
        match self
            .record_watermark_if_due(proven, &|| self.timestamp())
            .await
        {
            Ok(()) => {
                *checkpoints = Problem::default();
                Ok(())
            }
            Err(error) => {
                let failure = ReadError::new(ReadFailure::Checkpoint(error));
                if is_unrecoverable_read(&failure) {
                    return Err(failure);
                }
                checkpoints.failed(false);
                Ok(())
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
/// again 1 s later, doubling to a minute, until it opens; then keeps it on
/// this task, which wakes the reader through the target. Go: `retryListen`
/// on `readerRetryDelay`.
async fn listen_again(target: Target) {
    let mut attempt = 1;
    loop {
        tokio::time::sleep(reader_retry_delay(attempt)).await;
        // Go warns of the failure at start and of none of its retries.
        let _failure = Listener::listen(target.clone()).await;
        attempt += 1;
    }
}

#[cfg(test)]
mod tests;
