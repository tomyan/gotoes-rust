//! The response of a historical query (`PROTOCOL.md` section 6): one JSON
//! value per line, read as it arrives.

use std::collections::HashMap;
use std::ops::ControlFlow;

use bytes::Bytes;
use gotoes_protocol::ErrorBody;
use http::StatusCode;
use serde_json::value::RawValue;

use super::body::{Body, Chunk, media_type_is};
use super::lines::{Lines, Next};
use super::{Item, Reader, stream_event};
use crate::event_object::decode_event;
use crate::exchange::{Outgoing, Retry};
use crate::response::expect_status;
use crate::{Client, Error, Refusal, ResponseError};

/// The media type of the response.
const NDJSON: &str = "application/x-ndjson";

/// What one line of the response holds: nothing, for a blank line
/// (`Continue`); an event, or the error that ends the response
/// (`Break(Some)`); or the end, `{"done": true}` (`Break(None)`).
type Line = ControlFlow<Option<Item>>;

/// The response of a historical query, read line by line.
#[derive(Debug)]
pub(crate) struct Historical {
    body: Body,
    lines: Lines,
    route: String,
    /// Whether the body has ended, so that only the bytes received are
    /// left to read; the last of them is a line without a line feed.
    ended: bool,
}

impl Historical {
    /// Sends the historical query whose request is `body` and reads the
    /// response's status and headers.
    pub(crate) async fn open(client: &Client, body: Bytes) -> Reader {
        let request = Outgoing::post("/v1/events/query".to_owned(), body, Retry::AfterAnyFailure);
        let route = request.route();
        let (response, attempt) = match client.open(&request).await {
            Ok(opened) => opened,
            Err(error) => return Reader::Failed(error.into()),
        };
        if response.status() != StatusCode::OK {
            let refused = match client.read_whole(&request, response, attempt).await {
                Ok(answer) => expect_status(&route, &answer, StatusCode::OK).err(),
                Err(error) => Some(error),
            };
            return refused.map_or(Reader::Ended, Reader::Failed);
        }
        if !media_type_is(&response, NDJSON) {
            let problem = format!("the Content-Type is not {NDJSON}");
            let error = ResponseError::new(&route, StatusCode::OK, problem, Bytes::new());
            return Reader::Failed(error.into());
        }
        let settings = client.settings;
        Reader::Historical(Self {
            body: Body::new(response, &route, settings.request_timeout),
            lines: Lines::at_line_feeds(settings.max_response_bytes),
            route,
            ended: false,
        })
    }

    /// The next event, the error that ends the response, or `None` at the
    /// end.
    pub(crate) async fn next(&mut self) -> Option<Item> {
        loop {
            match self.lines.next_line() {
                Err(_) => {
                    return Some(Err(self.malformed(
                        "a line longer than the client reads (Settings::max_response_bytes)",
                        &[],
                    )));
                }
                Ok(Next::Line(line)) => match self.read(&line) {
                    ControlFlow::Continue(()) => {}
                    ControlFlow::Break(item) => return item,
                },
                Ok(Next::More) => match self.body.next().await {
                    Ok(Chunk::Data(bytes)) => self.lines.push(&bytes),
                    Ok(Chunk::End) if !self.ended => {
                        self.ended = true;
                        self.lines.end();
                    }
                    Ok(Chunk::End) => {
                        let problem = "the response ended without a last line: it was cut off";
                        return Some(Err(self.malformed(problem, &[])));
                    }
                    Err(error) => return Some(Err(error.into())),
                },
            }
        }
    }

    /// What `line` holds, read as section 2 reads a response: a field
    /// written twice is its last value, and a field not defined is left
    /// out.
    fn read(&self, line: &[u8]) -> Line {
        if line.trim_ascii().is_empty() {
            return ControlFlow::Continue(());
        }
        let Ok(fields) = serde_json::from_slice::<HashMap<String, Box<RawValue>>>(line) else {
            return ControlFlow::Break(Some(Err(
                self.malformed("a line that is not a JSON object", line)
            )));
        };
        if let Some(event) = fields.get("event") {
            return ControlFlow::Break(Some(
                decode_event(event.get().as_bytes())
                    .map(stream_event)
                    .map_err(|problem| self.malformed(problem, line)),
            ));
        }
        if fields.get("done").is_some_and(|done| done.get() == "true") {
            return ControlFlow::Break(None);
        }
        if fields.contains_key("error") {
            let error = in_stream_error(line)
                .unwrap_or_else(|| self.malformed("an error line that is not an error body", line));
            return ControlFlow::Break(Some(Err(error)));
        }
        let problem = "a line that is not an event, the end or an error";
        ControlFlow::Break(Some(Err(self.malformed(problem, line))))
    }

    fn malformed(&self, problem: impl Into<String>, line: &[u8]) -> Error {
        ResponseError::new(
            &self.route,
            StatusCode::OK,
            problem,
            Bytes::copy_from_slice(line),
        )
        .into()
    }
}

/// The refusal an error body sent in a stream stands for, with the status
/// of the response that carried it, 200.
pub(crate) fn in_stream_error(body: &[u8]) -> Option<Error> {
    let body = ErrorBody::decode(StatusCode::OK, body).ok()?;
    Some(Refusal::new(StatusCode::OK, body).into())
}
