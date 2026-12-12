//! The frame for each item of the store's stream: an event frame, or the
//! last frame of the response.

use bytes::Bytes;
use gotoes::{Event, Seq, StoreError, StreamEvent};
use gotoes_protocol::{ErrorBody, ErrorKind};

use super::super::super::error_body::{Request, may_issue, sequence_too_large, store_error_body};
use crate::frame::{STREAM_END_FRAME, error_frame};
use crate::one_line::one_line;
use crate::{CloseReason, event_frame};

/// The event frame and the sequence of an event; or, as `Err`, the last
/// frame and why the connection closes: an event that cannot be written
/// (Go's marshal error), an error of the read, or the end of the store's
/// stream.
pub(super) fn frame_for<E: StoreError>(
    item: Option<Result<StreamEvent, E>>,
) -> Result<(Bytes, Seq), (Bytes, CloseReason)> {
    match item {
        Some(Ok(StreamEvent { event, .. })) => match written(&event) {
            Ok(frame) => Ok((frame, event.metadata.seq)),
            Err(body) => Err((error_frame(&body), CloseReason::MarshalError)),
        },
        Some(Err(error)) => Err((
            error_frame(&store_error_body(&error, Request::Single)),
            CloseReason::StreamError,
        )),
        None => Err((
            Bytes::from_static(STREAM_END_FRAME),
            CloseReason::StreamEnded,
        )),
    }
}

/// The event frame of `event`, whose data is its event object (section
/// 8) on one line; or the `internal` body sent in its place when the event
/// cannot be written in a frame.
fn written(event: &Event) -> Result<Bytes, ErrorBody> {
    let seq = event.metadata.seq;
    if !may_issue(seq) {
        return Err(sequence_too_large(seq));
    }
    let schema_type = &event.metadata.schema_type;
    if schema_type.contains(['\n', '\r']) {
        return Err(ErrorBody::new(
            ErrorKind::Internal,
            format!("the schema type of the event with sequence {seq} holds a line break"),
        ));
    }
    let data = serde_json::to_vec(event).map_err(|error| {
        ErrorBody::new(
            ErrorKind::Internal,
            format!("the event with sequence {seq} could not be written: {error}"),
        )
    })?;
    Ok(event_frame(seq, schema_type, &one_line(data)))
}
