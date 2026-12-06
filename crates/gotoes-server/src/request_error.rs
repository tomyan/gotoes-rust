//! Why the stream route refuses a request's `Last-Event-ID` header.

use std::fmt;

use gotoes::ParseSeqError;

#[cfg(test)]
mod tests;

/// Why a `Last-Event-ID` value names no place to resume from. The stream
/// route answers either with 400 and kind `invalid_request`, before any
/// stream header. Crate-private since founder decision 52: nothing public
/// returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StreamRequestError {
    /// The value is not a sequence and not 0. The reason is carried and is
    /// the error's source.
    InvalidLastEventId(ParseSeqError),
    /// The value holds a byte that is neither visible ASCII nor a tab,
    /// which `HeaderValue::to_str` refuses, so it is not text and not a
    /// sequence. A tab is read as text, and refused as
    /// [`StreamRequestError::InvalidLastEventId`].
    LastEventIdNotText,
}

impl fmt::Display for StreamRequestError {
    /// Go's text for both, `invalid Last-Event-ID` (`sse/query_options.go`).
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid Last-Event-ID")
    }
}

impl std::error::Error for StreamRequestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidLastEventId(reason) => Some(reason),
            Self::LastEventIdNotText => None,
        }
    }
}
