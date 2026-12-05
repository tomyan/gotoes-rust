//! The crate's error enum.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use crate::ReadFilterError;

#[cfg(test)]
mod tests;

/// Every way an operation of this crate can fail. An operation that can
/// fail in one way only returns that variant's type, which converts into
/// this enum with `From`.
///
/// Its text, its source and its [`StoreError`] kind are those of the error
/// it holds (founder decision 43), as for `gotoes::Error`: `Display` writes
/// the refusal's text, which is Go's, with the formatter passed on. It has
/// no source: no [`ReadFilterError`] has one.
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
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadFilter(refusal) => fmt::Display::fmt(refusal, formatter),
        }
    }
}

/// No `source`: the one error it holds, a [`ReadFilterError`], has none.
impl std::error::Error for Error {}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::ReadFilter(refusal) => refusal.kind(),
        }
    }
}

impl From<ReadFilterError> for Error {
    fn from(refusal: ReadFilterError) -> Self {
        Self::ReadFilter(refusal)
    }
}
