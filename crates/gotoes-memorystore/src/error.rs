//! The crate's error: every refusal the store returns.

use std::fmt;

use gotoes::{
    EventAlreadyExists, EventNotFound, IdempotencyConflict, NotSupported, PrepareError, Seq,
    SeqRefError, SequenceNotCommitted, StoreError, StoreErrorKind,
};

#[cfg(test)]
mod tests;

/// An error the memory store returns.
///
/// `Prepare` and the variants that hold one of `gotoes`'s types of Go's
/// errors give the text, the source, the kind and the details of the error
/// they hold. The others give Go's text, or one of this store's own.
///
/// # Examples
///
/// ```
/// use gotoes::{EventAlreadyExists, EventParams, EventStore, Payload, StoreError};
/// use gotoes_memorystore::{Error, MemoryStore};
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
/// let store = MemoryStore::new();
/// let params = || EventParams::new("delivery", "delivery-1", quote()).with_id("quote-1");
/// let seq = store.add_event(params()).await?;
///
/// // The same event appended again is an identical retry.
/// let retry = store.add_event(params()).await.unwrap_err();
/// assert!(retry.is_event_already_exists());
/// assert_eq!(retry.existing_seq(), Some(seq));
/// assert_eq!(retry, Error::EventAlreadyExists(EventAlreadyExists::new(Some(seq))));
/// # Ok::<(), Error>(())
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
            | Self::StreamClosed => None,
        }
    }

    /// The error of `gotoes-localstore`'s machinery as this store's: the
    /// variant of the same name. Its `Store` variant holds an
    /// `Infallible`, since this store's reads of memory cannot fail.
    pub(crate) fn from_local(error: gotoes_localstore::Error) -> Self {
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
            Local::Store(never) => match never {},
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
