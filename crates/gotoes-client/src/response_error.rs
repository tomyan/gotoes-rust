//! A response the protocol does not allow for the request that was sent.

use std::fmt;

use bytes::Bytes;
use gotoes::{StoreError, StoreErrorKind};
use http::StatusCode;

/// A response the protocol does not allow: a status of 400 or above whose
/// body is not an error body of the protocol (a proxy's 413 or 502 among
/// them), a status below 400 the route does not answer with, or a success
/// body that is not of the route's shape. No typed error is guessed from
/// the status (`PROTOCOL.md` section 10).
///
/// It holds the body as received; its text names the request, the status
/// and what was wrong, and for an error status writes the body as text,
/// any byte that is not UTF-8 replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseError {
    route: String,
    status: StatusCode,
    problem: String,
    body: Bytes,
}

impl ResponseError {
    pub(crate) fn new(
        route: &str,
        status: StatusCode,
        problem: impl Into<String>,
        body: Bytes,
    ) -> Self {
        Self {
            route: route.to_owned(),
            status,
            problem: problem.into(),
            body,
        }
    }

    /// The body as received: empty for a body that was not read because
    /// it was too long.
    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// The response's status.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.status
    }
}

impl fmt::Display for ResponseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "unexpected response to {} with status {}: {}",
            self.route, self.status, self.problem
        )
    }
}

impl std::error::Error for ResponseError {}

impl StoreError for ResponseError {
    /// [`StoreErrorKind::Other`]: a response the protocol does not allow
    /// stands for none of Go's error values.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}
