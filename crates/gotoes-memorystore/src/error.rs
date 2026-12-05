//! The crate's error: every refusal the store returns.

use std::fmt;

use gotoes::{
    IdempotencyConflictReason, PrepareError, Seq, SeqRefError, StoreError, StoreErrorKind,
};

#[cfg(test)]
mod tests;

/// An error the memory store returns.
///
/// `Prepare` gives the text, the source and the kind of the error it
/// holds. The others give Go's text, with `0` written for a
/// sequence that is `None`, as Go writes the 0 it uses for no sequence.
///
/// # Examples
///
/// ```
/// use gotoes::{EventParams, EventStore, Payload, StoreError};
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
/// assert_eq!(retry, Error::EventAlreadyExists { seq: Some(seq) });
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
    EventAlreadyExists {
        /// The stored event's sequence; `None` for an earlier event of
        /// the same batch, which has none yet.
        seq: Option<Seq>,
    },
    /// An event key reused with different content.
    IdempotencyConflict {
        /// The stored event's sequence; `None` for an earlier event of
        /// the same batch, which has none yet.
        seq: Option<Seq>,
        /// What differs.
        reason: IdempotencyConflictReason,
    },
    /// No visible event has the sequence.
    EventNotFound {
        /// The sequence asked for.
        seq: Seq,
    },
    /// The read asked for a sequence the store has not assigned.
    SequenceNotCommitted {
        /// The sequence the read asked for at least.
        wanted: Seq,
        /// The highest sequence assigned; `None` when there is none.
        highest: Option<Seq>,
    },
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
    /// that `gotoes` adds after this store was written.
    NotSupported {
        /// What is not supported: `this start` or `this delivery`.
        operation: &'static str,
    },
}

/// A sequence as Go writes it: 0 for none.
fn go_seq(seq: Option<Seq>) -> i64 {
    seq.map_or(0, Seq::get)
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => fmt::Display::fmt(error, formatter),
            Self::SeqRef { position, source } => {
                write!(formatter, "prepare event {position}: {source}")
            }
            Self::PatchedData { position, detail } => write!(
                formatter,
                "prepare event {position}: the payload with its sequences is not JSON: {detail}"
            ),
            Self::EventAlreadyExists { seq } => {
                write!(
                    formatter,
                    "event already exists at sequence {}",
                    go_seq(*seq)
                )
            }
            Self::IdempotencyConflict { seq, reason } => write!(
                formatter,
                "idempotency key conflicts with event at sequence {}: {reason}",
                go_seq(*seq)
            ),
            Self::EventNotFound { seq } => write!(formatter, "event with sequence {seq} not found"),
            Self::SequenceNotCommitted { wanted, highest } => write!(
                formatter,
                "the read asked for at least sequence {wanted}, and the highest sequence the store has assigned is {}",
                go_seq(*highest)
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
            Self::NotSupported { operation } => write!(formatter, "{operation} is not supported"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Prepare(error) => error.source(),
            Self::SeqRef { source, .. } => Some(source),
            Self::PatchedData { .. }
            | Self::EventAlreadyExists { .. }
            | Self::IdempotencyConflict { .. }
            | Self::EventNotFound { .. }
            | Self::SequenceNotCommitted { .. }
            | Self::SequenceNotAvailable { .. }
            | Self::SequencesExhausted
            | Self::StoreNotStarted
            | Self::StoreClosed
            | Self::StreamClosed
            | Self::NotSupported { .. } => None,
        }
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::Prepare(error) => error.kind(),
            Self::SeqRef { source, .. } => source.kind(),
            Self::EventAlreadyExists { .. } => StoreErrorKind::EventAlreadyExists,
            Self::IdempotencyConflict { .. } => StoreErrorKind::IdempotencyConflict,
            Self::EventNotFound { .. } => StoreErrorKind::EventNotFound,
            Self::SequenceNotCommitted { .. } => StoreErrorKind::SequenceNotCommitted,
            Self::StoreNotStarted => StoreErrorKind::StoreNotStarted,
            Self::StoreClosed => StoreErrorKind::StoreClosed,
            Self::StreamClosed => StoreErrorKind::StreamClosed,
            Self::NotSupported { .. } => StoreErrorKind::NotSupported,
            Self::PatchedData { .. }
            | Self::SequenceNotAvailable { .. }
            | Self::SequencesExhausted => StoreErrorKind::Other,
        }
    }

    /// The stored event's sequence, for an identical retry or a conflict
    /// with a stored event; `None` otherwise.
    fn existing_seq(&self) -> Option<Seq> {
        match self {
            Self::EventAlreadyExists { seq } | Self::IdempotencyConflict { seq, .. } => *seq,
            _ => None,
        }
    }

    /// The reason of a conflict; `None` otherwise.
    fn conflict_reason(&self) -> Option<IdempotencyConflictReason> {
        match self {
            Self::IdempotencyConflict { reason, .. } => Some(*reason),
            _ => None,
        }
    }

    /// The position of the event refused while the batch was prepared;
    /// `None` otherwise, a duplicate included, as Go's errors carry none.
    fn batch_position(&self) -> Option<usize> {
        match self {
            Self::Prepare(error) => error.batch_position(),
            Self::SeqRef { position, .. } => Some(*position),
            _ => None,
        }
    }
}

impl From<PrepareError> for Error {
    fn from(error: PrepareError) -> Self {
        Self::Prepare(error)
    }
}
