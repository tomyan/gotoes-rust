//! The kinds of Go's error values, and the trait through which a caller
//! asks an error of any GoToES crate which of them it stands for.

use std::fmt;

use crate::{
    EventAlreadyExists, EventEvicted, EventNotFound, IdempotencyConflict,
    IdempotencyConflictReason, NotSupported, ReplicaBehind, Seq, SequenceNotCommitted,
};

/// Which of Go's error values an error stands for. Go's callers test for
/// these with `errors.Is` and `errors.As`.
///
/// The first twelve variants are the values and types of Go's `errors.go`,
/// in Go's order. [`ReservedKey`](Self::ReservedKey) and
/// [`InvalidSeqRef`](Self::InvalidSeqRef) are refusals of this crate that a
/// store passes on. [`WaitTimeout`](Self::WaitTimeout) is a wait the store's
/// own deadline ended, which Go returns untyped. [`Other`](Self::Other) is
/// every error Go has no value for.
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
    /// A wait for a sequence that the store's own deadline ended before
    /// the sequence was visible to queries. Go's PostgreSQL store returns
    /// an untyped error for it (founder decision 55); a server answers it
    /// as it answers its own time limit.
    WaitTimeout,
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
            Self::WaitTimeout => "wait_timeout",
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
/// for. The error types of every GoToES crate implement it.
///
/// [`kind`](Self::kind) is the one method to write; each `is_*` method
/// compares it with one kind. There is one `is_*` method for each of Go's
/// sentinel errors and one for each of Go's functions
/// `IsEventAlreadyExists` and `IsIdempotencyConflict`; the data those carry
/// is read through [`detail`](Self::detail).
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

    /// Which of Go's error types this error is or holds, with its data:
    /// Go's `errors.As` with a target of one of them, and the typed value
    /// `IsEventAlreadyExists` and `IsIdempotencyConflict` return. The
    /// variant agrees with [`kind`](Self::kind). `None` for an error that
    /// is none of them and holds none, a sentinel kind among them.
    ///
    /// Provided as the detail of
    /// [`held_store_error`](Self::held_store_error), so a wrapper does not
    /// write it; each of Go's error types gives itself.
    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        self.held_store_error()?.detail()
    }

    /// The store error this error holds and passes through, as Go's
    /// `fmt.Errorf("...: %w")` wraps one: the error whose
    /// [`detail`](Self::detail) and [`batch_position`](Self::batch_position)
    /// are this error's. Not [`source`](std::error::Error::source): a
    /// wrapper that writes the held error's text gives the held error's
    /// source as its own. Provided as `None`, for an error that holds no
    /// store error.
    fn held_store_error(&self) -> Option<&dyn StoreError> {
        None
    }

    /// The sequence of the stored event an
    /// [`EventAlreadyExists`](StoreErrorKind::EventAlreadyExists) or
    /// [`IdempotencyConflict`](StoreErrorKind::IdempotencyConflict) error
    /// names: Go's `Sequence` of `ErrEventAlreadyExists` and
    /// `ErrIdempotencyConflict`, which code generic over a store reads.
    /// `None` for every other error, and where Go's `Sequence` is 0 (an
    /// event repeated inside one batch). Provided as the held error's
    /// ([`held_store_error`](Self::held_store_error)), and for an error that
    /// holds none, the `seq` of its [`detail`](Self::detail).
    fn existing_seq(&self) -> Option<Seq> {
        if let Some(held) = self.held_store_error() {
            return held.existing_seq();
        }
        match self.detail()? {
            StoreErrorDetail::EventAlreadyExists(error) => error.seq,
            StoreErrorDetail::IdempotencyConflict(error) => error.seq,
            _ => None,
        }
    }

    /// How the stored event of an
    /// [`IdempotencyConflict`](StoreErrorKind::IdempotencyConflict) error
    /// differs: Go's `Reason` of `ErrIdempotencyConflict`, which an error
    /// body of the wire protocol carries. `None` for every other error.
    /// Provided as the held error's, and for an error that holds none, the
    /// `reason` of its [`detail`](Self::detail).
    fn conflict_reason(&self) -> Option<IdempotencyConflictReason> {
        if let Some(held) = self.held_store_error() {
            return held.conflict_reason();
        }
        match self.detail()? {
            StoreErrorDetail::IdempotencyConflict(error) => Some(error.reason),
            _ => None,
        }
    }

    /// The position in a batch of the event the error is about, for an
    /// error that refuses one event of a batch: the `position` an error
    /// body of the wire protocol carries. Go has no such value; its stores
    /// name the position only in the text of a preparing error. `None` when
    /// the error is not about one event, or the store does not know which.
    /// Provided as the position of
    /// [`held_store_error`](Self::held_store_error); an error that knows a
    /// position returns it.
    fn batch_position(&self) -> Option<usize> {
        self.held_store_error()?.batch_position()
    }
}

/// One of the error types of Go's `errors.go`, borrowed from the error
/// that is it or holds it: what [`StoreError::detail`] returns. A caller
/// matches the variant and reads the type's fields, as Go's caller reads
/// the struct `errors.As` filled.
///
/// # Examples
///
/// ```
/// use gotoes::{ReplicaBehind, Seq, StoreError, StoreErrorDetail};
///
/// fn how_far_behind(error: &dyn StoreError) -> Option<String> {
///     match error.detail()? {
///         StoreErrorDetail::ReplicaBehind(behind) => Some(behind.endpoint.clone()),
///         _ => None,
///     }
/// }
///
/// let behind = ReplicaBehind::new("quotes replica", Seq::try_from(12)?, None);
/// assert_eq!(how_far_behind(&behind).as_deref(), Some("quotes replica"));
/// # Ok::<(), gotoes::SeqOutOfRange>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StoreErrorDetail<'a> {
    /// Go's `ErrEventAlreadyExists`.
    EventAlreadyExists(&'a EventAlreadyExists),
    /// Go's `ErrIdempotencyConflict`.
    IdempotencyConflict(&'a IdempotencyConflict),
    /// Go's `ErrEventNotFound`.
    EventNotFound(&'a EventNotFound),
    /// Go's `ErrNotSupported`.
    NotSupported(&'a NotSupported),
    /// Go's `ErrEventEvicted`.
    EventEvicted(&'a EventEvicted),
    /// Go's `ReplicaBehindError`.
    ReplicaBehind(&'a ReplicaBehind),
    /// Go's `SequenceNotCommittedError`.
    SequenceNotCommitted(&'a SequenceNotCommitted),
}
