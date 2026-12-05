//! A request that was not answered.

use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use gotoes::{StoreError, StoreErrorKind};

use crate::exchange::Retry;

/// A request that was not answered: the connection failed or broke, or
/// the attempt passed its deadline. After the last attempt
/// ([`Client`](crate::Client), "Retries") this is the error returned.
#[derive(Debug, Clone)]
pub struct TransportError {
    route: String,
    failure: Failure,
}

/// Why an attempt got no answer.
#[derive(Debug, Clone)]
pub(crate) enum Failure {
    /// The HTTP request could not be built from the base URL and the
    /// route, so nothing was sent; another attempt would fail the same way.
    Build(Arc<dyn StdError + Send + Sync>),
    /// No connection was made, so the request was not sent.
    Connect(Arc<dyn StdError + Send + Sync>),
    /// The request may have been sent: the connection broke, or the
    /// response could not be read.
    Exchange(Arc<dyn StdError + Send + Sync>),
    /// The attempt did not complete within its deadline, or a stream sent
    /// nothing for this long.
    TimedOut(Duration),
    /// A stream's connection closed before the stream ended.
    Closed,
}

impl TransportError {
    pub(crate) fn new(route: &str, failure: Failure) -> Self {
        Self {
            route: route.to_owned(),
            failure,
        }
    }

    /// Whether the last attempt passed its deadline.
    #[must_use]
    pub const fn is_timeout(&self) -> bool {
        matches!(self.failure, Failure::TimedOut(_))
    }

    /// Whether another attempt may be made after this failure, for a
    /// request sent again after the failures `retry` names.
    pub(crate) fn may_retry(&self, retry: Retry) -> bool {
        match self.failure {
            Failure::Build(_) => false,
            Failure::Connect(_) => true,
            Failure::Exchange(_) | Failure::TimedOut(_) | Failure::Closed => {
                retry == Retry::AfterAnyFailure
            }
        }
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.failure {
            Failure::Build(error) => {
                write!(formatter, "no request for {}: {error}", self.route)
            }
            Failure::Connect(error) => {
                write!(formatter, "no connection for {}: {error}", self.route)
            }
            Failure::Exchange(error) => write!(formatter, "no answer to {}: {error}", self.route),
            Failure::TimedOut(deadline) => {
                write!(formatter, "no answer to {} within {deadline:?}", self.route)
            }
            Failure::Closed => write!(
                formatter,
                "the connection of {} closed before the stream ended",
                self.route
            ),
        }
    }
}

impl StdError for TransportError {
    /// The HTTP library's error, when there is one.
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match &self.failure {
            Failure::Build(error) | Failure::Connect(error) | Failure::Exchange(error) => {
                Some(&**error)
            }
            Failure::TimedOut(_) | Failure::Closed => None,
        }
    }
}

impl StoreError for TransportError {
    /// [`StoreErrorKind::Other`]: no answer stands for none of Go's error
    /// values.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
