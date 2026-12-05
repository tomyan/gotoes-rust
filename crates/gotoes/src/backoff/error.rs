//! The errors an [`ErrorBackoff`](super::ErrorBackoff) yields.

use std::fmt;

use crate::{Seq, StoreError, StoreErrorKind};

/// An error an [`ErrorBackoff`](super::ErrorBackoff) yields: an error of
/// the stream it wraps, passed on, or the end of its retries.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BackoffError<E> {
    /// An error of the wrapped stream, unchanged. Its text, source, kind
    /// and existing sequence are the error's.
    Stream(E),
    /// More consecutive errors than
    /// [`max_error_retries`](super::BackoffOptions::max_error_retries).
    /// It replaces the error that went over the limit, which is dropped,
    /// as Go's channel delivers its own error in place of it.
    RetriesExceeded,
}

impl<E: fmt::Display> fmt::Display for BackoffError<E> {
    /// The error's text, or Go's `max error retries exceeded`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stream(error) => error.fmt(formatter),
            Self::RetriesExceeded => formatter.write_str("max error retries exceeded"),
        }
    }
}

impl<E: std::error::Error> std::error::Error for BackoffError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Stream(error) => error.source(),
            Self::RetriesExceeded => None,
        }
    }
}

impl<E: StoreError> StoreError for BackoffError<E> {
    /// The error's kind; `Other` for the end of the retries.
    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::Stream(error) => error.kind(),
            Self::RetriesExceeded => StoreErrorKind::Other,
        }
    }

    fn existing_seq(&self) -> Option<Seq> {
        match self {
            Self::Stream(error) => error.existing_seq(),
            Self::RetriesExceeded => None,
        }
    }

    /// The store error's.
    fn conflict_reason(&self) -> Option<crate::IdempotencyConflictReason> {
        match self {
            Self::Stream(error) => error.conflict_reason(),
            Self::RetriesExceeded => None,
        }
    }

    /// The store error's.
    fn batch_position(&self) -> Option<usize> {
        match self {
            Self::Stream(error) => error.batch_position(),
            Self::RetriesExceeded => None,
        }
    }
}
