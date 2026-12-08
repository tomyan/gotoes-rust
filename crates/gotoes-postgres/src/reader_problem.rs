//! The delay between retries after a recoverable failure, and the record
//! of one problem: when it began and how many attempts have failed. Port
//! of `readerRetryDelay` (Go's `postgresstore/reader_error.go`) and of
//! `readerProblem` (`postgresstore/shared_reader_failure.go`). Nothing here
//! waits, and nothing but [`Timestamp::read`] reads a clock, the one it is
//! given: the caller passes the time.

use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use gotoes::{Clock, Seq};
use time::OffsetDateTime;

use crate::{Next, ReaderFailure, ReaderFailureCause, ReaderStep, TableName};

/// The delay after a problem's first failed attempt: one second. Go's
/// `readerRetryFirst` (`postgresstore/reader_error.go`), chosen, not
/// measured (founder decision 2026-10-13 gives one second doubling to one
/// minute as the example).
pub(crate) const READER_RETRY_FIRST: Duration = Duration::from_secs(1);

/// The longest delay between retries: one minute. Go's `readerRetryMax`,
/// from the same decision.
pub(crate) const READER_RETRY_MAX: Duration = Duration::from_mins(1);

/// The delay after the given failed attempt, counted from 1. Go's
/// `readerRetryDelay`.
pub(crate) fn reader_retry_delay(attempt: u32) -> Duration {
    let doublings = attempt.saturating_sub(1);
    2_u32
        .checked_pow(doublings)
        .and_then(|factor| READER_RETRY_FIRST.checked_mul(factor))
        .map_or(READER_RETRY_MAX, |delay| delay.min(READER_RETRY_MAX))
}

/// A moment read from both clocks: the wall clock, which a person reads,
/// and the monotonic clock, which measures how long a problem has lasted.
/// Go's `time.Time` from `time.Now()`, which carries both readings
/// (founder decision 29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Timestamp {
    /// The wall-clock reading.
    pub(crate) wall: OffsetDateTime,
    /// The monotonic reading.
    pub(crate) monotonic: Instant,
}

impl Timestamp {
    /// Now by `clock`, read on both of its clocks.
    pub(crate) fn read<C: Clock>(clock: &C) -> Self {
        Self {
            wall: clock.now(),
            monotonic: clock.instant(),
        }
    }
}

/// What one failed attempt carries into its [`ReaderFailure`] besides the
/// problem's own counts.
#[derive(Debug, Clone)]
pub(crate) struct FailedAttempt {
    /// The store's events table.
    pub(crate) table_name: TableName,
    /// The attempt's error.
    pub(crate) cause: ReaderFailureCause,
    /// The reader's watermark when the attempt failed; `None` while it
    /// covers no sequence.
    pub(crate) watermark: Option<Seq>,
    /// The step that failed, with the erasure run's measurement for the
    /// erase step.
    pub(crate) step: ReaderStep,
    /// What the attempt's [`ReaderFailure::next`] is.
    pub(crate) retry: Retry,
}

/// How a failed attempt's [`Next`] is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Retry {
    /// After the problem's retry delay, counted with this attempt
    /// ([`ReaderProblem::retry_delay`]): the reader and the checkpoint.
    /// Go: `readerRetryDelay(problem.backOff)`.
    BackOff,
    /// As given: the erasure's interval, or [`Next::Stopped`] for a failure
    /// retrying cannot fix.
    Then(Next),
}

/// One of the store's three problems (delivery, checkpoint or erasure):
/// when its first failed attempt ended, how many there have been, and the
/// count the retry delay is set from. Go's `readerProblem`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ReaderProblem {
    since: Option<Timestamp>,
    attempts: Option<NonZeroU32>,
    back_off: u32,
}

impl ReaderProblem {
    /// Counts a failed attempt that ended at `now` and returns its
    /// [`ReaderFailure`]. `progressed` says the attempt moved the watermark
    /// before it failed; the count the retry delay is set from then starts
    /// again at this attempt. Go's `readerProblem.record`, after which Go's
    /// caller sets `RetryIn`, `Unrecoverable` and the erasure fields; here
    /// the attempt carries them, as `retry` and `step`.
    pub(crate) fn record(
        &mut self,
        attempt: FailedAttempt,
        now: Timestamp,
        progressed: bool,
    ) -> ReaderFailure {
        let since = *self.since.get_or_insert(now);
        let count = self
            .attempts
            .map_or(NonZeroU32::MIN, |attempts| attempts.saturating_add(1));
        self.attempts = Some(count);
        if progressed {
            self.back_off = 0;
        }
        self.back_off = self.back_off.saturating_add(1);
        let next = match attempt.retry {
            Retry::BackOff => Next::RetryIn(self.retry_delay()),
            Retry::Then(next) => next,
        };
        ReaderFailure {
            table: attempt.table_name,
            cause: attempt.cause,
            watermark: attempt.watermark,
            since: since.wall,
            at: now.wall,
            attempt: count,
            step: attempt.step,
            next,
            since_instant: since.monotonic,
            at_instant: now.monotonic,
        }
    }

    /// The delay before the next attempt of the reader or the checkpoint:
    /// [`reader_retry_delay`] of the failed attempts counted since the
    /// problem began or since one moved the watermark. Go's
    /// `readerRetryDelay(problem.backOff)`.
    pub(crate) fn retry_delay(&self) -> Duration {
        reader_retry_delay(self.back_off)
    }

    /// Ends the problem, on the success that ends it: the next failed
    /// attempt is the first of a new problem. Go's owner sets the problem
    /// to its zero value.
    pub(crate) fn end(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;
