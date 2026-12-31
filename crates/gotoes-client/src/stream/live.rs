//! A live stream (`PROTOCOL.md` section 7): Server-Sent Events, read frame
//! by frame, with a new connection after one closes before the stream
//! ended.

use std::ops::ControlFlow;
use std::time::Duration;

use bytes::Bytes;
use http::header::HeaderName;
use http::{HeaderValue, StatusCode};
use tokio::time::Instant;

mod event;
mod start;

use super::body::Chunk;
use super::connection::{Connection, EVENT_STREAM};
use super::frame::Frame;
use super::lines::LineTooLong;
use super::resend::Resend;
use super::{Item, Reader, Started};
use crate::exchange::{Outgoing, may_start};
use crate::reconnect_waits::{FIRST_WAIT, next_wait};
use crate::response::{in_stream_error, refusal};
use crate::transport_error::Failure;
use crate::{Client, Error, ResponseError, TransportError};
use start::FirstStart;

/// Why no frame was read.
enum Interruption {
    /// The connection closed, broke or was quiet, or a new one was refused
    /// with 5xx: another connection may be made.
    Retry(Error),
    /// A response after which the stream ends with this error.
    Final(Error),
}

/// What a frame gives the stream's reader: nothing to yield
/// (`Continue`), as from a start frame or a control frame of another name;
/// an item to yield (`Break(Some)`); or the end of the stream
/// (`Break(None)`).
type Step = ControlFlow<Option<Item>>;

/// A live stream.
#[derive(Debug)]
pub(crate) struct Live {
    client: Client,
    request: Outgoing,
    route: String,
    /// The last `id` received, from a start frame or an event frame.
    last_id: Option<i64>,
    connection: Option<Connection>,
    /// The wait before the next connection.
    delay: Duration,
    /// An item read while opening, not yet yielded.
    pending: Option<Item>,
    /// The first start frame received.
    start: FirstStart,
    /// Whether the open connection has sent its start frame.
    started: bool,
    /// The query, and the events yielded, for a reconnect's `limit`.
    resend: Resend,
}

impl Live {
    /// The stream at `path`, of the query `resend` holds, not yet
    /// connected.
    fn new(client: &Client, path: String, resend: Resend) -> Self {
        let request = Outgoing::get(path);
        Self {
            client: client.clone(),
            route: request.route(),
            request,
            last_id: None,
            connection: None,
            delay: FIRST_WAIT,
            pending: None,
            start: FirstStart::Unread,
            started: false,
            resend,
        }
    }

    /// Opens the live stream at `path` and reads up to its first frame
    /// that is not a comment, connecting again after an interruption
    /// until the retry deadline; with where the stream starts
    /// ([`Self::start`]), or the error that says why it has no start.
    pub(crate) async fn open(
        client: &Client,
        path: String,
        resend: Resend,
    ) -> (Reader, Result<Started, Error>) {
        let mut live = Self::new(client, path, resend);
        let started = Instant::now();
        let deadline = client.settings.retry_deadline;
        loop {
            let error = match live.frame().await {
                Ok(frame) => match live.step(frame) {
                    ControlFlow::Continue(()) if live.start == FirstStart::Unread => continue,
                    ControlFlow::Continue(()) => return live.opened(),
                    ControlFlow::Break(Some(item)) => {
                        live.pending = Some(item);
                        return live.opened();
                    }
                    ControlFlow::Break(None) => {
                        let problem = "a live stream whose first frame is gotoes.stream_end";
                        return (Reader::Ended, Err(live.malformed(problem, "")));
                    }
                },
                Err(Interruption::Final(error)) => {
                    return (Reader::Failed(error.clone()), Err(error));
                }
                Err(Interruption::Retry(error)) => error,
            };
            if !may_start(started.elapsed(), live.delay, deadline) {
                return (Reader::Failed(error.clone()), Err(error));
            }
            live.wait().await;
        }
    }

    /// The next event, the error that ends the stream, or `None` at its
    /// end, connecting again after each interruption, unless the stream
    /// has yielded as many events as its limit allows.
    pub(crate) async fn next(&mut self) -> Option<Item> {
        if let Some(item) = self.pending.take() {
            return Some(item);
        }
        loop {
            match self.frame().await {
                Ok(frame) => match self.step(frame) {
                    ControlFlow::Continue(()) => {}
                    ControlFlow::Break(item) => return item,
                },
                Err(Interruption::Final(error)) => return Some(Err(error)),
                Err(Interruption::Retry(_)) if self.resend.live_remaining() == Some(0) => {
                    return None;
                }
                Err(Interruption::Retry(_)) => self.wait().await,
            }
        }
    }

    /// Waits before the next connection, and doubles the next wait.
    async fn wait(&mut self) {
        tokio::time::sleep(self.delay).await;
        self.delay = next_wait(self.delay);
    }

    /// The next frame, from the open connection or a new one.
    async fn frame(&mut self) -> Result<Frame, Interruption> {
        let mut connection = match self.connection.take() {
            Some(connection) => connection,
            None => self.connect().await?,
        };
        let limit = self.client.settings.max_response_bytes;
        loop {
            match connection.frame(limit) {
                Err(LineTooLong) => {
                    let problem =
                        "a line longer than the client reads (Settings::max_response_bytes)";
                    return Err(Interruption::Final(self.malformed(problem, "")));
                }
                Ok(Some(frame)) => {
                    self.connection = Some(connection);
                    return Ok(frame);
                }
                Ok(None) => {}
            }
            if connection.ended {
                let closed = TransportError::new(&self.route, Failure::Closed);
                return Err(Interruption::Retry(closed.into()));
            }
            match connection.body.next().await {
                Ok(Chunk::Data(bytes)) => connection.lines.push(&bytes),
                Ok(Chunk::End) => {
                    connection.ended = true;
                    connection.lines.end();
                }
                Err(error) => return Err(Interruption::Retry(error.into())),
            }
        }
    }

    /// A new connection, sending the last `id` received as
    /// `Last-Event-ID`, and what remains of the limit as `limit`.
    async fn connect(&mut self) -> Result<Connection, Interruption> {
        self.started = false;
        if let Some(path) = self.resend.live().map_err(Interruption::Final)? {
            self.request.path = path;
        }
        if let Some(id) = self.last_id {
            self.request.headers.insert(
                HeaderName::from_static("last-event-id"),
                HeaderValue::from(id),
            );
        }
        let response = self
            .client
            .attempt_head(&self.request)
            .await
            .map_err(|failure| Interruption::Retry(self.failed(failure)))?;
        let limit = self.client.settings.max_response_bytes;
        let response = match Connection::open(response, &self.route, limit) {
            Ok(connection) => return Ok(connection),
            Err(response) => response,
        };
        let status = response.status();
        if status.as_u16() < 400 {
            let problem = format!("the route answers with 200 OK and {EVENT_STREAM}");
            let error = ResponseError::new(&self.route, status, problem, Bytes::new());
            return Err(Interruption::Final(error.into()));
        }
        // Section 7: the client gives up on an error response that is not
        // 5xx, whether or not its body can be read.
        let interruption = if status.is_server_error() {
            Interruption::Retry
        } else {
            Interruption::Final
        };
        let answer = self
            .client
            .read_whole(&self.request, response, 1)
            .await
            .map_err(interruption)?;
        Err(interruption(refusal(&self.route, &answer)))
    }

    /// What `frame` gives the reader. A start frame resets the wait
    /// before the next connection (section 7); an event frame comes after
    /// one, so it needs no reset of its own.
    fn step(&mut self, frame: Frame) -> Step {
        match frame {
            Frame::Start(id, data) => self.start_frame(id, data.as_deref()),
            Frame::Event { data, .. } if !self.started => self.event_before_start(&data),
            Frame::Event { id, event, data } => {
                ControlFlow::Break(Some(self.event(&id, &event, &data)))
            }
            Frame::End => ControlFlow::Break(None),
            Frame::Error(data) => {
                let error = in_stream_error(data.as_bytes()).unwrap_or_else(|| {
                    self.malformed("a gotoes.error frame without an error body", &data)
                });
                ControlFlow::Break(Some(Err(error)))
            }
            Frame::OtherControl => ControlFlow::Continue(()),
            Frame::Malformed(problem) => ControlFlow::Break(Some(Err(self.malformed(problem, "")))),
        }
    }

    fn failed(&self, failure: Failure) -> Error {
        TransportError::new(&self.route, failure).into()
    }

    fn malformed(&self, problem: impl Into<String>, data: &str) -> Error {
        let body = Bytes::copy_from_slice(data.as_bytes());
        ResponseError::new(&self.route, StatusCode::OK, problem, body).into()
    }
}
