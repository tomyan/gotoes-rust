//! The crate's error enum.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use crate::ZeroDurationError;

#[cfg(test)]
mod tests;

/// Every way an operation of this crate can fail. An operation that can
/// fail in one way only returns that variant's type, which converts into
/// this enum with `From`.
///
/// Its text, its source and its [`StoreError`] kind are those of the error
/// it holds (founder decision 43), as for `gotoes::Error`: `Display` writes
/// the held error's text with the formatter passed on, and `source()` is
/// the held error's source.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use gotoes_server::{Error, NonZeroDuration};
///
/// // A carriers' quote stream configured with no heartbeat.
/// let refusal = NonZeroDuration::try_from(Duration::ZERO).unwrap_err();
/// let error = Error::from(refusal);
/// assert_eq!(error.to_string(), "duration must be greater than zero");
/// assert!(std::error::Error::source(&error).is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A time limit of zero was refused.
    ZeroDuration(ZeroDurationError),
}

impl Error {
    /// The error held, as a standard error, and its kind.
    fn held(&self) -> (&(dyn std::error::Error + 'static), StoreErrorKind) {
        match self {
            Self::ZeroDuration(error) => (error, StoreErrorKind::Other),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held().0, formatter)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.held().0.source()
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        self.held().1
    }
}

impl From<ZeroDurationError> for Error {
    fn from(refusal: ZeroDurationError) -> Self {
        Self::ZeroDuration(refusal)
    }
}
