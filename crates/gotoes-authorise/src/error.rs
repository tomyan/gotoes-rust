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
/// `source()` returns the variant's error, whose text is Go's. `Display`
/// writes what failed, without that text, so a report that walks the chain
/// of sources writes each text once. Its [`StoreError`] kind is that of the
/// variant's error.
///
/// # Examples
///
/// ```
/// use gotoes_authorise::{Error, ReadGrant};
///
/// let refusal = ReadGrant::try_from(Vec::new()).unwrap_err();
/// let error = Error::from(refusal);
/// assert_eq!(error.to_string(), "read filters refused");
/// let source = std::error::Error::source(&error).map(ToString::to_string);
/// assert_eq!(source.as_deref(), Some("read grant must contain at least one filter"));
/// ```
#[non_exhaustive]
#[derive(Debug)]
pub enum Error {
    /// A read grant, a client's filters or their intersection was refused.
    ReadFilter(ReadFilterError),
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadFilter(_) => out.write_str("read filters refused"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadFilter(refusal) => Some(refusal),
        }
    }
}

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
