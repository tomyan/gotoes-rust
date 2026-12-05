//! Sending one request: each attempt with its deadline, and the attempts
//! after a failure that the request allows.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::header::{AUTHORIZATION, CONTENT_TYPE};
use http::{HeaderValue, Method, Request, StatusCode};
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use tokio::time::Instant;

use crate::transport_error::{Failure, TransportError};
use crate::{Client, Error, ResponseError};

/// The first wait between two attempts: `PROTOCOL.md` section 7's first
/// wait between reconnects.
const FIRST_RETRY_DELAY: Duration = Duration::from_millis(100);

/// The longest wait between two attempts: `PROTOCOL.md` section 7's
/// longest wait between reconnects.
const LAST_RETRY_DELAY: Duration = Duration::from_secs(5);

#[cfg(test)]
mod tests;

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

/// The wait after `delay` between two attempts: twice it, at most
/// [`LAST_RETRY_DELAY`].
fn next_delay(delay: Duration) -> Duration {
    delay.saturating_mul(2).min(LAST_RETRY_DELAY)
}

/// Whether an attempt may start after waiting `delay`, `elapsed` after the
/// first attempt started: when it would start no later than
/// `retry_deadline` after the first.
fn may_start(elapsed: Duration, delay: Duration, retry_deadline: Duration) -> bool {
    elapsed.saturating_add(delay) <= retry_deadline
}

/// A request to send.
pub(crate) struct Outgoing {
    pub(crate) method: Method,
    /// The route's path, the server's prefix not included, and its query.
    pub(crate) path: String,
    pub(crate) body: Option<Bytes>,
    /// Time an attempt has beyond the request timeout: the wait asked of
    /// the server.
    pub(crate) extra_time: Duration,
    pub(crate) retry: Retry,
}

impl Outgoing {
    /// A `GET` of `path`, which may be sent again after any failure.
    pub(crate) const fn get(path: String) -> Self {
        Self {
            method: Method::GET,
            path,
            body: None,
            extra_time: Duration::ZERO,
            retry: Retry::AfterAnyFailure,
        }
    }

    /// A `POST` of the JSON `body` to `path`.
    pub(crate) const fn post(path: String, body: Bytes, retry: Retry) -> Self {
        Self {
            method: Method::POST,
            path,
            body: Some(body),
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

/// A response: its status and its whole body, and the number of the
/// attempt it answered, from 1.
pub(crate) struct Answer {
    pub(crate) status: StatusCode,
    pub(crate) body: Bytes,
    pub(crate) attempt: u32,
}

/// What one attempt received.
enum Received {
    /// A response read whole.
    Whole(StatusCode, Bytes),
    /// A response whose body is longer than the client reads.
    TooLong(StatusCode),
}

impl Client {
    /// Sends `request`, again after a failure while `request.retry`
    /// allows it and the retry deadline has not passed, waiting between
    /// attempts from [`FIRST_RETRY_DELAY`], doubled each time, to at most
    /// [`LAST_RETRY_DELAY`]. A response, whatever its status, ends it.
    ///
    /// # Errors
    ///
    /// The [`TransportError`] of the last attempt, or a [`ResponseError`]
    /// for a body longer than the settings' `max_response_bytes`.
    pub(crate) async fn exchange(&self, request: &Outgoing) -> Result<Answer, Error> {
        let started = Instant::now();
        let mut delay = FIRST_RETRY_DELAY;
        let mut attempt = 1;
        loop {
            let failure = match self.attempt(request).await {
                Ok(received) => return answer(request, received, attempt),
                Err(failure) => TransportError::new(&request.route(), failure),
            };
            if !failure.may_retry(request.retry)
                || !may_start(started.elapsed(), delay, self.settings.retry_deadline)
            {
                return Err(failure.into());
            }
            tokio::time::sleep(delay).await;
            delay = next_delay(delay);
            attempt += 1;
        }
    }

    /// One attempt, within the request timeout plus the request's extra
    /// time.
    async fn attempt(&self, request: &Outgoing) -> Result<Received, Failure> {
        let deadline = self
            .settings
            .request_timeout
            .saturating_add(request.extra_time);
        let sent = self.send(self.http_request(request)?);
        tokio::time::timeout(deadline, sent)
            .await
            .unwrap_or(Err(Failure::TimedOut(deadline)))
    }

    /// The HTTP request for `request`: its method, the full URL, the
    /// `Authorization` header when the client has one, and a JSON body.
    fn http_request(&self, request: &Outgoing) -> Result<Request<Full<Bytes>>, Failure> {
        let url = format!("{}{}{}", self.origin, self.prefix, request.path);
        let mut builder = Request::builder().method(request.method.clone()).uri(url);
        if let Some(authorization) = &self.authorization {
            builder = builder.header(AUTHORIZATION, authorization.clone());
        }
        let body = match &request.body {
            Some(body) => {
                builder =
                    builder.header(CONTENT_TYPE, HeaderValue::from_static("application/json"));
                Full::new(body.clone())
            }
            None => Full::default(),
        };
        builder
            .body(body)
            .map_err(|error| Failure::Build(Arc::new(error)))
    }

    /// Sends `request` and reads the whole response, up to the settings'
    /// `max_response_bytes`.
    async fn send(&self, request: Request<Full<Bytes>>) -> Result<Received, Failure> {
        let response = self.http.request(request).await.map_err(|error| {
            if error.is_connect() {
                Failure::Connect(Arc::new(error))
            } else {
                Failure::Exchange(Arc::new(error))
            }
        })?;
        let status = response.status();
        let body = Limited::new(response.into_body(), self.settings.max_response_bytes);
        match body.collect().await {
            Ok(body) => Ok(Received::Whole(status, body.to_bytes())),
            Err(error) if error.is::<LengthLimitError>() => Ok(Received::TooLong(status)),
            Err(error) => Err(Failure::Exchange(Arc::from(error))),
        }
    }
}

/// The answer to `request` from what its attempt numbered `attempt`
/// received.
fn answer(request: &Outgoing, received: Received, attempt: u32) -> Result<Answer, Error> {
    match received {
        Received::Whole(status, body) => Ok(Answer {
            status,
            body,
            attempt,
        }),
        Received::TooLong(status) => Err(ResponseError::new(
            &request.route(),
            status,
            "the body is longer than the client reads (Settings::max_response_bytes)",
            Bytes::new(),
        )
        .into()),
    }
}
