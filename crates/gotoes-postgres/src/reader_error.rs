//! What a started store reports when an attempt of its shared reader, its
//! watermark checkpoint or its time-based erasure fails. Port of the types
//! of Go's `postgresstore/reader_error.go`, with Go's zero values and flags
//! replaced by [`Next`] and [`ErasureReport`] (idiom finding E-3).

use std::error::Error;
use std::fmt;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use time::OffsetDateTime;
use tokio_postgres::error::{DbError, SqlState};

use crate::TableName;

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
/// neither reads nor the checkpoint. Each `ReaderError` carries its own
/// attempt's `step` and `cause`, so a step or cause that changes during an
/// outage is seen without a new problem starting. While an advance fails,
/// live streams wait; while the checkpoint fails, advances go on and
/// streams deliver. What happens next is [`ReaderError::next`].
///
/// Only the store makes one.
///
/// # Examples
///
/// A callback that reports each failure by its step:
///
/// ```
/// use gotoes_postgres::{ErasureOverdue, Next, ReaderError, ReaderStep};
///
/// fn describe(failure: &ReaderError) -> String {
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
pub struct ReaderError {
    /// The store's events table.
    pub table: TableName,
    /// The attempt's error; it names the step and, for a gap fill or a
    /// checkpoint, the sequence.
    pub cause: ReaderErrorCause,
    /// The reader's contiguous watermark when the attempt failed: live
    /// streams have been given every row at or below it, and the reader has
    /// not read past it.
    pub watermark: i64,
    /// When the problem's first failed attempt ended, by the wall clock.
    pub since: OffsetDateTime,
    /// When this attempt ended, by the wall clock. Go's two times also
    /// carry a monotonic clock reading, so in Go the time between them is
    /// not changed by the wall clock being set; here it is.
    pub at: OffsetDateTime,
    /// The count of the problem's failed attempts, from 1.
    pub attempt: NonZeroU32,
    /// The step that failed. A checkpoint failure does not hold up reads.
    pub step: ReaderStep,
    /// What happens after this attempt.
    pub next: Next,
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

/// The error of one failed attempt: Go's `ReaderError.Err`. It holds the
/// error's text as Go writes it, the error values, and the SQLSTATE of the
/// first PostgreSQL error among them.
///
/// There is one error value for every step but one: a failed erasure run
/// whose measurement of the overdue rows also failed holds the run's error
/// and the measurement's, in that order, as Go joins them with
/// `errors.Join`.
///
/// The text holds the first value's own text, so a report that writes each
/// error of a chain writes that text twice.
#[derive(Debug, Clone)]
pub struct ReaderErrorCause {
    text: String,
    errors: Vec<Arc<dyn Error + Send + Sync>>,
    sqlstate: Option<SqlState>,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the store makes causes, which later slices add; until then only its tests do"
    )
)]
impl ReaderErrorCause {
    /// The cause with the text Go's error has and the error value it was
    /// made from. The text is passed in, and not written from the value,
    /// because the driver writes a server error as `db error` where Go's
    /// driver writes `pq: ` and the server's message.
    pub(crate) fn new(text: String, error: impl Error + Send + Sync + 'static) -> Self {
        let error: Arc<dyn Error + Send + Sync> = Arc::new(error);
        let sqlstate = first_sqlstate(&*error);
        Self {
            text,
            errors: vec![error],
            sqlstate,
        }
    }

    /// Go's `errors.Join(runErr, measureErr)` for a failed erasure run whose
    /// measurement also failed: the run's text and error, then the
    /// measurement's, the texts separated by a line feed as Go writes a
    /// joined error. Its SQLSTATE is the first found in the run's error,
    /// then in the measurement's, as Go's `errors.As` searches a join. It
    /// makes a cause of two errors from nothing, so no cause holds more.
    pub(crate) fn joined(
        run_text: &str,
        run_error: impl Error + Send + Sync + 'static,
        measure_text: &str,
        measure_error: impl Error + Send + Sync + 'static,
    ) -> Self {
        let run = Self::new(format!("{run_text}\n{measure_text}"), run_error);
        let measure_error: Arc<dyn Error + Send + Sync> = Arc::new(measure_error);
        let sqlstate = run.sqlstate.or_else(|| first_sqlstate(&*measure_error));
        let mut errors = run.errors;
        errors.push(measure_error);
        Self {
            text: run.text,
            errors,
            sqlstate,
        }
    }

    /// The SQLSTATE of the first PostgreSQL error in the cause, such as
    /// `42P01`, or `None` when it holds no PostgreSQL error.
    #[must_use]
    pub fn sqlstate(&self) -> Option<&SqlState> {
        self.sqlstate.as_ref()
    }

    /// Every error value of the cause, in order: one, or the erasure run's
    /// and its measurement's.
    pub fn errors(&self) -> impl Iterator<Item = &(dyn Error + Send + Sync + 'static)> {
        self.errors.iter().map(|error| &**error)
    }
}

/// The code of the first PostgreSQL error in the chain that starts at
/// `error`, the error itself first.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the store makes causes, which later slices add; until then only its tests do"
    )
)]
fn first_sqlstate(error: &(dyn Error + 'static)) -> Option<SqlState> {
    let mut next = Some(error);
    while let Some(current) = next {
        let code = current
            .downcast_ref::<tokio_postgres::Error>()
            .and_then(tokio_postgres::Error::code)
            .or_else(|| current.downcast_ref::<DbError>().map(DbError::code));
        if let Some(code) = code {
            return Some(code.clone());
        }
        next = current.source();
    }
    None
}

impl fmt::Display for ReaderErrorCause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl Error for ReaderErrorCause {
    /// The first error value.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.errors.first().map(|error| &**error as _)
    }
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
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
