//! The errors of a fold: a reducer's refusal of one event, and a stream's
//! error. Go: the errors `Fold` and `Loader.Next` return.

use std::error::Error;
use std::fmt;

use gotoes::{Seq, StoreError, StoreErrorKind};

/// A reducer's refusal of the event at `seq`. `Display` is Go's text,
/// `reduce event at sequence N: ` and the reducer's; `source()` is the
/// reducer's error.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReduceError<E> {
    /// The sequence of the event refused.
    pub seq: Seq,
    /// The reducer's error.
    pub source: E,
}

impl<E: fmt::Display> fmt::Display for ReduceError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "reduce event at sequence {}: {}",
            self.seq, self.source
        )
    }
}

impl<E: Error + 'static> Error for ReduceError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// Why a fold stopped before its stream ended.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FoldError<E, R> {
    /// The stream's error. `Display` is Go's text, `read event stream: `
    /// and the error's; `source()` is the error.
    Stream(E),
    /// The reducer's refusal of an event, as it is.
    Reduce(ReduceError<R>),
}

impl<E, R> From<ReduceError<R>> for FoldError<E, R> {
    fn from(error: ReduceError<R>) -> Self {
        Self::Reduce(error)
    }
}

impl<E: fmt::Display, R: fmt::Display> fmt::Display for FoldError<E, R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stream(error) => write!(formatter, "read event stream: {error}"),
            Self::Reduce(error) => fmt::Display::fmt(error, formatter),
        }
    }
}

impl<E, R> Error for FoldError<E, R>
where
    E: Error + 'static,
    R: Error + 'static,
{
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Stream(error) => Some(error),
            Self::Reduce(error) => error.source(),
        }
    }
}

impl<E, R> StoreError for FoldError<E, R>
where
    E: StoreError + 'static,
    R: Error + 'static,
{
    /// The stream error's kind; [`StoreErrorKind::Other`] for a reducer's.
    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::Stream(error) => error.kind(),
            Self::Reduce(_) => StoreErrorKind::Other,
        }
    }

    /// The stream error's; `None` for a reducer's.
    fn existing_seq(&self) -> Option<Seq> {
        match self {
            Self::Stream(error) => error.existing_seq(),
            Self::Reduce(_) => None,
        }
    }
}
