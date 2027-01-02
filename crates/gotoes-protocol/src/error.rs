//! The crate's error: one of the errors its functions return (founder
//! decision 4, idiom finding W-4).

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};

use crate::{BatchSeqRefError, ErrorDecodeError, QueryOptionsError, StartDecodeError};

#[cfg(test)]
mod tests;

/// An error of this crate: one of the errors its functions return. The
/// decoders of requests and responses return `serde`'s error, as any
/// `Deserialize` does, and are not in it.
///
/// Its text and its kind are those of the error it holds. It has no
/// source: no error it holds has one.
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
    /// A start line or a start frame's data that is not one the answer to
    /// the request may carry.
    MalformedStart(StartDecodeError),
}

impl Error {
    /// The error held, as a store error: its text, source and kind are this
    /// error's.
    fn held(&self) -> &(dyn StoreError + 'static) {
        match self {
            Self::MalformedErrorBody(error) => error,
            Self::SeqRef(error) => error,
            Self::QueryOptions(error) => error,
            Self::MalformedStart(error) => error,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held(), formatter)
    }
}

impl std::error::Error for Error {}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        self.held().kind()
    }

    /// The error held, whose details are this error's: the position of a
    /// [`BatchSeqRefError`].
    fn held_store_error(&self) -> Option<&dyn StoreError> {
        Some(self.held())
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

impl From<StartDecodeError> for Error {
    fn from(error: StartDecodeError) -> Self {
        Self::MalformedStart(error)
    }
}
