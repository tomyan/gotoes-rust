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
/// `source()` returns the variant's error, whose text says why. `Display`
/// writes what failed, without that text, so a report that walks the
/// chain of sources writes each text once. Its [`StoreError`] kind is that
/// of the variant's error.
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
/// assert_eq!(error.to_string(), "stream request refused");
/// let source = std::error::Error::source(&error).map(ToString::to_string);
/// assert_eq!(source.as_deref(), Some("invalid Last-Event-ID"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A stream request was refused before any stream header.
    StreamRequest(StreamRequestError),
    /// A time limit of zero was refused.
    ZeroDuration(ZeroDurationError),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::StreamRequest(_) => "stream request refused",
            Self::ZeroDuration(_) => "duration refused",
        })
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::StreamRequest(refusal) => Some(refusal),
            Self::ZeroDuration(refusal) => Some(refusal),
        }
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        match self {
            Self::StreamRequest(refusal) => refusal.kind(),
            Self::ZeroDuration(_) => StoreErrorKind::Other,
        }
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
