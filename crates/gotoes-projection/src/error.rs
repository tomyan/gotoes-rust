//! The crate's error: its errors that are not generic over a store's or a
//! reducer's.

use std::fmt;

use crate::{ScopeError, WriterConfigError};

/// An error of this crate that is not generic: its text and source are
/// those of the error it holds. [`FoldError`](crate::FoldError),
/// [`ReduceError`](crate::ReduceError), [`WriteError`](crate::WriteError)
/// and [`FastLoadError`](crate::FastLoadError) hold a store's or a
/// reducer's error, which this type cannot, and stay apart from it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A filter that is not one exact projection scope.
    Scope(ScopeError),
    /// A writer configuration refused.
    WriterConfig(WriterConfigError),
}

impl Error {
    fn held(&self) -> &dyn fmt::Display {
        match self {
            Self::Scope(error) => error,
            Self::WriterConfig(error) => error,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held(), formatter)
    }
}

/// No `source()`: neither error held has one, so passing it through
/// (decision 43) gives `None`, the default.
impl std::error::Error for Error {}

impl From<ScopeError> for Error {
    fn from(error: ScopeError) -> Self {
        Self::Scope(error)
    }
}

impl From<WriterConfigError> for Error {
    fn from(error: WriterConfigError) -> Self {
        Self::WriterConfig(error)
    }
}
