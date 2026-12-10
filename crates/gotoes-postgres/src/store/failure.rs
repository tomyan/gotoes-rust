//! The shared reader's failures: each failed attempt of an advance or of
//! the checkpoint is recorded on its problem and reported; a recoverable
//! one is tried again after its back-off, on the store's clock, and an
//! unrecoverable one ends the reader. Go: `handleReadFailure`,
//! `checkpointIfDue`, `stopIfUnrecoverable`, `waitForRetry` and `fail`
//! (`shared_reader_failure.go`) at commit d9c89c7.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use gotoes::Clock;
use tokio::sync::Notify;
use tokio::task::AbortHandle;

use super::Store;
use crate::error::read::ReadFailure;
use crate::error_class::is_unrecoverable_read;
use crate::health::inputs::ProblemKind;
use crate::reader_problem::{FailedAttempt, ReaderProblem, Retry};
use crate::shared_reader::SharedReader;
use crate::timestamp::Timestamp;
use crate::{ConnectionSource, Next, ReadError, ReaderFailure, ReaderFailureCause, ReaderStep};

/// What the running reader acts through: its state, what wakes it, the
/// `LISTEN` connection's task, which an unrecoverable failure stops.
pub(super) struct Running<'a> {
    pub(super) reader: &'a SharedReader,
    pub(super) wake: &'a Notify,
    pub(super) stop_listening: Option<AbortHandle>,
}

/// A failed advance: its failure, when it ended, and whether it moved the
/// watermark before it failed.
pub(super) struct FailedAdvance {
    pub(super) failure: ReadError,
    pub(super) at: Timestamp,
    pub(super) progressed: bool,
}

/// The reader's two problems, and when the checkpoint may next be tried.
/// Go: the reader's `reads` and its fields `checkpoints` and
/// `checkpointRetryAt`.
#[derive(Debug, Default)]
pub(super) struct Problems {
    /// The delivery problem: failed advances.
    pub(super) reads: ReaderProblem,
    /// The checkpoint problem: failed checks of the checkpoint.
    checkpoints: ReaderProblem,
    /// When the checkpoint may next be tried, on the clock's monotonic
    /// time.
    checkpoint_retry: RetryAt,
}

/// When the checkpoint may next be tried. Go: `checkpointRetryAt`, whose
/// zero value is "now".
#[derive(Debug, Default, Clone, Copy)]
enum RetryAt {
    #[default]
    Now,
    At(Instant),
    /// A retry time past `Instant`'s range: the longest back-off is a
    /// minute, so it does not arise.
    Never,
}

/// The cause a report carries: the failure's text and the failure itself.
fn cause_of(failure: &ReadError) -> ReaderFailureCause {
    ReaderFailureCause::new(failure.to_string(), failure.clone())
}

/// How a failure's report says what follows: the back-off, or nothing.
fn retry_of(failure: &ReadError) -> Retry {
    if is_unrecoverable_read(failure) {
        Retry::Then(Next::Stopped)
    } else {
        Retry::BackOff
    }
}

impl<S: ConnectionSource, C: Clock> Store<S, C> {
    /// The attempt that failed with `failure` at `step`, for its problem's
    /// record.
    fn failed_attempt(
        &self,
        reader: &SharedReader,
        failure: &ReadError,
        step: ReaderStep,
    ) -> FailedAttempt {
        FailedAttempt {
            table_name: self.parts.table_name.clone(),
            cause: cause_of(failure),
            watermark: reader.current(),
            step,
            retry: retry_of(failure),
        }
    }

    /// Records a failed advance and reports it; ends the reader on an
    /// unrecoverable failure, and otherwise waits out the back-off. `Break`
    /// when the reader has ended. Go: `handleReadFailure`.
    pub(super) async fn handle_read_failure(
        &self,
        running: &Running<'_>,
        problems: &mut Problems,
        failed: FailedAdvance,
    ) -> ControlFlow<()> {
        let FailedAdvance {
            failure,
            at,
            progressed,
        } = failed;
        let attempt = self.failed_attempt(running.reader, &failure, failure.reader_step());
        let report = problems.reads.record(attempt, at, progressed);
        self.health().problem_failed(&report, self.timestamp());
        if let Next::RetryIn(delay) = report.next {
            self.report(report).await;
            self.wait_for_retry(running.wake, delay).await;
            return ControlFlow::Continue(());
        }
        self.stop(running, failure, report).await
    }

    /// Records the watermark checkpoint when one is due and the last
    /// failed attempt's back-off has passed. A failure is recorded and
    /// reported; a recoverable one sets the next back-off and reads go on,
    /// and an unrecoverable one ends the reader (`Break`). Go:
    /// `checkpointIfDue` on a writable store.
    pub(super) async fn checkpoint_if_due(
        &self,
        running: &Running<'_>,
        problems: &mut Problems,
    ) -> ControlFlow<()> {
        let Some(proven) = running.reader.current() else {
            return ControlFlow::Continue(());
        };
        let not_yet = match problems.checkpoint_retry {
            RetryAt::Now => false,
            RetryAt::At(retry_at) => self.parts.clock.instant() < retry_at,
            RetryAt::Never => true,
        };
        if not_yet {
            return ControlFlow::Continue(());
        }
        let checked = self
            .record_watermark_if_due(proven, &|| self.timestamp())
            .await;
        let Err(error) = checked else {
            problems.checkpoints.end();
            problems.checkpoint_retry = RetryAt::Now;
            self.health()
                .problem_ended(ProblemKind::Checkpoint, self.timestamp());
            return ControlFlow::Continue(());
        };
        let failure = ReadError::new(ReadFailure::Checkpoint(error));
        let at = self.timestamp();
        let attempt = self.failed_attempt(running.reader, &failure, ReaderStep::Checkpoint);
        let report = problems.checkpoints.record(attempt, at, false);
        self.health().problem_failed(&report, self.timestamp());
        let Next::RetryIn(delay) = report.next else {
            return self.stop(running, failure, report).await;
        };
        problems.checkpoint_retry = at
            .monotonic
            .checked_add(delay)
            .map_or(RetryAt::Never, RetryAt::At);
        self.report(report).await;
        ControlFlow::Continue(())
    }

    /// Ends the reader on `failure`: its failure is set, the store's
    /// health is `Failed` with `reader_stopped`, every waiting stream is
    /// woken to yield the failure, and the `LISTEN` connection closes; then
    /// `report` is reported. The health is recorded before the streams
    /// wake, so a consumer that asks for it on the failure sees it. Go:
    /// `stopIfUnrecoverable` and `fail`.
    async fn stop(
        &self,
        running: &Running<'_>,
        failure: ReadError,
        report: ReaderFailure,
    ) -> ControlFlow<()> {
        running
            .reader
            .fail(&self.parts.table_name, failure, |stopped| {
                self.health()
                    .reader_stopped(stopped.to_string(), self.timestamp());
            });
        if let Some(listening) = &running.stop_listening {
            listening.abort();
        }
        self.report(report).await;
        ControlFlow::Break(())
    }

    /// Hands `report` to the reader failure handler and returns once the
    /// call has; with no handler, drops it. Go: `report`.
    pub(super) async fn report(&self, report: ReaderFailure) {
        self.parts.shared.reader_failure_handler.call(report).await;
    }

    /// Waits `delay` on the store's clock. A wake-up that comes meanwhile
    /// is dropped: the retry reads everything it announced. Go:
    /// `waitForRetry`.
    async fn wait_for_retry(&self, wake: &Notify, delay: Duration) {
        self.parts.clock.sleep(delay).await;
        // Polled once, so that a wake-up stored during the wait is taken.
        let _stored = tokio::time::timeout(Duration::ZERO, wake.notified()).await;
    }
}
