//! The crate's error: every refusal the store returns.

use std::fmt;

use gotoes::{
    EventAlreadyExists, EventNotFound, IdempotencyConflict, NotSupported, PrepareError, Seq,
    SeqRefError, SequenceNotCommitted, StoreError, StoreErrorKind,
};

use crate::UnusableDatabase;

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/error/tests.rs"]
mod tests;

/// An error the `SQLite` store returns.
///
/// `Prepare` and the variants that hold one of `gotoes`'s types of Go's
/// errors give the text, the source, the kind and the details of the error
/// they hold. The others give Go's text, or one of this store's own.
///
/// # Examples
///
/// ```
/// use gotoes::{EventAlreadyExists, EventParams, EventStore, Payload, StoreError};
/// use gotoes_sqlite::{Error, SqliteStore};
///
/// #[derive(serde::Serialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// let quote = || QuoteReceived { carrier: "acme".into(), price: "12.50".into() };
/// let store = SqliteStore::open_in_memory()?;
/// let params = || EventParams::new("delivery", "delivery-1", quote()).with_id("quote-1");
/// let seq = store.add_event(params()).await?;
///
/// // The same event appended again is an identical retry.
/// let retry = store.add_event(params()).await.unwrap_err();
/// assert!(retry.is_event_already_exists());
/// assert_eq!(retry.existing_seq(), Some(seq));
/// assert_eq!(retry, Error::EventAlreadyExists(EventAlreadyExists::new(Some(seq))));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// An event of the batch that could not be prepared.
    Prepare(PrepareError),
    /// A sequence reference refused while the event at `position` was
    /// patched.
    SeqRef {
        /// The event's position in its batch.
        position: usize,
        /// The refusal.
        source: SeqRefError,
    },
    /// The payload at `position`, its sequences written in, is not JSON
    /// text. A patch writes digits in place of digits, so this is not
    /// expected.
    PatchedData {
        /// The event's position in its batch.
        position: usize,
        /// What the UTF-8 or JSON check reported.
        detail: String,
    },
    /// An identical retry of a stored event, or of an earlier event of the
    /// same batch.
    EventAlreadyExists(EventAlreadyExists),
    /// An event key reused with different content.
    IdempotencyConflict(IdempotencyConflict),
    /// No visible event has the sequence.
    EventNotFound(EventNotFound),
    /// The read asked for a sequence the store has not assigned.
    SequenceNotCommitted(SequenceNotCommitted),
    /// The store has assigned every sequence there is.
    SequencesExhausted,
    /// A sequence the store has not assigned, which
    /// [`wait_for_sequence`](gotoes::EventStore::wait_for_sequence) does
    /// not wait for.
    SequenceNotAvailable {
        /// The sequence asked for.
        seq: Seq,
    },
    /// A live query, which the store does not serve before it is started.
    StoreNotStarted,
    /// A live query, which the store does not serve once it is closed.
    StoreClosed,
    /// A live stream the store has closed.
    StreamClosed,
    /// A query option this store does not know: a start or a delivery
    /// that `gotoes` adds after this store was written; the operation is
    /// `this start` or `this delivery`. Or the start or window of a
    /// snapshot's stream, asked of [`gotoes::QueryStart`]; the operation is
    /// `the start of a snapshot's stream`.
    NotSupported(NotSupported),
    /// A statement `SQLite` failed, or a stored row it could not read back
    /// as an event; `detail` is the message. A failed append stores
    /// nothing and takes no sequence.
    Storage {
        /// What `SQLite`, or the decoding of the row, reported.
        detail: String,
    },
    /// The counter the call read is one the store did not write, or is
    /// gone: changed by another writer since the store opened the database.
    Unusable(UnusableDatabase),
}

impl Error {
    /// The error of `gotoes` this error holds, whose text, kind and details
    /// are this error's; `None` for a variant that holds none.
    fn held(&self) -> Option<&(dyn StoreError + 'static)> {
        match self {
            Self::Prepare(error) => Some(error),
            Self::EventAlreadyExists(error) => Some(error),
            Self::IdempotencyConflict(error) => Some(error),
            Self::EventNotFound(error) => Some(error),
            Self::SequenceNotCommitted(error) => Some(error),
            Self::NotSupported(error) => Some(error),
            Self::SeqRef { .. }
            | Self::PatchedData { .. }
            | Self::SequencesExhausted
            | Self::SequenceNotAvailable { .. }
            | Self::StoreNotStarted
            | Self::StoreClosed
            | Self::StreamClosed
            | Self::Storage { .. }
            | Self::Unusable(_) => None,
        }
    }

    /// The error of `gotoes-localstore`'s machinery as this store's: the
    /// variant of the same name, or the store's own error that a read the
    /// machinery asked of it gave (`Store`), as it was.
    pub(crate) fn from_local(error: gotoes_localstore::Error<Self>) -> Self {
        use gotoes_localstore::Error as Local;
        match error {
            Local::Prepare(error) => Self::Prepare(error),
            Local::SeqRef { position, source } => Self::SeqRef { position, source },
            Local::PatchedData { position, detail } => Self::PatchedData { position, detail },
            Local::EventAlreadyExists(error) => Self::EventAlreadyExists(error),
            Local::IdempotencyConflict(error) => Self::IdempotencyConflict(error),
            Local::SequenceNotCommitted(error) => Self::SequenceNotCommitted(error),
            Local::SequencesExhausted => Self::SequencesExhausted,
            Local::StoreNotStarted => Self::StoreNotStarted,
            Local::StoreClosed => Self::StoreClosed,
            Local::StreamClosed => Self::StreamClosed,
            Local::NotSupported(error) => Self::NotSupported(error),
            Local::Store(error) => error,
        }
    }

    /// This error as `gotoes-localstore`'s, for a stream to hold: the
    /// variant of the same name, or `Store` holding this error for a
    /// variant the machinery does not have; [`from_local`](Self::from_local)
    /// gives it back as it was.
    pub(crate) fn into_local(self) -> gotoes_localstore::Error<Self> {
        use gotoes_localstore::Error as Local;
        match self {
            Self::Prepare(error) => Local::Prepare(error),
            Self::SeqRef { position, source } => Local::SeqRef { position, source },
            Self::PatchedData { position, detail } => Local::PatchedData { position, detail },
            Self::EventAlreadyExists(error) => Local::EventAlreadyExists(error),
            Self::IdempotencyConflict(error) => Local::IdempotencyConflict(error),
            Self::SequenceNotCommitted(error) => Local::SequenceNotCommitted(error),
            Self::SequencesExhausted => Local::SequencesExhausted,
            Self::StoreNotStarted => Local::StoreNotStarted,
            Self::StoreClosed => Local::StoreClosed,
            Self::StreamClosed => Local::StreamClosed,
            Self::NotSupported(error) => Local::NotSupported(error),
            own @ (Self::EventNotFound(_)
            | Self::SequenceNotAvailable { .. }
            | Self::Storage { .. }
            | Self::Unusable(_)) => Local::Store(own),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(held) = self.held() {
            return fmt::Display::fmt(held, formatter);
        }
        match self {
            Self::SeqRef { position, source } => {
                write!(formatter, "prepare event {position}: {source}")
            }
            Self::PatchedData { position, detail } => write!(
                formatter,
                "prepare event {position}: the payload with its sequences is not JSON: {detail}"
            ),
            Self::SequencesExhausted => write!(
                formatter,
                "the store has assigned every sequence up to {}",
                i64::MAX
            ),
            Self::SequenceNotAvailable { seq } => {
                write!(formatter, "sequence {seq} not yet available")
            }
            Self::StoreNotStarted => formatter.write_str("store not started"),
            Self::StoreClosed => formatter.write_str("store closed"),
            Self::StreamClosed => formatter.write_str("stream closed"),
            Self::Storage { detail } => write!(formatter, "sqlite: {detail}"),
            Self::Unusable(reason) => write!(formatter, "sqlite: {reason}"),
            Self::Prepare(_)
            | Self::EventAlreadyExists(_)
            | Self::IdempotencyConflict(_)
            | Self::EventNotFound(_)
            | Self::SequenceNotCommitted(_)
            | Self::NotSupported(_) => Ok(()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::SeqRef { source, .. } => Some(source),
            _ => self.held().and_then(std::error::Error::source),
        }
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        if let Some(held) = self.held() {
            return held.kind();
        }
        match self {
            Self::SeqRef { source, .. } => source.kind(),
            Self::StoreNotStarted => StoreErrorKind::StoreNotStarted,
            Self::StoreClosed => StoreErrorKind::StoreClosed,
            Self::StreamClosed => StoreErrorKind::StreamClosed,
            Self::PatchedData { .. }
            | Self::Storage { .. }
            | Self::Unusable(_)
            | Self::SequencesExhausted
            | Self::SequenceNotAvailable { .. }
            | Self::Prepare(_)
            | Self::EventAlreadyExists(_)
            | Self::IdempotencyConflict(_)
            | Self::EventNotFound(_)
            | Self::SequenceNotCommitted(_)
            | Self::NotSupported(_) => StoreErrorKind::Other,
        }
    }

    /// The error of `gotoes` held: a `PrepareError` or one of Go's error
    /// types.
    fn held_store_error(&self) -> Option<&dyn StoreError> {
        self.held().map(|held| held as &dyn StoreError)
    }

    /// The position of the event refused while the batch was prepared;
    /// `None` otherwise, a duplicate included, as Go's errors carry none.
    fn batch_position(&self) -> Option<usize> {
        match self {
            Self::SeqRef { position, .. } => Some(*position),
            _ => self.held_store_error()?.batch_position(),
        }
    }
}

impl From<PrepareError> for Error {
    fn from(error: PrepareError) -> Self {
        Self::Prepare(error)
    }
}
