//! The crate's error enum.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use crate::{StreamRequestError, ZeroDurationError};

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
/// use gotoes::QueryOptions;
/// use gotoes_server::{Error, stream_options};
///
/// // A client resuming a stream of carriers' quotes sends a negative id.
/// let header = http::HeaderValue::from_static("-7");
/// let refusal = stream_options(&QueryOptions::default(), Some(&header)).unwrap_err();
/// let error = Error::from(refusal);
/// assert_eq!(error.to_string(), "invalid Last-Event-ID");
/// let source = std::error::Error::source(&error).map(ToString::to_string);
/// assert_eq!(source.as_deref(), Some("sequence -7 is below 1"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A stream request was refused before any stream header.
    StreamRequest(StreamRequestError),
    /// A time limit of zero was refused.
    ZeroDuration(ZeroDurationError),
}

impl Error {
    /// The error held, as a standard error, and its kind.
    fn held(&self) -> (&(dyn std::error::Error + 'static), StoreErrorKind) {
        match self {
            Self::StreamRequest(error) => (error, error.kind()),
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

impl From<StreamRequestError> for Error {
    fn from(refusal: StreamRequestError) -> Self {
        Self::StreamRequest(refusal)
    }
}

impl From<ZeroDurationError> for Error {
    fn from(refusal: ZeroDurationError) -> Self {
        Self::ZeroDuration(refusal)
    }
}
