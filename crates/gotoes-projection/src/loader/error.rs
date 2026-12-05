//! The errors of a fast load.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use gotoes::{IdempotencyConflictReason, Seq, StoreError, StoreErrorKind};

/// Why a fast load could not start. Go: the errors `FastLoad` returns,
/// whose texts `Display` gives.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum FastLoadError<E> {
    /// The read of the latest rollup failed: `read latest rollup: ` and
    /// the error's text; `source()` is the error.
    ReadRollup(E),
    /// The latest rollup's payload does not decode as a rollup of the
    /// loader's state: `rollup event payload has the wrong projection
    /// state type`; `source()` is the decoder's error.
    DecodeRollup(Arc<serde_json::Error>),
    /// The latest rollup's `through_sequence` is below 0, or at or above
    /// the sequence of its own event: `rollup through sequence must
    /// precede its event sequence`.
    RollupThroughSeq {
        /// The rollup's `through_sequence`.
        through_seq: i64,
        /// The sequence of the rollup event.
        seq: Seq,
    },
}

impl<E: fmt::Display> fmt::Display for FastLoadError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadRollup(error) => write!(formatter, "read latest rollup: {error}"),
            Self::DecodeRollup(_) => {
                formatter.write_str("rollup event payload has the wrong projection state type")
            }
            Self::RollupThroughSeq { .. } => {
                formatter.write_str("rollup through sequence must precede its event sequence")
            }
        }
    }
}

impl<E: Error + 'static> Error for FastLoadError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ReadRollup(error) => Some(error),
            Self::DecodeRollup(error) => Some(error.as_ref()),
            Self::RollupThroughSeq { .. } => None,
        }
    }
}

impl<E> StoreError for FastLoadError<E>
where
    E: StoreError + 'static,
{
    /// The store error's kind; [`StoreErrorKind::Other`] for the others.
    fn kind(&self) -> StoreErrorKind {
        self.held_store_error()
            .map_or(StoreErrorKind::Other, StoreError::kind)
    }

    /// The held store error's; `None` for the others.
    fn existing_seq(&self) -> Option<Seq> {
        self.held_store_error().and_then(StoreError::existing_seq)
    }

    /// The held store error's; `None` for the others.
    fn conflict_reason(&self) -> Option<IdempotencyConflictReason> {
        self.held_store_error()
            .and_then(StoreError::conflict_reason)
    }

    /// The held store error's; `None` for the others.
    fn batch_position(&self) -> Option<usize> {
        self.held_store_error().and_then(StoreError::batch_position)
    }
}

impl<E> FastLoadError<E>
where
    E: StoreError + 'static,
{
    /// The store error this error holds, if it holds one.
    fn held_store_error(&self) -> Option<&(dyn StoreError + 'static)> {
        match self {
            Self::ReadRollup(error) => Some(error),
            Self::DecodeRollup(_) | Self::RollupThroughSeq { .. } => None,
        }
    }
}
