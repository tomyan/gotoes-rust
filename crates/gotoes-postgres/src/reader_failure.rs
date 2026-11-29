//! The delay between retries after a recoverable failure, and the record
//! of one problem: when it began and how many attempts have failed. Port
//! of `readerRetryDelay` (Go's `postgresstore/reader_error.go`) and of
//! `readerProblem` (`postgresstore/shared_reader_failure.go`). Nothing here
//! reads a clock or waits: the caller passes the time.

use std::time::Duration;

use time::OffsetDateTime;

use crate::{ReaderError, ReaderErrorCause, ReaderStep};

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

/// What one failed attempt carries into its [`ReaderError`] besides the
/// problem's own counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FailedAttempt {
    /// The store's events table.
    pub(crate) table: String,
    /// The attempt's error.
    pub(crate) err: ReaderErrorCause,
    /// The reader's watermark when the attempt failed.
    pub(crate) watermark: i64,
    /// The step that failed.
    pub(crate) step: ReaderStep,
}

/// One of the store's three problems (delivery, checkpoint or erasure):
/// when its first failed attempt ended, how many there have been, and the
/// count the retry delay is set from. Go's `readerProblem`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ReaderProblem {
    since: Option<OffsetDateTime>,
    attempts: u32,
    back_off: u32,
}

impl ReaderProblem {
    /// Counts a failed attempt that ended at `now` and returns its
    /// [`ReaderError`], with `retry_in` zero, no erasure measurement and
    /// `unrecoverable` false: the caller sets those. `progressed` says the
    /// attempt moved the watermark before it failed; the count the retry
    /// delay is set from then starts again at this attempt. Go's
    /// `readerProblem.record`.
    pub(crate) fn record(
        &mut self,
        attempt: FailedAttempt,
        now: OffsetDateTime,
        progressed: bool,
    ) -> ReaderError {
        let since = *self.since.get_or_insert(now);
        self.attempts = self.attempts.saturating_add(1);
        if progressed {
            self.back_off = 0;
        }
        self.back_off = self.back_off.saturating_add(1);
        ReaderError {
            table: attempt.table,
            err: attempt.err,
            watermark: attempt.watermark,
            since,
            at: now,
            attempt: self.attempts,
            retry_in: Duration::ZERO,
            step: attempt.step,
            erasure_overdue: Duration::ZERO,
            erasure_overdue_unknown: false,
            erasure_overdue_previous: Duration::ZERO,
            unrecoverable: false,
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
