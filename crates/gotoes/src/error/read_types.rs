//! The error types of Go's `errors.go` that a read returns. Each holds
//! Go's data, writes Go's text, and is its own [`StoreErrorDetail`].

use std::fmt;

use super::go_types::go_seq;
use super::{StoreError, StoreErrorDetail, StoreErrorKind};
use crate::Seq;

/// Go's `ErrEventNotFound`: no visible event has the sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EventNotFound {
    /// The sequence asked for.
    pub seq: Seq,
}

impl EventNotFound {
    /// The refusal of a read of the event at `seq`.
    #[must_use]
    pub const fn new(seq: Seq) -> Self {
        Self { seq }
    }
}

impl fmt::Display for EventNotFound {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "event with sequence {} not found", self.seq)
    }
}

impl std::error::Error for EventNotFound {}

impl StoreError for EventNotFound {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::EventNotFound
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::EventNotFound(self))
    }
}

/// Go's `ErrEventEvicted`: the event has been evicted from a buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EventEvicted {
    /// The sequence asked for.
    pub requested_seq: Seq,
    /// The oldest sequence the buffer holds.
    pub oldest_seq: Seq,
}

impl EventEvicted {
    /// The refusal of `requested_seq`, below the buffer's `oldest_seq`.
    #[must_use]
    pub const fn new(requested_seq: Seq, oldest_seq: Seq) -> Self {
        Self {
            requested_seq,
            oldest_seq,
        }
    }
}

impl fmt::Display for EventEvicted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "event {} has been evicted from buffer (oldest available: {})",
            self.requested_seq, self.oldest_seq
        )
    }
}

impl std::error::Error for EventEvicted {}

impl StoreError for EventEvicted {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::EventEvicted
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::EventEvicted(self))
    }
}

/// Go's `ReplicaBehindError`: the replica had not reached the sequence the
/// read asked for when the read's deadline passed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReplicaBehind {
    /// The replica's name.
    pub endpoint: String,
    /// The sequence the read asked for.
    pub wanted: Seq,
    /// The highest sequence up to which the replica was shown to hold
    /// every sequence; `None` for none (Go's 0).
    pub reached: Option<Seq>,
}

impl ReplicaBehind {
    /// The replica `endpoint`, which had reached `reached` of `wanted`.
    #[must_use]
    pub fn new(endpoint: impl Into<String>, wanted: Seq, reached: Option<Seq>) -> Self {
        Self {
            endpoint: endpoint.into(),
            wanted,
            reached,
        }
    }
}

impl fmt::Display for ReplicaBehind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "endpoint {} had reached sequence {} when the read's deadline passed; the read asked for at least {}",
            self.endpoint,
            go_seq(self.reached),
            self.wanted
        )
    }
}

impl std::error::Error for ReplicaBehind {}

impl StoreError for ReplicaBehind {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::ReplicaBehind
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::ReplicaBehind(self))
    }
}

/// Go's `SequenceNotCommittedError`: the read asked for at least a
/// sequence the store has not assigned.
///
/// # Examples
///
/// ```
/// use gotoes::{Seq, SequenceNotCommitted, StoreError, StoreErrorDetail};
///
/// // A read of the quotes up to sequence 40, of a store that has assigned 31.
/// let refused = SequenceNotCommitted::new(Seq::try_from(40)?, Some(Seq::try_from(31)?));
/// let Some(StoreErrorDetail::SequenceNotCommitted(detail)) = refused.detail() else {
///     panic!("a sequence not committed");
/// };
/// assert_eq!(detail.highest, Some(Seq::try_from(31)?));
/// # Ok::<(), gotoes::SeqOutOfRange>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SequenceNotCommitted {
    /// The sequence the read asked for.
    pub wanted: Seq,
    /// The highest sequence the store had assigned; `None` for none (Go's
    /// 0).
    pub highest: Option<Seq>,
}

impl SequenceNotCommitted {
    /// The refusal of a read of `wanted`, above `highest`.
    #[must_use]
    pub const fn new(wanted: Seq, highest: Option<Seq>) -> Self {
        Self { wanted, highest }
    }
}

impl fmt::Display for SequenceNotCommitted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the read asked for at least sequence {}, and the highest sequence the store has assigned is {}",
            self.wanted,
            go_seq(self.highest)
        )
    }
}

impl std::error::Error for SequenceNotCommitted {}

impl StoreError for SequenceNotCommitted {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::SequenceNotCommitted
    }

    fn detail(&self) -> Option<StoreErrorDetail<'_>> {
        Some(StoreErrorDetail::SequenceNotCommitted(self))
    }
}
