//! The shared reader's task: on each wake-up or poll, advance the
//! watermark and read the new rows into the buffer, then record a
//! checkpoint when one is due; and the task that opens a `LISTEN`
//! connection that could not be opened at start. Go: `run`,
//! `waitForWakeUp` (`shared_reader.go`) and `retryListen` at commit
//! d9c89c7. Its failures are `failure.rs`'s.

use std::ops::ControlFlow;
use std::sync::Arc;

use gotoes::Clock;
use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::Store;

/// The reader's start at `start`: what wakes it, and a recoverable
/// failure of its proof with when it ended.
pub(super) type Begun = (Waking, Option<(ReadError, Timestamp)>);
use super::failure::{FailedAdvance, Problems, Running};
use super::listening::Waking;
use crate::error::read::ReadFailure;
use crate::health::inputs::ProblemKind;
use crate::listener::{Listener, Target};
use crate::reader_problem::{Timestamp, reader_retry_delay};
use crate::shared_reader::{LIVE_POLL_INTERVAL, SharedReader};
use crate::{ConnectionSource, ReadError, StartStep};

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// Spawns the reader's task on `runtime`, and, when the `LISTEN`
    /// connection did not open at start, the task that opens it; or, when
    /// `begun` is `None` because the endpoint was down, the task that
    /// starts the reader once it is up. Go: `begin`.
    pub(super) fn spawn_reader(
        &self,
        runtime: &Handle,
        reader: Arc<SharedReader>,
        begun: Option<Begun>,
    ) -> Vec<JoinHandle<()>> {
        let Some((waking, start_failure)) = begun else {
            let store = self.handle();
            return vec![runtime.spawn(async move { store.start_when_reachable(&reader).await })];
        };
        let mut tasks = Vec::with_capacity(2);
        let Waking { wake, listener } = waking;
        // The `LISTEN` connection's task is the store's, so that `close`
        // waits for it to end, and the connection to close.
        let listening = self.listening_task(runtime, listener, &wake);
        let stop_listening = listening.as_ref().map(JoinHandle::abort_handle);
        tasks.extend(listening);
        let store = self.handle();
        tasks.push(runtime.spawn(async move {
            let running = Running {
                reader: &reader,
                wake: &wake,
                stop_listening,
            };
            store.run(&running, start_failure).await;
        }));
        tasks
    }

    /// The task that holds the `LISTEN` connection, or, when `listener`
    /// did not open, the task that opens it. Go: `retryListen`'s worker.
    fn listening_task(
        &self,
        runtime: &Handle,
        listener: Option<Listener>,
        wake: &Arc<Notify>,
    ) -> Option<JoinHandle<()>> {
        if let Some(mut listener) = listener {
            listener.task.take()
        } else {
            let target = self.listen_target(Arc::clone(wake));
            Some(runtime.spawn(listen_again(target, self.parts.clock.clone())))
        }
    }

    /// The reader's task when the endpoint was down at start: waits for it
    /// to be up, then starts the reader, opens the `LISTEN` connection,
    /// marks the reader ready and runs it. Go: `startWhenReachable`,
    /// `startup` and `listenAgainAfterStartup`.
    async fn start_when_reachable(&self, reader: &SharedReader) {
        self.endpoint().await_up().await;
        let wake = Arc::new(Notify::new());
        let Some(start_failure) = self.start_retried(reader, &wake).await else {
            return;
        };
        let listener = self.open_listener(Arc::clone(&wake)).await;
        let listening = self.listening_task(&Handle::current(), listener, &wake);
        let stop_listening = listening.as_ref().map(JoinHandle::abort_handle);
        if let Some(task) = listening {
            self.parts.shared.live.adopt(task);
        }
        reader.mark_ready();
        reader.wake_streams();
        self.health()
            .problem_ended(ProblemKind::Delivery, self.timestamp());
        let running = Running {
            reader,
            wake: &wake,
            stop_listening,
        };
        self.run(&running, start_failure).await;
    }

    /// The reader's start, a failed step reported and retried after the
    /// back-off as an advance is: what the start returned, or `None` when
    /// an unrecoverable failure ended the reader. Go: `startWhenReachable`'s
    /// loop.
    async fn start_retried(
        &self,
        reader: &SharedReader,
        wake: &Notify,
    ) -> Option<Option<(ReadError, Timestamp)>> {
        let deferred = Running {
            reader,
            wake,
            stop_listening: None,
        };
        let mut problems = Problems::default();
        loop {
            let failure = match self.start_steps(reader).await {
                Ok(start_failure) => return Some(start_failure),
                Err((step, failure)) => self.step_failure(step, failure),
            };
            let failed = FailedAdvance {
                at: self.timestamp(),
                progressed: false,
                failure,
            };
            let handled = self.handle_read_failure(&deferred, &mut problems, failed);
            if handled.await.is_break() {
                return None;
            }
        }
    }

    /// A deferred start's failed step as Go's `startup` returns it: the
    /// load's error as it is, the proof's and the prefill's after their
    /// step and the table.
    fn step_failure(&self, step: StartStep, source: ReadError) -> ReadError {
        if step == StartStep::LoadWatermark {
            return source;
        }
        ReadError::new(ReadFailure::StartStep {
            table_name: self.parts.table_name.clone(),
            step,
            source,
        })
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
        let advanced = match self.advance_to_tip(running.reader).await {
            Ok(()) => {
                problems.reads.end();
                self.health()
                    .problem_ended(ProblemKind::Delivery, self.timestamp());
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
        };
        self.report_checkpoint_lag(running.reader);
        advanced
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
