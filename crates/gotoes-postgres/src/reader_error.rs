//! What a started store reports when an attempt of its shared reader, its
//! watermark checkpoint or its time-based erasure fails. Port of the types
//! of Go's `postgresstore/reader_error.go`.

use std::fmt;
use std::time::Duration;

use time::OffsetDateTime;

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
/// attempt's `step` and `err`, so a step or cause that changes during an
/// outage is seen without a new problem starting. A recoverable failure is
/// retried after `retry_in`. While an advance fails, live streams wait;
/// while the checkpoint fails, advances go on and streams deliver. An
/// unrecoverable failure stops the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderError {
    /// The store's events table.
    pub table: String,
    /// The attempt's error; it names the step and, for a gap fill or a
    /// checkpoint, the sequence.
    pub err: ReaderErrorCause,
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
    pub attempt: u32,
    /// The delay before the next attempt: the retry delay of the problem's
    /// failed attempts, counted again from the first after an attempt that
    /// moved the watermark before it failed; for the erase step, the time
    /// to the next run. Zero when `unrecoverable`.
    pub retry_in: Duration,
    /// The step that failed. A checkpoint failure does not hold up reads.
    pub step: ReaderStep,
    /// For the erase step, how long the oldest row the store's erasure
    /// should already have deleted has been due, measured from the moment
    /// it became erasable. Zero when no row is due, and for every other
    /// step.
    pub erasure_overdue: Duration,
    /// True for the erase step when `erasure_overdue` could not be
    /// measured; `err` then includes the measurement's error.
    pub erasure_overdue_unknown: bool,
    /// For the erase step, the `erasure_overdue` the problem's previous
    /// failed run measured: zero on its first attempt and when the previous
    /// run could not measure it.
    pub erasure_overdue_previous: Duration,
    /// True when retrying cannot fix `err`. The reader has stopped, and
    /// live streams already return the failure. It is never true for the
    /// erase step: a failed run stops nothing and the next run tries again.
    pub unrecoverable: bool,
}

/// The error of one failed attempt: what Go holds as `ReaderError.Err`, an
/// error value. This type keeps the error's text and its SQLSTATE. Go's
/// code reads one more thing from the value, whether it is a malformed
/// watermark checkpoint, to decide that the failure is unrecoverable; that
/// answer is [`ReaderError::unrecoverable`] and is not kept here. Nothing
/// else in the error's chain is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderErrorCause {
    /// The error's text, as Go's `Err.Error()` gives it.
    pub text: String,
    /// The SQLSTATE of the first PostgreSQL error in the cause, such as
    /// `42P01`, or `None` when the cause holds no PostgreSQL error.
    pub sqlstate: Option<String>,
}

impl fmt::Display for ReaderErrorCause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl std::error::Error for ReaderErrorCause {}

/// The step that failed: one of the shared reader's, or a run of the
/// store's erasure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    Erase,
}

impl ReaderStep {
    /// The step's name, which is the string value of the Go constant:
    /// `read`, `fill`, `checkpoint` or `erase`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Fill => "fill",
            Self::Checkpoint => "checkpoint",
            Self::Erase => "erase",
        }
    }
}

impl fmt::Display for ReaderStep {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
