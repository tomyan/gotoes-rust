//! Why a stream request is refused before any stream header is written.

use std::fmt;

use gotoes::{ParseSeqError, StoreError, StoreErrorKind};
use gotoes_protocol::QueryOptionsError;
use http::StatusCode;

#[cfg(test)]
mod tests;

/// Why [`crate::stream_options`] refused a stream request: every reason a
/// stream request is refused before streaming, whether the fault is the
/// request's or the server's configuration's. [`StreamRequestError::status`]
/// says which; a handler answers with that status and the error's text,
/// before any stream header. The stream route of [`crate::Server`] reads
/// only `Last-Event-ID` this way, and answers its refusal with 400 and kind
/// `invalid_request`.
///
/// # Examples
///
/// ```
/// use gotoes::QueryOptions;
/// use gotoes_server::{StreamRequestError, stream_options};
///
/// // A client resuming a stream of carriers' quotes names no sequence.
/// let header = http::HeaderValue::from_static("quote-7");
/// let refusal = stream_options(&QueryOptions::default(), Some(&header)).unwrap_err();
/// assert!(matches!(refusal, StreamRequestError::InvalidLastEventId(_)));
/// assert_eq!(refusal.status(), http::StatusCode::BAD_REQUEST);
/// assert_eq!(refusal.to_string(), "invalid Last-Event-ID");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StreamRequestError {
    /// The `Last-Event-ID` header is not a sequence and not 0. The reason
    /// is carried and is the error's source.
    InvalidLastEventId(ParseSeqError),
    /// The `Last-Event-ID` header holds a byte that is neither visible
    /// ASCII nor a tab, which `HeaderValue::to_str` refuses, so it is not
    /// text and not a sequence. A tab is read as text, and refused as
    /// [`StreamRequestError::InvalidLastEventId`].
    LastEventIdNotText,
    /// The configured options ask for a historical read from the primary,
    /// which a live query cannot make.
    FromPrimaryOnLiveQuery,
    /// The configured options ask for a historical read that waits for a
    /// sequence, which a live query cannot make.
    AtLeastSequenceOnLiveQuery,
}

impl StreamRequestError {
    /// The HTTP status to answer with: 400 Bad Request for a
    /// `Last-Event-ID` that is not a sequence, and 500 Internal Server Error for configured
    /// options a live query cannot use, which are the server's fault and
    /// not the request's.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self {
            Self::InvalidLastEventId(_) | Self::LastEventIdNotText => StatusCode::BAD_REQUEST,
            Self::FromPrimaryOnLiveQuery | Self::AtLeastSequenceOnLiveQuery => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }
}

impl fmt::Display for StreamRequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLastEventId(_) | Self::LastEventIdNotText => {
                formatter.write_str("invalid Last-Event-ID")
            }
            // Go's store's texts (`internal/store/query_options.go`,
            // `fromPrimaryLiveError` and `atLeastSequenceLiveError`), which
            // `gotoes-protocol` writes.
            Self::FromPrimaryOnLiveQuery => {
                QueryOptionsError::FromPrimaryOnLiveQuery.fmt(formatter)
            }
            Self::AtLeastSequenceOnLiveQuery => {
                QueryOptionsError::AtLeastSequenceOnLiveQuery.fmt(formatter)
            }
        }
    }
}

impl std::error::Error for StreamRequestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidLastEventId(reason) => Some(reason),
            Self::LastEventIdNotText
            | Self::FromPrimaryOnLiveQuery
            | Self::AtLeastSequenceOnLiveQuery => None,
        }
    }
}

impl StoreError for StreamRequestError {
    /// [`StoreErrorKind::Other`]: none of Go's error values stands for a
    /// refused stream request.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
