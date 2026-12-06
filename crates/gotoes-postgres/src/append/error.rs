//! Why an append failed. Go returns untyped errors made with `fmt.Errorf`,
//! and `gotoes.ErrEventAlreadyExists` and `gotoes.ErrIdempotencyConflict`
//! for a duplicate. `Display` gives Go's text word for word, with a driver
//! error written as [`cause_text`] writes it.

use std::fmt;

use gotoes::{IdempotencyConflictReason, SeqRefError};

use super::MAX_SEQUENCE_ATTEMPTS;
use crate::TableName;
use crate::driver_error::cause_text;

/// Why an append failed.
#[derive(Debug)]
pub(crate) enum AppendError {
    /// The event's data as the caller wrote it could not be made from its
    /// markers. Go: "prepare event %d: %w", from `prepareBatchEvent`.
    Prepare {
        position: usize,
        source: SeqRefError,
    },
    /// A statement failed at `step`. Go wraps the driver's error with the
    /// step's context and `%w`.
    Driver {
        step: DriverStep,
        source: tokio_postgres::Error,
    },
    /// The `seq` column has no identity sequence. Go: "table %s has no
    /// identity sequence on seq".
    NoIdentitySequence { table_name: TableName },
    /// The statement failed with a unique violation and reading the
    /// primary key's name, to classify it, failed. Go: "append statement:
    /// %w (classifying it failed: %w)", the second error being "read
    /// primary key name of %s: %w".
    Classify {
        statement: tokio_postgres::Error,
        table_name: TableName,
        cause: PrimaryKeyReadError,
    },
    /// A gap marker took one of the statement's sequences. `detail` is Go's
    /// `errSequenceTaken` text. The retry in
    /// [`Appender::append_batch`](super::Appender::append_batch) runs the
    /// statement again, so this does not leave it.
    SequenceTaken { detail: String },
    /// A gap marker took a sequence on each of the attempts; each text is a
    /// [`Self::SequenceTaken`] detail. Go's error from `appendBatch`.
    SequenceTakenOnEveryAttempt { lost: Vec<String> },
    /// Each snapshot attempt lost its sequence. Go: `appendEventFromSnapshot`.
    SnapshotSequenceTakenOnEveryAttempt { lost: Vec<String> },
    /// A row of the result names a batch position the batch does not have.
    /// Go: "append result names batch position %d of %d".
    PositionOutOfRange { position: i32, batch_len: usize },
    /// The result names fewer inserted rows than the batch has events. Go:
    /// "append statement inserted %d of %d events".
    InsertedCount { inserted: usize, batch_len: usize },
    /// An event's key is already stored, or repeated in the batch.
    Duplicate(Duplicate),
    /// A sequence the table returned, in the result or for a stored
    /// duplicate, is below 1, which an identity column that starts at 1
    /// never gives. Go has no such check; the store refuses it because
    /// its sequences are `gotoes::Seq` (decision 18).
    SequenceBelowOne { seq: i64 },
    /// The store's connection source gave no connection. Go has no such
    /// step: `database/sql` takes a connection inside each statement, and
    /// its failure is in that statement's text.
    Connection {
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

/// The statement whose failure an [`AppendError::Driver`] reports, with
/// what Go's context names. `Display` gives Go's context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DriverStep {
    /// Reading the table for the earlier positions of a batch that repeats
    /// a key. Go: "check event %d for duplicates", from
    /// `inBatchDuplicateError`.
    InBatchDuplicateCheck { position: usize },
    /// Preparing the append statement through the statement cache. Go
    /// wraps the cache's error, "prepare append statement: %w"
    /// (`appendStatementCache.prepared`), as a failed statement, "append
    /// statement: %w" (`statementFailure`): a failed prepare is not a
    /// unique violation, so it is neither a taken sequence nor a
    /// duplicate.
    PrepareStatement,
    /// Reading the name of the identity sequence. Go: "read identity
    /// sequence of %s".
    SequenceNameRead { table_name: TableName },
    /// The append statement, when its failure is neither a taken sequence
    /// nor a duplicate key. Go: "append statement".
    Statement,
    /// Reading the event at `position` after a duplicate key. Go: "read
    /// event %d after duplicate insert".
    ReadAfterDuplicate { position: usize },
    /// The statement failed with a duplicate key that is not the primary
    /// key, and no event under the batch's keys was found; the error is the
    /// statement's. Go: "event key conflicted but no stored event under the
    /// batch's keys could be read".
    KeyConflictUnread,
    /// A row of the statement's result did not scan. Go: "read append
    /// result".
    ReadResult,
}

/// Why reading the name of the table's primary key failed. Go:
/// `primaryKeyName`.
#[derive(Debug)]
pub(crate) enum PrimaryKeyReadError {
    /// The query failed.
    Query(tokio_postgres::Error),
    /// The table has no primary key: Go's `Scan` returns `sql.ErrNoRows`.
    NoRows,
}

/// An event whose key is already stored, or repeated in the batch. These
/// stand in for Go's `gotoes.ErrEventAlreadyExists` and
/// `gotoes.ErrIdempotencyConflict`, which the `gotoes` crate does not have
/// yet; slice E2c maps them onto that crate's errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Duplicate {
    /// The key is stored with the same content. `sequence` is 0 when the
    /// event repeats an earlier event of its batch and nothing is stored.
    EventAlreadyExists { sequence: i64 },
    /// The key is stored with other content, or repeated in the batch with
    /// other content (then `sequence` is 0).
    IdempotencyConflict {
        sequence: i64,
        reason: IdempotencyConflictReason,
    },
}

impl fmt::Display for AppendError {
    /// Go's text, written by one of two functions: one for a statement
    /// that failed, one for a result the append refuses. Each hands the
    /// other's variants to the other.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_statement_failure(formatter)
    }
}

impl AppendError {
    /// The text of an append whose statement, or a statement it needed,
    /// did not run to its end: Go's texts for a failed step.
    fn write_statement_failure(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare { position, source } => {
                write!(formatter, "prepare event {position}: {source}")
            }
            Self::Driver { step, source } => write!(formatter, "{step}: {}", cause_text(source)),
            Self::NoIdentitySequence { table_name: table } => {
                write!(formatter, "table {table} has no identity sequence on seq")
            }
            Self::Classify {
                statement,
                table_name,
                cause,
            } => write!(
                formatter,
                "append statement: {} (classifying it failed: read primary key name of {table_name}: {cause})",
                cause_text(statement)
            ),
            Self::SequenceTaken { detail } => formatter.write_str(detail),
            Self::SequenceTakenOnEveryAttempt { lost } => write!(
                formatter,
                "append failed: a gap marker took its sequence on all {MAX_SEQUENCE_ATTEMPTS} attempts ({})",
                lost.join("; ")
            ),
            Self::SnapshotSequenceTakenOnEveryAttempt { lost } => write!(
                formatter,
                "snapshot append failed: a gap marker took its sequence on all {MAX_SEQUENCE_ATTEMPTS} attempts ({})",
                lost.join("; ")
            ),
            Self::Connection { source } => write!(formatter, "take a connection: {source}"),
            Self::PositionOutOfRange { .. }
            | Self::InsertedCount { .. }
            | Self::Duplicate(_)
            | Self::SequenceBelowOne { .. } => self.write_result_refusal(formatter),
        }
    }

    /// The text of an append whose statement ran and whose result the
    /// append refuses: a duplicate, or rows it cannot read as the batch.
    fn write_result_refusal(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PositionOutOfRange {
                position,
                batch_len,
            } => write!(
                formatter,
                "append result names batch position {position} of {batch_len}"
            ),
            Self::InsertedCount {
                inserted,
                batch_len,
            } => write!(
                formatter,
                "append statement inserted {inserted} of {batch_len} events"
            ),
            Self::Duplicate(duplicate) => fmt::Display::fmt(duplicate, formatter),
            Self::SequenceBelowOne { seq } => {
                write!(formatter, "append result holds sequence {seq}, below 1")
            }
            _ => self.write_statement_failure(formatter),
        }
    }
}

impl fmt::Display for DriverStep {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InBatchDuplicateCheck { position } => {
                write!(formatter, "check event {position} for duplicates")
            }
            Self::SequenceNameRead { table_name } => {
                write!(formatter, "read identity sequence of {table_name}")
            }
            Self::PrepareStatement => {
                formatter.write_str("append statement: prepare append statement")
            }
            Self::Statement => formatter.write_str("append statement"),
            Self::ReadAfterDuplicate { position } => {
                write!(formatter, "read event {position} after duplicate insert")
            }
            Self::KeyConflictUnread => formatter.write_str(
                "event key conflicted but no stored event under the batch's keys could be read",
            ),
            Self::ReadResult => formatter.write_str("read append result"),
        }
    }
}

impl fmt::Display for PrimaryKeyReadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Query(source) => formatter.write_str(&cause_text(source)),
            // database/sql's text for sql.ErrNoRows.
            Self::NoRows => formatter.write_str("sql: no rows in result set"),
        }
    }
}

impl fmt::Display for Duplicate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventAlreadyExists { sequence } => {
                write!(formatter, "event already exists at sequence {sequence}")
            }
            Self::IdempotencyConflict { sequence, reason } => write!(
                formatter,
                "idempotency key conflicts with event at sequence {sequence}: {reason}"
            ),
        }
    }
}

impl std::error::Error for AppendError {
    /// The error Go wraps with `%w`: the marker error or the driver's
    /// error. Of [`Self::Classify`], the statement's error, the first Go
    /// wraps. Of [`Self::Connection`], the source's error. Nothing for the
    /// errors Go makes with no error to wrap.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Prepare { source, .. } => Some(source),
            Self::Driver { source, .. }
            | Self::Classify {
                statement: source, ..
            } => Some(source),
            Self::Connection { source } => Some(&**source),
            Self::NoIdentitySequence { .. }
            | Self::SequenceTaken { .. }
            | Self::SequenceTakenOnEveryAttempt { .. }
            | Self::SnapshotSequenceTakenOnEveryAttempt { .. }
            | Self::PositionOutOfRange { .. }
            | Self::InsertedCount { .. }
            | Self::Duplicate(_)
            | Self::SequenceBelowOne { .. } => None,
        }
    }
}
