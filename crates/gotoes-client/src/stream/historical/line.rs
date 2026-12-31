//! One line of a historical query's response (`PROTOCOL.md` section 6).

use std::collections::HashMap;
use std::ops::ControlFlow;

use bytes::Bytes;
use http::StatusCode;
use serde_json::value::RawValue;

use super::ROUTE;
use crate::event_object::decode_event;
use crate::response::in_stream_error;
use crate::stream::{Item, stream_event};
use crate::{Error, ResponseError};

/// What one line of the response holds: nothing, for a blank line
/// (`Continue`); an event, or the error that ends the response
/// (`Break(Some)`); or the end, `{"done": true}` (`Break(None)`).
type Line = ControlFlow<Option<Item>>;

/// What `line` holds, read as section 2 reads a response: a field written
/// twice is its last value, and a field not defined is left out.
pub(super) fn read(line: &[u8]) -> Line {
    if line.trim_ascii().is_empty() {
        return ControlFlow::Continue(());
    }
    let Ok(fields) = serde_json::from_slice::<HashMap<String, Box<RawValue>>>(line) else {
        return ControlFlow::Break(Some(Err(malformed(
            "a line that is not a JSON object",
            line,
        ))));
    };
    if fields.contains_key("start") {
        let problem = "a second start line";
        return ControlFlow::Break(Some(Err(malformed(problem, line))));
    }
    if let Some(event) = fields.get("event") {
        return ControlFlow::Break(Some(
            decode_event(event.get().as_bytes())
                .map(stream_event)
                .map_err(|problem| malformed(problem, line)),
        ));
    }
    if fields.get("done").is_some_and(|done| done.get() == "true") {
        return ControlFlow::Break(None);
    }
    if fields.contains_key("error") {
        let error = in_stream_error(line)
            .unwrap_or_else(|| malformed("an error line that is not an error body", line));
        return ControlFlow::Break(Some(Err(error)));
    }
    let problem = "a line that is not an event, the end or an error";
    ControlFlow::Break(Some(Err(malformed(problem, line))))
}

pub(super) fn malformed(problem: impl Into<String>, line: &[u8]) -> Error {
    ResponseError::new(ROUTE, StatusCode::OK, problem, Bytes::copy_from_slice(line)).into()
}
