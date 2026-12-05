//! The crate's error type, which holds each error its public functions
//! return (founder decision 4, 2026-12-03).

mod append;

use std::fmt;

use gotoes::{IdempotencyConflictReason, PrepareError, Seq, StoreError, StoreErrorKind};

use crate::{ApplySchemaError, EmptyOwner, TableNameError};
pub use append::AppendError;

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
            Self::EventAlreadyExists { .. } | Self::IdempotencyConflict { .. } => None,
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
}

#[cfg(test)]
mod tests;
