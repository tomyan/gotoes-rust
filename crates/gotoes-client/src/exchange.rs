//! Sending one request: each attempt with its deadline, and the attempts
//! after a failure that the request allows.

use std::sync::Arc;
use std::time::Duration;

use std::future::Future;

use bytes::Bytes;
use http::header::{AUTHORIZATION, CONTENT_TYPE};
use http::{HeaderValue, Request, Response, StatusCode};
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::Incoming;
use tokio::time::Instant;

use crate::transport_error::{Failure, TransportError};
use crate::{Client, Error, ResponseError};

/// The first wait between two attempts: `PROTOCOL.md` section 7's first
/// wait between reconnects.
pub(crate) const FIRST_RETRY_DELAY: Duration = Duration::from_millis(100);

/// The longest wait between two attempts: `PROTOCOL.md` section 7's
/// longest wait between reconnects.
const LONGEST_RETRY_DELAY: Duration = Duration::from_secs(5);

mod outgoing;
#[cfg(test)]
mod tests;

pub(crate) use outgoing::{Outgoing, Retry};

/// The wait after `delay` between two attempts: twice it, at most
/// [`LONGEST_RETRY_DELAY`].
pub(crate) fn next_delay(delay: Duration) -> Duration {
    delay.saturating_mul(2).min(LONGEST_RETRY_DELAY)
}

/// Whether an attempt may start after waiting `delay`, `elapsed` after the
/// first attempt started: when it would start no later than
/// `retry_deadline` after the first.
pub(crate) fn may_start(elapsed: Duration, delay: Duration, retry_deadline: Duration) -> bool {
    elapsed.saturating_add(delay) <= retry_deadline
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
    /// allows it and the retry deadline has not passed, and reads the
    /// whole response. A response, whatever its status, ends it.
    ///
    /// # Errors
    ///
    /// The [`TransportError`] of the last attempt, or a [`ResponseError`]
    /// for a body longer than the settings' `max_response_bytes`.
    pub(crate) async fn exchange(&self, request: &Outgoing) -> Result<Answer, Error> {
        let (received, attempt) = self.retrying(request, || self.attempt(request)).await?;
        answer(request, received, attempt)
    }

    /// Sends `request` as [`exchange`](Self::exchange) does, and returns
    /// the response once its status and headers are read, with the number
    /// of the attempt it answered; its body is not read.
    ///
    /// # Errors
    ///
    /// The [`TransportError`] of the last attempt.
    pub(crate) async fn open(
        &self,
        request: &Outgoing,
    ) -> Result<(Response<Incoming>, u32), TransportError> {
        self.retrying(request, || self.attempt_head(request)).await
    }

    /// Runs `attempt`, again after a failure while `request.retry`
    /// allows it and no later than the retry deadline after the first,
    /// waiting between attempts from [`FIRST_RETRY_DELAY`], doubled each
    /// time, to at most [`LONGEST_RETRY_DELAY`]. Returns what the attempt
    /// numbered in the result received.
    async fn retrying<T, A, F>(
        &self,
        request: &Outgoing,
        mut attempt: A,
    ) -> Result<(T, u32), TransportError>
    where
        A: FnMut() -> F,
        F: Future<Output = Result<T, Failure>>,
    {
        let started = Instant::now();
        let mut delay = FIRST_RETRY_DELAY;
        let mut number = 1;
        loop {
            let failure = match attempt().await {
                Ok(received) => return Ok((received, number)),
                Err(failure) => TransportError::new(&request.route(), failure),
            };
            if !failure.may_retry(request.retry)
                || !may_start(started.elapsed(), delay, self.settings.retry_deadline)
            {
                return Err(failure);
            }
            tokio::time::sleep(delay).await;
            delay = next_delay(delay);
            number += 1;
        }
    }

    /// One attempt, within the request timeout plus the request's extra
    /// time, from sending the request to reading the whole response.
    async fn attempt(&self, request: &Outgoing) -> Result<Received, Failure> {
        let deadline = self.attempt_deadline(request);
        let sent = async {
            let response = self.send(request).await?;
            self.collect(response).await
        };
        tokio::time::timeout(deadline, sent)
            .await
            .unwrap_or(Err(Failure::TimedOut(deadline)))
    }

    /// One attempt, within the request timeout plus the request's extra
    /// time, from sending the request to reading the response's status
    /// and headers.
    pub(crate) async fn attempt_head(
        &self,
        request: &Outgoing,
    ) -> Result<Response<Incoming>, Failure> {
        let deadline = self.attempt_deadline(request);
        tokio::time::timeout(deadline, self.send(request))
            .await
            .unwrap_or(Err(Failure::TimedOut(deadline)))
    }

    /// The deadline of one attempt of `request`.
    fn attempt_deadline(&self, request: &Outgoing) -> Duration {
        self.settings
            .request_timeout
            .saturating_add(request.extra_time)
    }

    /// The HTTP request for `request`: its method, the full URL, the
    /// `Authorization` header when the client has one, its own headers,
    /// and a JSON body.
    fn http_request(&self, request: &Outgoing) -> Result<Request<Full<Bytes>>, Failure> {
        let url = format!("{}{}{}", self.origin, self.prefix, request.path);
        let mut builder = Request::builder().method(request.method.clone()).uri(url);
        if let Some(authorization) = &self.authorization {
            builder = builder.header(AUTHORIZATION, authorization.clone());
        }
        for (name, value) in &request.headers {
            builder = builder.header(name, value.clone());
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

    /// Sends `request` and returns the response once its status and
    /// headers are read.
    async fn send(&self, request: &Outgoing) -> Result<Response<Incoming>, Failure> {
        let request = self.http_request(request)?;
        self.http.request(request).await.map_err(|error| {
            if error.is_connect() {
                Failure::Connect(Arc::new(error))
            } else {
                Failure::Exchange(Arc::new(error))
            }
        })
    }

    /// Reads the whole body of `response`, up to the settings'
    /// `max_response_bytes`.
    async fn collect(&self, response: Response<Incoming>) -> Result<Received, Failure> {
        let status = response.status();
        let body = Limited::new(response.into_body(), self.settings.max_response_bytes);
        match body.collect().await {
            Ok(body) => Ok(Received::Whole(status, body.to_bytes())),
            Err(error) if error.is::<LengthLimitError>() => Ok(Received::TooLong(status)),
            Err(error) => Err(Failure::Exchange(Arc::from(error))),
        }
    }

    /// The whole of `response`, read within the request timeout, as the
    /// answer of its attempt numbered `attempt` to `request`.
    ///
    /// # Errors
    ///
    /// A [`TransportError`] when the body is not read within the request
    /// timeout or cannot be read, and a [`ResponseError`] for a body
    /// longer than the settings' `max_response_bytes`.
    pub(crate) async fn read_whole(
        &self,
        request: &Outgoing,
        response: Response<Incoming>,
        attempt: u32,
    ) -> Result<Answer, Error> {
        let deadline = self.settings.request_timeout;
        let received = tokio::time::timeout(deadline, self.collect(response))
            .await
            .unwrap_or(Err(Failure::TimedOut(deadline)))
            .map_err(|failure| TransportError::new(&request.route(), failure))?;
        answer(request, received, attempt)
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
