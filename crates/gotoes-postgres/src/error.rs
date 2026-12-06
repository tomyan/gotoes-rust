//! The crate's error type, which holds each error its public functions
//! return (founder decision 4, 2026-12-03).

mod append;
pub(crate) mod read;

use std::fmt;

use gotoes::{IdempotencyConflictReason, PrepareError, Seq, StoreError, StoreErrorKind};

use crate::{ApplySchemaError, EmptyOwner, TableNameError};
pub use append::AppendError;
pub use read::ReadError;

/// Every error the crate's public functions return, in one type, for a
/// caller that handles them in one place. A function that can fail in one
/// way returns that way's own type, which converts into this one with
/// `From` (and so with `?`). `Display`, `source` and the [`StoreError`]
/// kind are those of the error held; the two duplicates hold none and
/// write Go's texts.
///
/// # Examples
///
/// ```
/// use gotoes_postgres::{Error, TableName};
///
/// fn table_for(carrier: &str) -> Result<TableName, Error> {
///     Ok(format!("{carrier}_quotes").parse()?)
/// }
///
/// assert!(table_for("parcel_co").is_ok());
/// let refused = table_for("Parcel Co").expect_err("refused");
/// assert!(matches!(refused, Error::TableName(_)));
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// A table name was refused.
    TableName(TableNameError),
    /// Applying the schema failed.
    ApplySchema(ApplySchemaError),
    /// An owner was empty.
    EmptyOwner(EmptyOwner),
    /// An event of the batch could not be prepared.
    Prepare(PrepareError),
    /// An identical retry of a stored event, or of an earlier event of the
    /// same batch. Go: `ErrEventAlreadyExists`.
    EventAlreadyExists {
        /// The stored event's sequence; `None` for an earlier event of
        /// the same batch, which has none yet (Go's 0).
        seq: Option<Seq>,
    },
    /// An event key reused with different content. Go:
    /// `ErrIdempotencyConflict`.
    IdempotencyConflict {
        /// The stored event's sequence; `None` for an earlier event of
        /// the same batch, which has none yet (Go's 0).
        seq: Option<Seq>,
        /// What differs.
        reason: IdempotencyConflictReason,
    },
    /// Any other failure of an append.
    Append(AppendError),
    /// No visible event has the sequence. Go: `ErrEventNotFound`.
    EventNotFound {
        /// The sequence asked for.
        seq: Seq,
    },
    /// A read asked for at least a sequence the store has not assigned.
    /// Go: `SequenceNotCommittedError`.
    SequenceNotCommitted {
        /// The sequence the read asked for.
        wanted: Seq,
        /// The highest sequence the store has assigned; `None` for none
        /// (Go's 0).
        highest: Option<Seq>,
    },
    /// A live query on a store that has not been started. Go:
    /// `ErrStoreNotStarted`.
    StoreNotStarted,
    /// An option this store does not know: a `Start` or `Delivery` variant
    /// added to `gotoes` after it.
    NotSupported {
        /// What is not supported.
        operation: &'static str,
    },
    /// Any other failure of a read.
    Read(ReadError),
}

impl From<ReadError> for Error {
    fn from(error: ReadError) -> Self {
        Self::Read(error)
    }
}

impl From<TableNameError> for Error {
    fn from(error: TableNameError) -> Self {
        Self::TableName(error)
    }
}

impl From<ApplySchemaError> for Error {
    fn from(error: ApplySchemaError) -> Self {
        Self::ApplySchema(error)
    }
}

impl From<EmptyOwner> for Error {
    fn from(error: EmptyOwner) -> Self {
        Self::EmptyOwner(error)
    }
}

impl From<PrepareError> for Error {
    fn from(error: PrepareError) -> Self {
        Self::Prepare(error)
    }
}

impl From<AppendError> for Error {
    fn from(error: AppendError) -> Self {
        Self::Append(error)
    }
}

/// A sequence as Go writes it: 0 for none.
fn go_seq(seq: Option<Seq>) -> i64 {
    seq.map_or(0, Seq::get)
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TableName(error) => fmt::Display::fmt(error, formatter),
            Self::ApplySchema(error) => fmt::Display::fmt(error, formatter),
            Self::EmptyOwner(error) => fmt::Display::fmt(error, formatter),
            Self::Prepare(error) => fmt::Display::fmt(error, formatter),
            Self::Append(error) => fmt::Display::fmt(error, formatter),
            Self::Read(error) => fmt::Display::fmt(error, formatter),
            Self::EventNotFound { seq } => write!(formatter, "event with sequence {seq} not found"),
            Self::SequenceNotCommitted { wanted, highest } => write!(
                formatter,
                "the read asked for at least sequence {wanted}, and the highest sequence the store has assigned is {}",
                go_seq(*highest)
            ),
            Self::StoreNotStarted => formatter.write_str("store not started"),
            Self::NotSupported { operation } => write!(formatter, "{operation} is not supported"),
            Self::EventAlreadyExists { seq } => write!(
                formatter,
                "event already exists at sequence {}",
                go_seq(*seq)
            ),
            Self::IdempotencyConflict { seq, reason } => write!(
                formatter,
                "idempotency key conflicts with event at sequence {}: {reason}",
                go_seq(*seq)
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::TableName(error) => error.source(),
            Self::ApplySchema(error) => error.source(),
            Self::EmptyOwner(error) => error.source(),
            Self::Prepare(error) => error.source(),
            Self::Append(error) => error.source(),
            Self::Read(error) => error.source(),
            Self::EventAlreadyExists { .. }
            | Self::IdempotencyConflict { .. }
            | Self::EventNotFound { .. }
            | Self::SequenceNotCommitted { .. }
            | Self::StoreNotStarted
            | Self::NotSupported { .. } => None,
        }
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::TableName(error) => error.kind(),
            Self::ApplySchema(error) => error.kind(),
            Self::EmptyOwner(error) => error.kind(),
            Self::Prepare(error) => error.kind(),
            Self::Append(error) => error.kind(),
            Self::Read(error) => error.kind(),
            Self::EventNotFound { .. } => StoreErrorKind::EventNotFound,
            Self::SequenceNotCommitted { .. } => StoreErrorKind::SequenceNotCommitted,
            Self::StoreNotStarted => StoreErrorKind::StoreNotStarted,
            Self::NotSupported { .. } => StoreErrorKind::NotSupported,
            Self::EventAlreadyExists { .. } => StoreErrorKind::EventAlreadyExists,
            Self::IdempotencyConflict { .. } => StoreErrorKind::IdempotencyConflict,
        }
    }

    /// The stored event's sequence of a duplicate.
    fn existing_seq(&self) -> Option<Seq> {
        match self {
            Self::EventAlreadyExists { seq } | Self::IdempotencyConflict { seq, .. } => *seq,
            _ => None,
        }
    }

    /// What differs, for an idempotency conflict.
    fn conflict_reason(&self) -> Option<IdempotencyConflictReason> {
        match self {
            Self::IdempotencyConflict { reason, .. } => Some(*reason),
            _ => None,
        }
    }

    /// The position of the event refused while the batch was prepared, or
    /// whose sequence reference the append refused; `None` otherwise, a
    /// duplicate included, as Go's errors carry none.
    fn batch_position(&self) -> Option<usize> {
        match self {
            Self::Prepare(error) => error.batch_position(),
            Self::Append(error) => error.batch_position(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
