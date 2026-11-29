//! Server-Sent Events frames: the bytes written to a stream for one event
//! and for one heartbeat.

#[cfg(test)]
mod tests;

/// A comment line and the blank line that ends a frame. A comment carries
/// no `id`, so it does not change the client's `Last-Event-ID`.
const HEARTBEAT: &[u8] = b": heartbeat\n\n";

/// The frame written each time the heartbeat interval passes on an open
/// connection, whether or not events were sent in it: `: heartbeat\n\n`. It
/// reports that the connection is open and does not change the sequence a
/// client resumes from.
#[must_use]
pub fn heartbeat_frame() -> &'static [u8] {
    HEARTBEAT
}

/// The frame for one event:
/// `id: <sequence>\nevent: <schema type>\ndata: <data>\n\n`.
///
/// `schema_type` and `data` are written as they are given, as Go's
/// `eventFrame` writes them. Nothing is refused or escaped: a line feed or
/// carriage return in either one ends a line of the frame, and what follows
/// it is read by a client as another field or another frame. The caller
/// must pass a schema type and data that hold neither, for example compact
/// JSON.
#[must_use]
pub fn event_frame(sequence: i64, schema_type: &str, data: &[u8]) -> Vec<u8> {
    let mut frame = format!("id: {sequence}\nevent: {schema_type}\ndata: ").into_bytes();
    frame.extend_from_slice(data);
    frame.extend_from_slice(b"\n\n");
    frame
}
