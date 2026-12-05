//! The error types of Go's `errors.go` that a write returns: an identical
//! retry, a conflict, and an operation a store does not support. The read
//! errors are in `read_types`. Each holds Go's data, writes Go's text, and
//! is its own [`StoreErrorDetail`].

use std::fmt;

use super::{StoreError, StoreErrorDetail, StoreErrorKind};
use crate::{IdempotencyConflictReason, Seq};

/// A sequence as Go writes it: 0 for none.
pub(super) fn go_seq(seq: Option<Seq>) -> i64 {
    seq.map_or(0, Seq::get)
}

/// Go's `ErrEventAlreadyExists`: an identical retry of a stored event, or
/// of an earlier event of the same batch.
///
/// # Examples
///
/// ```
/// use gotoes::{EventAlreadyExists, Seq, StoreError, StoreErrorDetail};
///
/// // The carrier's quote was stored at sequence 42 by an earlier attempt.
/// let retry = EventAlreadyExists::new(Some(Seq::try_from(42)?));
/// assert_eq!(retry.to_string(), "event already exists at sequence 42");
/// assert_eq!(retry.existing_seq(), Some(Seq::try_from(42)?));
/// assert!(matches!(retry.detail(), Some(StoreErrorDetail::EventAlreadyExists(_))));
/// # Ok::<(), gotoes::SeqOutOfRange>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EventAlreadyExists {
    /// The stored event's sequence; `None` for an earlier event of the
    /// same batch, which has none yet (Go's 0).
    pub seq: Option<Seq>,
}

impl EventAlreadyExists {
    /// The retry of the event stored at `seq`.
    #[must_use]
    pub const fn new(seq: Option<Seq>) -> Self {
        Self { seq }
    }
}

impl fmt::Display for EventAlreadyExists {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "event already exists at sequence {}",
            go_seq(self.seq)
        )
    }
}

impl std::error::Error for EventAlreadyExists {}

impl StoreError for EventAlreadyExists {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::EventAlreadyExists
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::EventAlreadyExists(self))
    }
}

/// Go's `ErrIdempotencyConflict`: an event key reused with different
/// content.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct IdempotencyConflict {
    /// The stored event's sequence; `None` for an earlier event of the
    /// same batch, which has none yet (Go's 0).
    pub seq: Option<Seq>,
    /// What differs.
    pub reason: IdempotencyConflictReason,
}

impl IdempotencyConflict {
    /// The conflict with the event stored at `seq`, whose content differs
    /// as `reason` says.
    #[must_use]
    pub const fn new(seq: Option<Seq>, reason: IdempotencyConflictReason) -> Self {
        Self { seq, reason }
    }
}

impl fmt::Display for IdempotencyConflict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "idempotency key conflicts with event at sequence {}: {}",
            go_seq(self.seq),
            self.reason
        )
    }
}

impl std::error::Error for IdempotencyConflict {}

impl StoreError for IdempotencyConflict {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::IdempotencyConflict
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::IdempotencyConflict(self))
    }
}

/// Go's `ErrNotSupported`: an operation a store does not support.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct NotSupported {
    /// What is not supported.
    pub operation: String,
}

impl NotSupported {
    /// The refusal of `operation`.
    #[must_use]
    pub fn new(operation: impl Into<String>) -> Self {
        Self {
            operation: operation.into(),
        }
    }
}

impl fmt::Display for NotSupported {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} is not supported", self.operation)
    }
}

impl std::error::Error for NotSupported {}

impl StoreError for NotSupported {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::NotSupported
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::NotSupported(self))
    }
}
