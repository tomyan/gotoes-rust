//! One connection of a live stream: its response read frame by frame,
//! and how long it may send nothing.

use std::time::Duration;

use http::Response;
use hyper::body::Incoming;

use super::body::{Body, media_type_is};
use super::frame::{Fields, Frame};
use super::lines::{LineTooLong, Lines, Next};

#[cfg(test)]
mod tests;

/// The media type of the response.
pub(crate) const EVENT_STREAM: &str = "text/event-stream";

/// The response header in which the server states its heartbeat interval.
const HEARTBEAT_HEADER: &str = "gotoes-heartbeat-ms";

/// The heartbeat interval when the server states none: the Rust server's
/// default, `PROTOCOL.md` section 11.
const DEFAULT_HEARTBEAT: Duration = Duration::from_secs(15);

/// The longest heartbeat interval taken from a server: section 11's
/// longest live connection, 5 minutes, so that no header removes the
/// deadline.
const LONGEST_HEARTBEAT: Duration = Duration::from_mins(5);

/// One connection's response, read frame by frame.
#[derive(Debug)]
pub(crate) struct Connection {
    pub(crate) body: Body,
    pub(crate) lines: Lines,
    fields: Fields,
    /// Whether the body has ended, so that only the bytes received are
    /// left to read.
    pub(crate) ended: bool,
}

impl Connection {
    /// The next frame of the bytes received, or `None` until more arrive.
    pub(crate) fn frame(&mut self, limit: usize) -> Result<Option<Frame>, LineTooLong> {
        while let Next::Line(line) = self.lines.next_line()? {
            if let Some(frame) = self.fields.line(&line, limit) {
                return Ok(Some(frame));
            }
        }
        Ok(None)
    }
}

impl Connection {
    /// A connection whose response is `response`, to the request `route`,
    /// when it is the protocol's: 200 with the media type
    /// `text/event-stream`; otherwise the response, unread.
    pub(crate) fn open(
        response: Response<Incoming>,
        route: &str,
        limit: usize,
    ) -> Result<Self, Response<Incoming>> {
        if response.status() != http::StatusCode::OK || !media_type_is(&response, EVENT_STREAM) {
            return Err(response);
        }
        let quiet = quiet(&response);
        Ok(Self {
            body: Body::new(response, route, quiet),
            lines: Lines::at_any_line_end(limit),
            fields: Fields::default(),
            ended: false,
        })
    }
}

/// `text` as a whole number of milliseconds: decimal digits only, one too
/// large for a `u64` read as `u64::MAX`, since it is above every bound.
fn milliseconds(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(text.parse().unwrap_or(u64::MAX))
}

/// How long a connection may send nothing before it is treated as closed:
/// three heartbeat intervals (section 7), the interval being the
/// response's `GoToES-Heartbeat-Ms` when that is a positive integer, at
/// most [`LONGEST_HEARTBEAT`], and [`DEFAULT_HEARTBEAT`] otherwise.
fn quiet<B>(response: &http::Response<B>) -> Duration {
    response
        .headers()
        .get(HEARTBEAT_HEADER)
        .and_then(|value| value.to_str().ok())
        .and_then(milliseconds)
        .filter(|&milliseconds| milliseconds > 0)
        .map_or(DEFAULT_HEARTBEAT, Duration::from_millis)
        .min(LONGEST_HEARTBEAT)
        .saturating_mul(3)
}
