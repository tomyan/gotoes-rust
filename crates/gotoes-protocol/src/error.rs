//! The crate's error: one of the errors its functions return (founder
//! decision 4, idiom finding W-4).

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use crate::{BatchSeqRefError, ErrorDecodeError, QueryOptionsError};

#[cfg(test)]
mod tests;

/// An error of this crate: one of the errors its functions return. The
/// decoders of requests and responses return `serde`'s error, as any
/// `Deserialize` does, and are not in it.
///
/// Its text and its kind are those of the error it holds. It has no
/// source: neither error it holds has one.
///
/// # Examples
///
/// ```
/// use gotoes::{StoreError, StoreErrorKind};
/// use gotoes_protocol::{ErrorBody, Error};
/// use http::StatusCode;
///
/// fn carrier_refusal(body: &[u8]) -> Result<ErrorBody, Error> {
///     Ok(ErrorBody::decode(StatusCode::BAD_GATEWAY, body)?)
/// }
///
/// // A proxy in front of the quote server answered with HTML.
/// let refused = carrier_refusal(b"<html>bad gateway</html>").unwrap_err();
/// assert!(refused.to_string().starts_with("not an error body: "));
/// assert_eq!(refused.kind(), StoreErrorKind::Other);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A response body that is not an error body of the protocol.
    MalformedErrorBody(ErrorDecodeError),
    /// A batch refused for one of its sequence references.
    SeqRef(BatchSeqRefError),
    /// A query's options refused.
    QueryOptions(QueryOptionsError),
}

impl Error {
    /// The error held, as a standard error, and its kind.
    fn held(&self) -> (&(dyn std::error::Error + 'static), StoreErrorKind) {
        match self {
            Self::MalformedErrorBody(error) => (error, error.kind()),
            Self::SeqRef(error) => (error, error.kind()),
            Self::QueryOptions(error) => (error, error.kind()),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held().0, formatter)
    }
}

impl std::error::Error for Error {}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        self.held().1
    }

    /// The position of a [`BatchSeqRefError`]; `None` for every other
    /// error.
    fn batch_position(&self) -> Option<usize> {
        match self {
            Self::SeqRef(error) => error.batch_position(),
            _ => None,
        }
    }
}

impl From<ErrorDecodeError> for Error {
    fn from(error: ErrorDecodeError) -> Self {
        Self::MalformedErrorBody(error)
    }
}

impl From<BatchSeqRefError> for Error {
    fn from(error: BatchSeqRefError) -> Self {
        Self::SeqRef(error)
    }
}

impl From<QueryOptionsError> for Error {
    fn from(error: QueryOptionsError) -> Self {
        Self::QueryOptions(error)
    }
}
