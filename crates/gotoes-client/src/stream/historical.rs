//! The response of a historical query (`PROTOCOL.md` section 6): one JSON
//! value per line, read as it arrives, and resumed after an interruption
//! (founder decision 87).

use std::ops::ControlFlow;
use std::time::Duration;

use bytes::Bytes;
use http::StatusCode;
use tokio::time::Instant;

mod line;

use super::body::{Body, Chunk, media_type_is};
use super::lines::{Lines, Next};
use super::resend::Resend;
use super::{Item, Reader};
use crate::exchange::{Outgoing, Retry, may_start};
use crate::reconnect_waits::{FIRST_WAIT, next_wait};
use crate::response::expect_status;
use crate::transport_error::TransportError;
use crate::{Client, Error, ResponseError};

/// The media type of the response.
const NDJSON: &str = "application/x-ndjson";

/// The route of the query, in error texts.
const ROUTE: &str = "POST /v1/events/query";

/// Why an attempt or a response gave no more: another attempt may be
/// made, or the stream ends with this error.
enum Interrupted {
    Retry(Error),
    Final(Error),
}

/// A response whose status is not 200.
type Refused = http::Response<hyper::body::Incoming>;

/// One response being read.
#[derive(Debug)]
struct Response {
    body: Body,
    lines: Lines,
    /// Whether the body has ended, so that only the bytes received are
    /// left to read; the last of them is a line without a line feed.
    ended: bool,
}

/// The response of a historical query, read line by line, and sent again
/// after an interruption.
#[derive(Debug)]
pub(crate) struct Historical {
    client: Client,
    resend: Resend,
    response: Option<Response>,
    /// Whether the response being read resumed the query.
    resumed: bool,
    /// When the first interruption since the response opened, or since
    /// the last event yielded, came: `Settings::retry_deadline` is counted
    /// from it. `None` until then.
    interrupted: Option<Instant>,
    /// The wait before the next attempt.
    delay: Duration,
    /// The number of attempts made, from 1.
    attempts: u32,
}

impl Historical {
    /// Sends the historical query whose request is `body`, again after no
    /// response or a 5xx until the retry deadline, and reads the
    /// response's status and headers.
    pub(crate) async fn open(client: &Client, resend: Resend, body: Bytes) -> Reader {
        let mut historical = Self {
            client: client.clone(),
            resend,
            response: None,
            resumed: false,
            interrupted: None,
            delay: FIRST_WAIT,
            attempts: 0,
        };
        match historical.connect(body, None).await {
            Ok(()) => {
                // The opening's attempts do not count against a resume.
                historical.interrupted = None;
                historical.delay = FIRST_WAIT;
                Reader::Historical(Box::new(historical))
            }
            Err(error) => Reader::Failed(error),
        }
    }

    /// The next event, the error that ends the response, or `None` at the
    /// end. A response cut off is resumed; once its last event allowed by
    /// the query's `limit` or `latest_n` has been yielded, a cut-off ends
    /// the stream.
    pub(crate) async fn next(&mut self) -> Option<Item> {
        loop {
            let error = match self.read().await {
                Ok(item) => return item,
                Err(error) => error,
            };
            if self.resend.historical_remaining() == Some(0) {
                return None;
            }
            let body = match self.resend.historical() {
                Ok(Some(body)) => body,
                Ok(None) => return None,
                Err(error) => return Some(Err(error)),
            };
            if let Err(error) = self.connect(body, Some(error)).await {
                return Some(Err(error));
            }
            self.resumed = true;
        }
    }

    /// The next item of the response being read, or the error that cut
    /// it off.
    async fn read(&mut self) -> Result<Option<Item>, Error> {
        loop {
            let Some(response) = self.response.as_mut() else {
                return Ok(None);
            };
            match response.lines.next_line() {
                Err(_) => {
                    let problem =
                        "a line longer than the client reads (Settings::max_response_bytes)";
                    return Ok(Some(Err(line::malformed(problem, &[]))));
                }
                Ok(Next::Line(line)) => match line::read(&line) {
                    ControlFlow::Continue(()) => {}
                    ControlFlow::Break(Some(Ok(event))) => return Ok(Some(self.yielded(event))),
                    ControlFlow::Break(item) => return Ok(item),
                },
                Ok(Next::More) => match response.body.next().await {
                    Ok(Chunk::Data(bytes)) => response.lines.push(&bytes),
                    Ok(Chunk::End) if !response.ended => {
                        response.ended = true;
                        response.lines.end();
                    }
                    Ok(Chunk::End) => {
                        let problem = "the response ended without a last line: it was cut off";
                        return Err(line::malformed(problem, &[]));
                    }
                    Err(error) => return Err(error.into()),
                },
            }
        }
    }

    /// `event`, yielded: after a resume it must be above the last event
    /// yielded, so that no event is yielded twice. The waits and the retry
    /// deadline start again.
    fn yielded(&mut self, event: gotoes::StreamEvent) -> Item {
        let seq = event.event.metadata.seq;
        if self.resumed && self.resend.last().is_some_and(|last| seq <= last) {
            let problem =
                format!("a resumed response's event {seq} is not above the last event yielded");
            return Err(line::malformed(problem, &[]));
        }
        self.resend.yielded(seq);
        self.interrupted = None;
        self.delay = FIRST_WAIT;
        Ok(event)
    }

    /// Sends `body` until a response's status and headers say it streams:
    /// at once when `interruption` is `None`, otherwise after the wait. No
    /// attempt starts after `Settings::retry_deadline` from the first
    /// interruption since the response opened or the last event was
    /// yielded (from the first attempt, for the opening); the last failure
    /// is returned.
    async fn connect(&mut self, body: Bytes, interruption: Option<Error>) -> Result<(), Error> {
        let started = *self.interrupted.get_or_insert_with(Instant::now);
        let mut failed = interruption;
        loop {
            if let Some(error) = failed.take() {
                self.wait(started, error).await?;
            }
            match self.attempt(body.clone()).await {
                Ok(response) => {
                    self.response = Some(response);
                    return Ok(());
                }
                Err(Interrupted::Final(error)) => {
                    self.response = None;
                    return Err(error);
                }
                Err(Interrupted::Retry(error)) => failed = Some(error),
            }
        }
    }

    /// Waits before the next attempt and doubles the next wait; or, when
    /// the attempt would start later than `Settings::retry_deadline` after
    /// `started`, returns `error`, the last failure.
    async fn wait(&mut self, started: Instant, error: Error) -> Result<(), Error> {
        if !may_start(
            started.elapsed(),
            self.delay,
            self.client.settings.retry_deadline,
        ) {
            self.response = None;
            return Err(error);
        }
        tokio::time::sleep(self.delay).await;
        self.delay = next_wait(self.delay);
        Ok(())
    }

    /// One attempt of the query whose request is `body`, up to the
    /// response's status and headers. No response and a 5xx may be tried
    /// again; any other refusal, and a 200 that does not stream, may not.
    async fn attempt(&mut self, body: Bytes) -> Result<Response, Interrupted> {
        let request = Outgoing::post("/v1/events/query".to_owned(), body, Retry::AfterAnyFailure);
        self.attempts = self.attempts.saturating_add(1);
        let response = self
            .client
            .attempt_head(&request)
            .await
            .map_err(|failure| {
                let error = TransportError::new(ROUTE, failure);
                if request.retry.allows(&error) {
                    Interrupted::Retry(error.into())
                } else {
                    Interrupted::Final(error.into())
                }
            })?;
        if response.status() != StatusCode::OK {
            return Err(self.refused(&request, response).await);
        }
        if !media_type_is(&response, NDJSON) {
            let problem = format!("the Content-Type is not {NDJSON}");
            let error = ResponseError::new(ROUTE, StatusCode::OK, problem, Bytes::new());
            return Err(Interrupted::Final(error.into()));
        }
        let settings = self.client.settings;
        Ok(Response {
            body: Body::new(response, ROUTE, settings.request_timeout),
            lines: Lines::at_line_feeds(settings.max_response_bytes),
            ended: false,
        })
    }

    /// The error of `response`, a refusal of `request`: one more attempt
    /// may be made after a 5xx.
    async fn refused(&self, request: &Outgoing, response: Refused) -> Interrupted {
        let status = response.status();
        let read = self
            .client
            .read_whole(request, response, self.attempts)
            .await;
        let error = match read.and_then(|answer| expect_status(ROUTE, &answer, StatusCode::OK)) {
            Err(error) => error,
            Ok(()) => line::malformed("a status other than 200 OK read as 200 OK", &[]),
        };
        if status.is_server_error() {
            Interrupted::Retry(error)
        } else {
            Interrupted::Final(error)
        }
    }
}
