//! A request to send, and after which failures it is sent again.

use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, Method};

/// After which failures a request is sent again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Retry {
    /// After any failure: sending it twice has the effect of sending it
    /// once.
    AfterAnyFailure,
    /// Only after a failure in which no connection was made, so the
    /// request was not sent.
    BeforeSending,
}

/// A request to send.
#[derive(Debug)]
pub(crate) struct Outgoing {
    pub(crate) method: Method,
    /// The route's path, the server's prefix not included, and its query.
    pub(crate) path: String,
    pub(crate) body: Option<Bytes>,
    /// Headers sent beside those every request has.
    pub(crate) headers: HeaderMap,
    /// Time an attempt has beyond the request timeout: the wait asked of
    /// the server.
    pub(crate) extra_time: Duration,
    pub(crate) retry: Retry,
}

impl Outgoing {
    /// A `GET` of `path`, which may be sent again after any failure.
    pub(crate) fn get(path: String) -> Self {
        Self {
            method: Method::GET,
            path,
            body: None,
            headers: HeaderMap::new(),
            extra_time: Duration::ZERO,
            retry: Retry::AfterAnyFailure,
        }
    }

    /// A `POST` of the JSON `body` to `path`.
    pub(crate) fn post(path: String, body: Bytes, retry: Retry) -> Self {
        Self {
            method: Method::POST,
            path,
            body: Some(body),
            headers: HeaderMap::new(),
            extra_time: Duration::ZERO,
            retry,
        }
    }

    /// The method and the path without its query, for error texts.
    pub(crate) fn route(&self) -> String {
        let path = self.path.split('?').next().unwrap_or_default();
        format!("{} {path}", self.method)
    }
}
