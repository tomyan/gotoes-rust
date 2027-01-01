//! What a started store reports when an attempt of its shared reader, its
//! watermark checkpoint or its time-based erasure fails. Port of the types
//! of Go's `postgresstore/reader_error.go`, with Go's zero values and flags
//! replaced by [`Next`] and [`ErasureReport`] (idiom finding E-3), and Go's
//! `ReaderError` named [`ReaderFailure`] (founder decision 30).

use std::fmt;
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use gotoes::Seq;
use time::OffsetDateTime;

pub use cause::ReaderFailureCause;

use crate::{LogLevel, TableName};

mod cause;
#[cfg(test)]
pub(crate) mod golden_tests;
#[cfg(test)]
mod tests;

/// One failed attempt of a started store's shared reader to advance its
/// watermark and read the new rows, or to record its watermark checkpoint,
/// or one failed run of the store's time-based erasure.
///
/// The store has three problems. The delivery problem is every failed
/// advance, at the read or the fill step, from the first failure until an
/// advance succeeds. The checkpoint problem is every failed checkpoint step
/// (loading the persisted watermark or writing a new one), from the first
/// until a check finds none due or a write succeeds; delivery going on does
/// not end it. The erasure problem is every failed erasure run
/// ([`ReaderStep::Erase`]), from the first until a run succeeds; it holds up
/// neither reads nor the checkpoint. Each `ReaderFailure` carries its own
/// attempt's `step` and `cause`, so a step or cause that changes during an
/// outage is seen without a new problem starting. While an advance fails,
/// live streams wait; while the checkpoint fails, advances go on and
/// streams deliver. What happens next is [`ReaderFailure::next`].
///
/// It is a report handed to the store's callback, not an error a function
/// returns: Go's `ReaderError`, which has no `Error()` method either. Only
/// the store makes one.
///
/// # Examples
///
/// A callback that reports each failure by its step:
///
/// ```
/// use gotoes_postgres::{ErasureOverdue, Next, ReaderFailure, ReaderStep};
///
/// fn describe(failure: &ReaderFailure) -> String {
///     let what = match failure.step {
///         ReaderStep::Erase(report) => match report.overdue {
///             ErasureOverdue::By(age) => format!("erasing expired quotes, {age:?} overdue"),
///             ErasureOverdue::NotDue => "erasing expired quotes".to_owned(),
///             ErasureOverdue::Unknown => "erasing expired quotes, overdue unknown".to_owned(),
///         },
///         step => format!("the {step} step"),
///     };
///     match failure.next {
///         Next::RetryIn(delay) => format!("{what} on {} failed; again in {delay:?}", failure.table),
///         Next::Stopped => format!("{what} on {} failed; the reader stopped", failure.table),
///     }
/// }
/// # let _ = describe;
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ReaderFailure {
    /// The store's events table.
    pub table: TableName,
    /// The attempt's error; it names the step and, for a gap fill or a
    /// checkpoint, the sequence.
    pub cause: ReaderFailureCause,
    /// The reader's contiguous watermark when the attempt failed: live
    /// streams have been given every row at or below it, and the reader has
    /// not read past it. `None` while it covers no sequence, where Go's is
    /// zero.
    pub watermark: Option<Seq>,
    /// When the problem's first failed attempt ended, by the wall clock,
    /// for display. How long the problem has lasted is
    /// [`age`](Self::age), which the wall clock being set does not change.
    pub since: OffsetDateTime,
    /// When this attempt ended, by the wall clock, for display.
    pub at: OffsetDateTime,
    /// The count of the problem's failed attempts, from 1.
    pub attempt: NonZeroU32,
    /// The step that failed. A checkpoint failure does not hold up reads.
    pub step: ReaderStep,
    /// What happens after this attempt.
    pub next: Next,
    /// `since` on the monotonic clock.
    pub(crate) since_instant: Instant,
    /// `at` on the monotonic clock.
    pub(crate) at_instant: Instant,
}

impl ReaderFailure {
    /// How long the problem had lasted when this attempt ended: the time
    /// from `since` to `at`, measured on the monotonic clock, as Go's
    /// `At.Sub(Since)` is. A wall clock set back or forward during the
    /// problem does not change it. The default log writes a recoverable
    /// read, fill or checkpoint attempt at Error once it reaches five
    /// minutes, and an erasure run whose overdue age is unknown at Error
    /// once it passes an hour; it does not read the age for a stopped
    /// reader or for an erasure run that measured the overdue age.
    #[must_use]
    pub fn age(&self) -> Duration {
        self.at_instant
            .saturating_duration_since(self.since_instant)
    }

    /// The level Go's default handler logs this failure at: an
    /// unrecoverable failure at Error; a failed erasure run at Error when
    /// it and the previous failed run each found the oldest row due for
    /// erasure due for more than an hour, or, when that could not be
    /// measured, when runs have been failing for more than an hour;
    /// another recoverable failure at Warn, and at Error once its problem
    /// has lasted five minutes. Go: the levels of `logReaderError` and
    /// `logErasureError`.
    #[must_use]
    pub fn log_level(&self) -> LogLevel {
        crate::reader_failure_log::default_log_level(self)
    }

    /// The message Go's default handler logs this failure with, word for
    /// word. Go: `readerErrorMessage`, and the message of the
    /// unrecoverable case.
    #[must_use]
    pub fn log_message(&self) -> &'static str {
        crate::reader_failure_log::default_log_message(self)
    }
}

/// What happens after a failed attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Next {
    /// The next attempt is made after this delay: the retry delay of the
    /// problem's failed attempts, counted again from the first after an
    /// attempt that moved the watermark before it failed; for the erase
    /// step, the time to the next run.
    RetryIn(Duration),
    /// Retrying cannot fix the cause. The reader has stopped, and live
    /// streams already return the failure. Never for the erase step: a
    /// failed run stops nothing and the next run tries again.
    Stopped,
}

/// What a failed erasure run measured of the rows it should have erased.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ErasureReport {
    /// How long the oldest row the store's erasure should already have
    /// deleted has been due, measured after this run failed from the moment
    /// the row became erasable.
    pub overdue: ErasureOverdue,
    /// What the problem's previous failed run measured; `None` on the
    /// problem's first attempt.
    pub previous: Option<ErasureOverdue>,
}

/// One measurement of how long the oldest row due for erasure has waited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErasureOverdue {
    /// No row is due.
    NotDue,
    /// The oldest row due has been due this long.
    By(Duration),
    /// The measurement failed; the cause holds its error.
    Unknown,
}

/// The age Go's duration field holds for a measurement: zero when no row
/// is due, when the measurement failed, and, for the previous run, when
/// there was none.
pub(crate) const fn go_age(measured: Option<ErasureOverdue>) -> Duration {
    match measured {
        Some(ErasureOverdue::By(age)) => age,
        Some(ErasureOverdue::NotDue | ErasureOverdue::Unknown) | None => Duration::ZERO,
    }
}

/// What a failed erasure run measured, as Go's rule and detail take it
/// (`crate::erasure_overdue`): this run's age, `None` when the measure
/// failed (zero when no row is due), and the previous failed run's age,
/// zero when there was none or it measured none.
pub(crate) fn go_ages(report: ErasureReport) -> (Option<Duration>, Duration) {
    let overdue = (report.overdue != ErasureOverdue::Unknown).then(|| go_age(Some(report.overdue)));
    (overdue, go_age(report.previous))
}

/// The step that failed: one of the shared reader's, or a run of the
/// store's erasure, which carries what the run measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReaderStep {
    /// A query reading the table: the sequences above the watermark, or the
    /// rows of a newly proven range. Go's `ReaderStepRead`.
    Read,
    /// A gap marker the reader could not write at a missing sequence. Go's
    /// `ReaderStepFill`.
    Fill,
    /// The watermark checkpoint: loading the persisted one or writing a new
    /// one. Go's `ReaderStepCheckpoint`.
    Checkpoint,
    /// A run of the store's time-based erasure. Go's `ReaderStepErase`.
    Erase(ErasureReport),
}

impl ReaderStep {
    /// The step's name, which is the string value of the Go constant:
    /// `read`, `fill`, `checkpoint` or `erase`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Fill => "fill",
            Self::Checkpoint => "checkpoint",
            Self::Erase(_) => "erase",
        }
    }
}

impl fmt::Display for ReaderStep {
    /// Writes the step's name with [`fmt::Formatter::pad`], so a width,
    /// fill and alignment apply.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(self.as_str())
    }
}
