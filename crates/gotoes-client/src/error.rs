//! The crate's error: one of the errors its methods return (founder
//! decisions 4 and 43).

use std::fmt;

use gotoes::{PrepareError, Seq, StoreError, StoreErrorKind};

use crate::{BaseUrlError, EncodeError, Refusal, ResponseError, TransportError, UnsupportedQuery};

/// An error of a [`Client`](crate::Client) method.
///
/// Its text, its source and its kind are those of the error it holds.
///
/// # Examples
///
/// ```
/// use gotoes::{StoreError, StoreErrorKind};
/// use gotoes_client::Error;
///
/// fn worth_reporting(error: &Error) -> bool {
///     // An identical retry of a quote already stored is not a failure.
///     error.kind() != StoreErrorKind::EventAlreadyExists
/// }
/// # let _ = worth_reporting;
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Error {
    /// The server refused the request with an error body of the protocol.
    Refused(Refusal),
    /// The server's response is not one the protocol allows.
    Response(ResponseError),
    /// The request was not answered.
    Transport(TransportError),
    /// An event was refused before anything was sent, as a store refuses
    /// it.
    Prepare(PrepareError),
    /// The request could not be written as JSON, so it was not sent.
    Encode(EncodeError),
    /// A base URL a client cannot send requests to: the one error of
    /// [`Client::new`](crate::Client::new), which converts into this.
    BaseUrl(BaseUrlError),
    /// A query the protocol cannot carry, so it was not sent.
    NotSupported(UnsupportedQuery),
}

impl Error {
    /// The error held, as a standard error, and its kind.
    fn held(&self) -> (&(dyn std::error::Error + 'static), StoreErrorKind) {
        match self {
            Self::Refused(error) => (error, error.kind()),
            Self::Response(error) => (error, error.kind()),
            Self::Transport(error) => (error, error.kind()),
            Self::Prepare(error) => (error, error.kind()),
            Self::Encode(error) => (error, error.kind()),
            Self::BaseUrl(error) => (error, error.kind()),
            Self::NotSupported(error) => (error, error.kind()),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.held().0, formatter)
    }
}

impl std::error::Error for Error {
    /// The source of the error held.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.held().0.source()
    }
}

impl StoreError for Error {
    fn kind(&self) -> StoreErrorKind {
        self.held().1
    }

    /// The stored sequence the error held names.
    fn existing_seq(&self) -> Option<Seq> {
        match self {
            Self::Refused(error) => error.existing_seq(),
            Self::Response(error) => error.existing_seq(),
            Self::Transport(error) => error.existing_seq(),
            Self::Prepare(error) => error.existing_seq(),
            Self::Encode(error) => error.existing_seq(),
            Self::BaseUrl(error) => error.existing_seq(),
            Self::NotSupported(error) => error.existing_seq(),
        }
    }
}

impl From<Refusal> for Error {
    fn from(error: Refusal) -> Self {
        Self::Refused(error)
    }
}

impl From<ResponseError> for Error {
    fn from(error: ResponseError) -> Self {
        Self::Response(error)
    }
}

impl From<TransportError> for Error {
    fn from(error: TransportError) -> Self {
        Self::Transport(error)
    }
}

impl From<PrepareError> for Error {
    fn from(error: PrepareError) -> Self {
        Self::Prepare(error)
    }
}

impl From<EncodeError> for Error {
    fn from(error: EncodeError) -> Self {
        Self::Encode(error)
    }
}

impl From<UnsupportedQuery> for Error {
    fn from(error: UnsupportedQuery) -> Self {
        Self::NotSupported(error)
    }
}

impl From<BaseUrlError> for Error {
    fn from(error: BaseUrlError) -> Self {
        Self::BaseUrl(error)
    }
}
