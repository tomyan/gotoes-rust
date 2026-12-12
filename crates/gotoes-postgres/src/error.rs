//! The crate's error type, which holds each error its public functions
//! return (founder decision 4, 2026-12-03).

mod append;
pub(crate) mod erase;
pub(crate) mod primary;
pub(crate) mod read;
mod start;

use std::fmt;

use gotoes::{
    EventAlreadyExists, EventNotFound, IdempotencyConflict, NotSupported, PrepareError,
    SequenceNotCommitted, StoreError, StoreErrorKind,
};

use crate::{ApplySchemaError, EmptyOwner, TableNameError};
pub use append::AppendError;
pub use erase::EraseError;
pub use primary::PrimaryUnavailable;
pub use read::ReadError;
pub use start::{StartError, StartStep};

/// Every error the crate's public functions return, in one type, for a
/// caller that handles them in one place. A function that can fail in one
/// way returns that way's own type, which converts into this one with
/// `From` (and so with `?`). `Display`, `source`, the [`StoreError`]
/// kind and [`StoreError::detail`] are those of the error held; the three
/// variants that hold none write Go's texts.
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
    EventAlreadyExists(EventAlreadyExists),
    /// An event key reused with different content. Go:
    /// `ErrIdempotencyConflict`.
    IdempotencyConflict(IdempotencyConflict),
    /// Any other failure of an append.
    Append(AppendError),
    /// No visible event has the sequence. Go: `ErrEventNotFound`.
    EventNotFound(EventNotFound),
    /// A read asked for at least a sequence the store has not assigned.
    /// Go: `SequenceNotCommittedError`.
    SequenceNotCommitted(SequenceNotCommitted),
    /// A live query on a store that has not been started. Go:
    /// `ErrStoreNotStarted`.
    StoreNotStarted,
    /// A live query on a store that has been closed. Go:
    /// `ErrStoreClosed`.
    StoreClosed,
    /// A live stream read after its store was closed. Go:
    /// `ErrStreamClosed`.
    StreamClosed,
    /// An option this store does not know: a `Start` or `Delivery` variant
    /// added to `gotoes` after it; or the start of a stream that is not
    /// live, asked of [`gotoes::LiveStart::start_after`]. Go:
    /// `ErrNotSupported`.
    NotSupported(NotSupported),
    /// Any other failure of a read.
    Read(ReadError),
    /// The store did not start.
    Start(StartError),
    /// An erasure failed.
    Erase(EraseError),
    /// A call that needs the primary, refused because it has been down
    /// since `start`. Go: an error wrapping `ErrPrimaryUnavailable`.
    PrimaryUnavailable(PrimaryUnavailable),
}

impl From<PrimaryUnavailable> for Error {
    fn from(error: PrimaryUnavailable) -> Self {
        Self::PrimaryUnavailable(error)
    }
}

impl From<ReadError> for Error {
    fn from(error: ReadError) -> Self {
        Self::Read(error)
    }
}

impl From<EraseError> for Error {
    fn from(error: EraseError) -> Self {
        Self::Erase(error)
    }
}

impl From<StartError> for Error {
    fn from(error: StartError) -> Self {
        Self::Start(error)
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

impl Error {
    /// The error this error holds, whose text, kind and details are this
    /// error's; `None` for the three variants that hold none.
    fn held(&self) -> Option<&(dyn StoreError + 'static)> {
        match self {
            Self::TableName(error) => Some(error),
            Self::ApplySchema(error) => Some(error),
            Self::EmptyOwner(error) => Some(error),
            Self::Prepare(error) => Some(error),
            Self::EventAlreadyExists(error) => Some(error),
            Self::IdempotencyConflict(error) => Some(error),
            Self::Append(error) => Some(error),
            Self::EventNotFound(error) => Some(error),
            Self::SequenceNotCommitted(error) => Some(error),
            Self::NotSupported(error) => Some(error),
            Self::Read(error) => Some(error),
            Self::Start(error) => Some(error),
            Self::Erase(error) => Some(error),
            Self::PrimaryUnavailable(error) => Some(error),
            Self::StoreNotStarted | Self::StoreClosed | Self::StreamClosed => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(held) = self.held() {
            return fmt::Display::fmt(held, formatter);
        }
        formatter.write_str(match self {
            Self::StoreClosed => "store closed",
            Self::StreamClosed => "stream closed",
            _ => "store not started",
        })
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.held().and_then(std::error::Error::source)
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        if let Some(held) = self.held() {
            return held.kind();
        }
        match self {
            Self::StoreClosed => StoreErrorKind::StoreClosed,
            Self::StreamClosed => StoreErrorKind::StreamClosed,
            _ => StoreErrorKind::StoreNotStarted,
        }
    }

    /// The error held: a `gotoes` error type, a `PrepareError`, or one of
    /// this crate's.
    fn held_store_error(&self) -> Option<&dyn StoreError> {
        self.held().map(|held| held as &dyn StoreError)
    }
}

#[cfg(test)]
mod detail_tests;
#[cfg(test)]
mod reader_step_tests;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
mod tests;
