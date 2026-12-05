//! Errors: the crate's error, and the trait through which a caller asks an
//! error of any GoToES crate which of Go's error values it stands for.

use std::fmt;

use crate::{
    DecodeError, DrawMarkerError, ParseConflictReasonError, ParseHealthError, ParseSeqError,
    PrepareError, RegisterError, ReservedKeyError, SeqOutOfRange, SeqRefError,
};

#[cfg(test)]
mod tests;

/// Which of Go's error values an error stands for. Go's callers test for
/// these with `errors.Is` and `errors.As`.
///
/// The first twelve variants are the values and types of Go's `errors.go`,
/// in Go's order. [`ReservedKey`](Self::ReservedKey) and
/// [`InvalidSeqRef`](Self::InvalidSeqRef) are refusals of this crate that a
/// store passes on. [`Other`](Self::Other) is every error Go has no value
/// for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StoreErrorKind {
    /// Go's `ErrStreamClosed`: the stream has been closed.
    StreamClosed,
    /// Go's `ErrStoreNotStarted`: a live stream was opened on a store that
    /// has not been started.
    StoreNotStarted,
    /// Go's `ErrStoreClosed`: the store has been closed.
    StoreClosed,
    /// Go's `ErrStoreReadOnly`: a write was asked of a store declared
    /// read-only.
    StoreReadOnly,
    /// Go's `ErrPrimaryUnavailable`: the read must be served by the
    /// primary, and the store has none it can use.
    PrimaryUnavailable,
    /// Go's `ErrReplicaBehind` and `ReplicaBehindError`: the replica had not
    /// reached the sequence the read asked for.
    ReplicaBehind,
    /// Go's `ErrSequenceNotCommitted` and `SequenceNotCommittedError`: the
    /// sequence the read asked for has not been assigned.
    SequenceNotCommitted,
    /// Go's `ErrEventAlreadyExists`: an identical retry of a stored event.
    EventAlreadyExists,
    /// Go's `ErrIdempotencyConflict`: an event key reused with different
    /// content.
    IdempotencyConflict,
    /// Go's `ErrEventNotFound`: a sequence has no visible event.
    EventNotFound,
    /// Go's `ErrNotSupported`: an operation the store does not support.
    NotSupported,
    /// Go's `ErrEventEvicted`: the event has been evicted from a buffer.
    EventEvicted,
    /// An event key that is reserved for the store's own rows.
    ReservedKey,
    /// A sequence reference of a batch append that is refused.
    InvalidSeqRef,
    /// An error none of Go's error values stands for.
    Other,
}

impl StoreErrorKind {
    /// The kind's name: the variant's name in snake case.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StreamClosed => "stream_closed",
            Self::StoreNotStarted => "store_not_started",
            Self::StoreClosed => "store_closed",
            Self::StoreReadOnly => "store_read_only",
            Self::PrimaryUnavailable => "primary_unavailable",
            Self::ReplicaBehind => "replica_behind",
            Self::SequenceNotCommitted => "sequence_not_committed",
            Self::EventAlreadyExists => "event_already_exists",
            Self::IdempotencyConflict => "idempotency_conflict",
            Self::EventNotFound => "event_not_found",
            Self::NotSupported => "not_supported",
            Self::EventEvicted => "event_evicted",
            Self::ReservedKey => "reserved_key",
            Self::InvalidSeqRef => "invalid_seq_ref",
            Self::Other => "other",
        }
    }
}

impl fmt::Display for StoreErrorKind {
    /// Writes the name, with a width, fill, alignment or precision in the
    /// format applied as for a string.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(self.as_str())
    }
}

/// An error of any GoToES crate, asked which of Go's error values it stands
/// for. Each crate's error type is to implement it: the error types of
/// this crate do, and those of the other crates follow in their own slices.
///
/// [`kind`](Self::kind) is the one method to write; each `is_*` method
/// compares it with one kind. There is one `is_*` method for each of Go's
/// sentinel errors and one for each of Go's functions
/// `IsEventAlreadyExists` and `IsIdempotencyConflict`; the data those carry
/// is on the concrete error.
///
/// # Examples
///
/// ```
/// use gotoes::{StoreError, StoreErrorKind, check_reserved_key};
///
/// // A carrier's quote may not be written under the store's own key.
/// let refused = check_reserved_key("system", "watermark").unwrap_err();
/// assert_eq!(refused.kind(), StoreErrorKind::ReservedKey);
/// assert!(!refused.is_store_closed());
/// ```
pub trait StoreError: std::error::Error {
    /// Which of Go's error values this error stands for.
    fn kind(&self) -> StoreErrorKind;

    /// Go's `errors.Is(err, ErrStreamClosed)`.
    fn is_stream_closed(&self) -> bool {
        self.kind() == StoreErrorKind::StreamClosed
    }

    /// Go's `errors.Is(err, ErrStoreNotStarted)`.
    fn is_store_not_started(&self) -> bool {
        self.kind() == StoreErrorKind::StoreNotStarted
    }

    /// Go's `errors.Is(err, ErrStoreClosed)`.
    fn is_store_closed(&self) -> bool {
        self.kind() == StoreErrorKind::StoreClosed
    }

    /// Go's `errors.Is(err, ErrStoreReadOnly)`.
    fn is_store_read_only(&self) -> bool {
        self.kind() == StoreErrorKind::StoreReadOnly
    }

    /// Go's `errors.Is(err, ErrPrimaryUnavailable)`.
    fn is_primary_unavailable(&self) -> bool {
        self.kind() == StoreErrorKind::PrimaryUnavailable
    }

    /// Go's `errors.Is(err, ErrReplicaBehind)`.
    fn is_replica_behind(&self) -> bool {
        self.kind() == StoreErrorKind::ReplicaBehind
    }

    /// Go's `errors.Is(err, ErrSequenceNotCommitted)`.
    fn is_sequence_not_committed(&self) -> bool {
        self.kind() == StoreErrorKind::SequenceNotCommitted
    }

    /// Whether Go's `IsEventAlreadyExists` reports true.
    fn is_event_already_exists(&self) -> bool {
        self.kind() == StoreErrorKind::EventAlreadyExists
    }

    /// Whether Go's `IsIdempotencyConflict` reports true.
    fn is_idempotency_conflict(&self) -> bool {
        self.kind() == StoreErrorKind::IdempotencyConflict
    }
}

/// An error of this crate: one of the errors its functions return. Its
/// text, its source and its kind are those of the error it holds.
///
/// # Examples
///
/// ```
/// use gotoes::{Error, Seq, StoreError, StoreErrorKind};
///
/// fn sequence_of_quote(text: &str) -> Result<Seq, Error> {
///     Ok(text.parse::<Seq>()?)
/// }
///
/// let refused = sequence_of_quote("0").unwrap_err();
/// assert_eq!(refused.to_string(), "sequence 0 is below 1");
/// assert_eq!(refused.kind(), StoreErrorKind::Other);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// An integer that is not a sequence.
    Seq(SeqOutOfRange),
    /// Text that is not a sequence.
    ParseSeq(ParseSeqError),
    /// An event key reserved for the store's own rows.
    ReservedKey(ReservedKeyError),
    /// A sequence reference refused when its marker was found or patched.
    SeqRef(SeqRefError),
    /// A sequence reference marker that could not be drawn.
    DrawMarker(DrawMarkerError),
    /// A string that is not the name of a health state or condition.
    ParseHealth(ParseHealthError),
    /// A string that is not the text of an idempotency conflict reason.
    ParseConflictReason(ParseConflictReasonError),
    /// An event of a batch that could not be prepared.
    Prepare(PrepareError),
    /// A payload type refused by a registry.
    Register(RegisterError),
    /// A stored payload that does not decode as its registered type.
    Decode(DecodeError),
}

impl Error {
    /// The error held, as a standard error, and its kind.
    fn held(&self) -> (&(dyn std::error::Error + 'static), StoreErrorKind) {
        match self {
            Self::Seq(error) => (error, error.kind()),
            Self::ParseSeq(error) => (error, error.kind()),
            Self::ReservedKey(error) => (error, error.kind()),
            Self::SeqRef(error) => (error, error.kind()),
            Self::DrawMarker(error) => (error, error.kind()),
            Self::ParseHealth(error) => (error, error.kind()),
            Self::ParseConflictReason(error) => (error, error.kind()),
            Self::Prepare(error) => (error, error.kind()),
            Self::Register(error) => (error, error.kind()),
            Self::Decode(error) => (error, error.kind()),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held().0, formatter)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.held().0.source()
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        self.held().1
    }
}

impl From<SeqOutOfRange> for Error {
    fn from(error: SeqOutOfRange) -> Self {
        Self::Seq(error)
    }
}

impl From<ParseSeqError> for Error {
    fn from(error: ParseSeqError) -> Self {
        Self::ParseSeq(error)
    }
}

impl From<ReservedKeyError> for Error {
    fn from(error: ReservedKeyError) -> Self {
        Self::ReservedKey(error)
    }
}

impl From<SeqRefError> for Error {
    fn from(error: SeqRefError) -> Self {
        Self::SeqRef(error)
    }
}

impl From<DrawMarkerError> for Error {
    fn from(error: DrawMarkerError) -> Self {
        Self::DrawMarker(error)
    }
}

impl From<ParseConflictReasonError> for Error {
    fn from(error: ParseConflictReasonError) -> Self {
        Self::ParseConflictReason(error)
    }
}

impl From<ParseHealthError> for Error {
    fn from(error: ParseHealthError) -> Self {
        Self::ParseHealth(error)
    }
}

impl From<PrepareError> for Error {
    fn from(error: PrepareError) -> Self {
        Self::Prepare(error)
    }
}

impl From<RegisterError> for Error {
    fn from(error: RegisterError) -> Self {
        Self::Register(error)
    }
}

impl From<DecodeError> for Error {
    fn from(error: DecodeError) -> Self {
        Self::Decode(error)
    }
}
