//! Server-Sent Events frames: the bytes written to a stream for one event
//! and for one heartbeat, and the control frames of `PROTOCOL.md` section
//! 7 (the start frame, `gotoes.stream_end` and `gotoes.error`).

use bytes::Bytes;
use gotoes::Seq;
use gotoes_protocol::ErrorBody;

use crate::one_line::one_line;

#[cfg(test)]
mod tests;

/// The frame written each time the heartbeat interval passes on an open
/// connection, whether or not events were sent in it: `: heartbeat\n\n`.
///
/// It is a comment line and the blank line that ends a frame. A comment
/// carries no `id`, so it reports that the connection is open and does not
/// change the sequence a client resumes from. `Bytes::from_static` makes a
/// [`Bytes`] of it without copying.
pub const HEARTBEAT_FRAME: &[u8] = b": heartbeat\n\n";

/// The frame for one event:
/// `id: <seq>\nevent: <schema type>\ndata: <data>\n\n`.
///
/// `data` is the event as the handler encodes it for the client. The
/// schema type and the data are written as they are given, as Go's
/// `eventFrame` writes them. Nothing is refused or escaped: a line feed or
/// carriage return in either one ends a line of the frame, and what
/// follows it is read by a client as another field or another frame. The
/// caller must pass a schema type and data that hold neither, for example
/// compact JSON.
///
/// # Examples
///
/// ```
/// use gotoes::Seq;
/// use gotoes_server::event_frame;
///
/// let seq = Seq::try_from(7)?;
/// let frame = event_frame(seq, "quote_received_v1", br#"{"carrier":"north"}"#);
/// assert_eq!(
///     frame,
///     &b"id: 7\nevent: quote_received_v1\ndata: {\"carrier\":\"north\"}\n\n"[..]
/// );
/// # Ok::<(), gotoes::SeqOutOfRange>(())
/// ```
#[must_use]
pub fn event_frame(seq: Seq, schema_type: &str, data: &[u8]) -> Bytes {
    let mut frame = format!("id: {seq}\nevent: {schema_type}\ndata: ").into_bytes();
    frame.extend_from_slice(data);
    frame.extend_from_slice(b"\n\n");
    Bytes::from(frame)
}

/// The control frame sent when the store's stream ends.
pub(crate) const STREAM_END_FRAME: &[u8] = b"event: gotoes.stream_end\ndata: {}\n\n";

/// `id: N` alone, the sequence the stream starts after; 0 before the
/// first event.
pub(crate) fn start_frame(start: Option<Seq>) -> Bytes {
    let id = start.map_or(0, Seq::get);
    Bytes::from(format!("id: {id}\n\n"))
}

/// `event: gotoes.error` with `body` on one line.
pub(crate) fn error_frame(body: &ErrorBody) -> Bytes {
    let json = serde_json::to_vec(body).unwrap_or_default();
    let mut frame = b"event: gotoes.error\ndata: ".to_vec();
    frame.extend_from_slice(&one_line(json));
    frame.extend_from_slice(b"\n\n");
    Bytes::from(frame)
}
