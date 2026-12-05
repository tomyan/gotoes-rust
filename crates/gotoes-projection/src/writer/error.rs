//! What a write gives: the rollup event, or why it was not appended.

use std::error::Error;
use std::fmt;

use gotoes::{Seq, StoreError};

use crate::{FoldError, Rollup};

/// The rollup event a write appended, or found already appended: its
/// sequence and its payload. Go: `WriteResult`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteResult<S> {
    /// The sequence of the rollup event.
    pub seq: Seq,
    /// The rollup.
    pub rollup: Rollup<S>,
}

/// Why a write appended no rollup. `Display` is Go's text,
/// `append projection rollup: ` and the error's; `source()` is the error
/// held.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteError<E, R> {
    /// The store refused the append.
    Store(E),
    /// The fold of the snapshot failed.
    Fold(FoldError<E, R>),
}

impl<E: fmt::Display, R: fmt::Display> fmt::Display for WriteError<E, R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("append projection rollup: ")?;
        match self {
            Self::Store(error) => fmt::Display::fmt(error, formatter),
            Self::Fold(error) => fmt::Display::fmt(error, formatter),
        }
    }
}

impl<E, R> Error for WriteError<E, R>
where
    E: Error + 'static,
    R: Error + 'static,
{
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Store(error) => Some(error),
            Self::Fold(error) => Some(error),
        }
    }
}

impl<E, R> StoreError for WriteError<E, R>
where
    E: StoreError + 'static,
    R: Error + 'static,
{
    /// The held error's kind.
    fn kind(&self) -> gotoes::StoreErrorKind {
        match self {
            Self::Store(error) => error.kind(),
            Self::Fold(error) => error.kind(),
        }
    }

    /// The held error's.
    fn existing_seq(&self) -> Option<Seq> {
        match self {
            Self::Store(error) => error.existing_seq(),
            Self::Fold(error) => error.existing_seq(),
        }
    }
}
