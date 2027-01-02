//! Server-Sent Events frames: the bytes written to a stream for one event
//! and for one heartbeat, and the control frames of `PROTOCOL.md` section
//! 7 (the start frame, `gotoes.stream_end` and `gotoes.error`).

use bytes::Bytes;
use gotoes::Seq;
use gotoes_protocol::{ErrorBody, StartAt, StartData};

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

/// What a stream's start frame says (`PROTOCOL.md` section 7): where the
/// stream starts, on its `id` line, and its start data (the window of a
/// `latest_n` query, the time a start at a time starts from) on its
/// `data:` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StartFrame {
    pub(crate) at: StartAt,
    pub(crate) data: StartData,
}

impl StartFrame {
    /// The sequence the stream starts after, if it starts at one.
    pub(crate) fn after(&self) -> Option<Seq> {
        self.at.after()
    }

    /// The frame's bytes: the `id` line (`id: N`, `id: 0` before the first
    /// sequence, an empty `id:` at no sequence), the `data:` line when the
    /// start data holds a window or a time, and the blank line. The route
    /// wrote the start data once when the read opened, so writing it here
    /// does not fail; were it to, the frame has no `data:` line.
    pub(crate) fn frame(&self) -> Bytes {
        let mut frame = match self.at {
            StartAt::Beginning => "id: 0\n".to_owned(),
            StartAt::After(seq) => format!("id: {seq}\n"),
            StartAt::NoSequence => "id:\n".to_owned(),
        };
        let carried = self.data.window.is_some() || self.data.from_time.is_some();
        if let Some(data) = carried
            .then(|| serde_json::to_string(&self.data).ok())
            .flatten()
        {
            frame.push_str("data: ");
            frame.push_str(&data);
            frame.push('\n');
        }
        frame.push('\n');
        Bytes::from(frame)
    }
}

/// `event: gotoes.error` with `body` on one line.
pub(crate) fn error_frame(body: &ErrorBody) -> Bytes {
    let json = serde_json::to_vec(body).unwrap_or_default();
    let mut frame = b"event: gotoes.error\ndata: ".to_vec();
    frame.extend_from_slice(&one_line(json));
    frame.extend_from_slice(b"\n\n");
    Bytes::from(frame)
}
