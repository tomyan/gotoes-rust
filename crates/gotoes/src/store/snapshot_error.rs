//! The error of a snapshot append. Go returns the builder's error or the
//! store's as one `error` (`memorystore/snapshot_append.go`,
//! `postgresstore/snapshot_append.go`).

use std::fmt;

use crate::{StoreError, StoreErrorKind};

/// Why [`append_event_from_snapshot`] failed: the store's error, or the
/// builder's, each unchanged. Its text and source are those of the error
/// it holds.
///
/// [`append_event_from_snapshot`]: crate::ConsistentSnapshotStore::append_event_from_snapshot
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotError<S, B> {
    /// The store failed: reading the snapshot, or appending.
    Store(S),
    /// The builder returned an error.
    Build(B),
}

impl<S: fmt::Display, B: fmt::Display> fmt::Display for SnapshotError<S, B> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => error.fmt(formatter),
            Self::Build(error) => error.fmt(formatter),
        }
    }
}

impl<S, B> std::error::Error for SnapshotError<S, B>
where
    S: std::error::Error,
    B: std::error::Error,
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Store(error) => error.source(),
            Self::Build(error) => error.source(),
        }
    }
}

impl<S, B> StoreError for SnapshotError<S, B>
where
    S: StoreError,
    B: std::error::Error,
{
    /// The store error's kind; `Other` for the builder's.
    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::Store(error) => error.kind(),
            Self::Build(_) => StoreErrorKind::Other,
        }
    }

    /// The store error's.
    fn existing_seq(&self) -> Option<crate::Seq> {
        match self {
            Self::Store(error) => error.existing_seq(),
            Self::Build(_) => None,
        }
    }

    /// The store error's.
    fn conflict_reason(&self) -> Option<crate::IdempotencyConflictReason> {
        match self {
            Self::Store(error) => error.conflict_reason(),
            Self::Build(_) => None,
        }
    }

    /// The store error's.
    fn batch_position(&self) -> Option<usize> {
        match self {
            Self::Store(error) => error.batch_position(),
            Self::Build(_) => None,
        }
    }
}
