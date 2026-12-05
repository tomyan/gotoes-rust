//! The crate's error enum.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use crate::{EmptyScope, ReadFilterError};

#[cfg(test)]
mod tests;

/// Every way an operation of this crate can fail. An operation that can
/// fail in one way only returns that variant's type, which converts into
/// this enum with `From`.
///
/// Its text, its source and its [`StoreError`] kind are those of the error
/// it holds (founder decision 43), as for `gotoes::Error`: `Display` writes
/// the refusal's text, which is Go's, with the formatter passed on. It has
/// no source: no [`ReadFilterError`] and no [`EmptyScope`] has one.
///
/// # Examples
///
/// ```
/// use gotoes_authorise::{Error, ReadGrant};
///
/// // A quote service's grant of carriers' quotes that names no filter.
/// let refusal = ReadGrant::try_from(Vec::new()).unwrap_err();
/// let error = Error::from(refusal);
/// assert_eq!(error.to_string(), "read grant must contain at least one filter");
/// assert!(std::error::Error::source(&error).is_none());
/// ```
#[non_exhaustive]
#[derive(Debug)]
pub enum Error {
    /// A read grant, a client's filters or their intersection was refused.
    ReadFilter(ReadFilterError),
    /// A write grant was refused: its scope was empty.
    EmptyScope(EmptyScope),
}

impl Error {
    /// The error held, as a standard error, and its kind.
    fn held(&self) -> (&(dyn std::error::Error + 'static), StoreErrorKind) {
        match self {
            Self::ReadFilter(refusal) => (refusal, refusal.kind()),
            Self::EmptyScope(refusal) => (refusal, refusal.kind()),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held().0, formatter)
    }
}

/// No `source`: no error it holds, a [`ReadFilterError`] or an
/// [`EmptyScope`], has one. It is not written as `self.held().0.source()`,
/// because that returns `None` for every variant too, and no test could
/// tell it from the default.
impl std::error::Error for Error {}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        self.held().1
    }
}

impl From<ReadFilterError> for Error {
    fn from(refusal: ReadFilterError) -> Self {
        Self::ReadFilter(refusal)
    }
}

impl From<EmptyScope> for Error {
    fn from(refusal: EmptyScope) -> Self {
        Self::EmptyScope(refusal)
    }
}
