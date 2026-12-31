//! The errors of the machinery: what a batch, a live query or a stream
//! refuses or fails with, and why a lifecycle did not start.

use std::convert::Infallible;
use std::fmt;

use gotoes::{
    EventAlreadyExists, IdempotencyConflict, NotSupported, PrepareError, SeqRefError,
    SequenceNotCommitted,
};

#[cfg(test)]
mod tests;

/// What the machinery refuses or fails with. Each variant but
/// [`Store`](Self::Store) is the variant of the same name, meaning and
/// text of each store's own error, into which the store converts it;
/// `Store` is the store's own failure of a read the machinery asked of
/// it, handed back as it was.
///
/// Exhaustive: only the stores use it, and each converts it with one arm
/// for each variant, so a variant added later is handled in each store's
/// conversion.
///
/// # Examples
///
/// ```
/// use gotoes_localstore::Error;
///
/// let refusal: Error = Error::StoreNotStarted;
/// assert_eq!(refusal.to_string(), "store not started");
///
/// let failed: Error<String> = Error::Store("disk I/O error".to_owned());
/// assert_eq!(failed.to_string(), "disk I/O error");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error<E = Infallible> {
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
    /// The read asked for a sequence the store has not assigned: the
    /// refusal a store's historical read hands to
    /// [`QueryStream::refused`](crate::QueryStream::refused).
    SequenceNotCommitted(SequenceNotCommitted),
    /// The store has assigned every sequence there is.
    SequencesExhausted,
    /// A live query, which a store does not serve before it is started.
    StoreNotStarted,
    /// A live query, which a store does not serve once it is closed.
    StoreClosed,
    /// A live stream the store has closed.
    StreamClosed,
    /// A query option the store does not know, or the start of a
    /// snapshot's stream, asked of [`gotoes::QueryStart`].
    NotSupported(NotSupported),
    /// The store's own failure of a read the machinery asked of it.
    Store(E),
}

impl<E> Error<E> {
    /// The error of `gotoes` this error holds, whose text and source are
    /// this error's; `None` for a variant that holds none.
    fn held(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Prepare(error) => Some(error),
            Self::EventAlreadyExists(error) => Some(error),
            Self::IdempotencyConflict(error) => Some(error),
            Self::SequenceNotCommitted(error) => Some(error),
            Self::NotSupported(error) => Some(error),
            Self::SeqRef { .. }
            | Self::PatchedData { .. }
            | Self::SequencesExhausted
            | Self::StoreNotStarted
            | Self::StoreClosed
            | Self::StreamClosed
            | Self::Store(_) => None,
        }
    }
}

impl<E: fmt::Display> fmt::Display for Error<E> {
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
            Self::StoreNotStarted => formatter.write_str("store not started"),
            Self::StoreClosed => formatter.write_str("store closed"),
            Self::StreamClosed => formatter.write_str("stream closed"),
            Self::Store(error) => fmt::Display::fmt(error, formatter),
            Self::Prepare(_)
            | Self::EventAlreadyExists(_)
            | Self::IdempotencyConflict(_)
            | Self::SequenceNotCommitted(_)
            | Self::NotSupported(_) => Ok(()),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::SeqRef { source, .. } => Some(source),
            Self::Store(error) => error.source(),
            _ => self.held().and_then(std::error::Error::source),
        }
    }
}

/// Why [`Lifecycle::start`](crate::Lifecycle::start) did not start. Each
/// store converts it into its own `StartError`, whose texts put the
/// store's name before these.
///
/// Exhaustive, for the reason [`Error`] is.
///
/// # Examples
///
/// ```
/// use gotoes_localstore::StartError;
///
/// assert_eq!(StartError::AlreadyStarted.to_string(), "store already started");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartError {
    /// The lifecycle was started before.
    AlreadyStarted,
    /// The lifecycle was closed; a closed store is not started again.
    Closed,
    /// `start` was called outside a Tokio runtime, which the erasure of
    /// expired events runs on.
    NoRuntime,
}

impl fmt::Display for StartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::AlreadyStarted => "store already started",
            Self::Closed => "store closed; a closed store cannot be started",
            Self::NoRuntime => {
                "start needs a Tokio runtime to run the erasure of expired events on"
            }
        })
    }
}

impl std::error::Error for StartError {}
