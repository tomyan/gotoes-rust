//! The frames of a live stream (`PROTOCOL.md` section 7): the fields of
//! the Server-Sent Events format, gathered line by line, and the form of
//! each frame the protocol defines.

use gotoes_protocol::MAX_SEQUENCE;

#[cfg(test)]
mod tests;

/// The name of the control frame that ends a stream.
const STREAM_END: &str = "gotoes.stream_end";

/// The name of the control frame that carries an error body.
const STREAM_ERROR: &str = "gotoes.error";

/// A frame of section 7.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Frame {
    /// `id:` with no `event:` line: the sequence the stream starts after,
    /// or `None` when the `id` is empty, a stream that does not start at a
    /// sequence (founder decision 78); and its `data:`, if it has one
    /// (the window of a `latest_n` query; `MAPPING.md`, slice Q2).
    Start(Option<i64>, Option<String>),
    /// An event: its `id`, its `event` (the schema type) and its `data`.
    Event {
        id: String,
        event: String,
        data: String,
    },
    /// `gotoes.stream_end`.
    End,
    /// `gotoes.error`, with its data.
    Error(String),
    /// A control frame of another name, which version 1 does not have.
    OtherControl,
    /// A frame of no form section 7 defines, and why.
    Malformed(String),
}

/// The fields of the frame being read.
#[derive(Debug, Default)]
pub(crate) struct Fields {
    id: Option<String>,
    event: Option<String>,
    data: Option<String>,
    /// The bytes of the frame's fields so far.
    size: usize,
}

impl Fields {
    /// Reads one line of a frame, and returns the frame that a blank line
    /// ends. A frame with no field (a comment, such as a heartbeat) is not
    /// returned. A frame whose fields hold more than `limit` bytes is
    /// malformed.
    pub(crate) fn line(&mut self, line: &[u8], limit: usize) -> Option<Frame> {
        if line.is_empty() {
            let fields = std::mem::take(self);
            return fields.frame();
        }
        let Ok(line) = std::str::from_utf8(line) else {
            *self = Self::default();
            return Some(Frame::Malformed("a line that is not UTF-8".to_owned()));
        };
        self.size = self.size.saturating_add(line.len());
        if self.size > limit {
            *self = Self::default();
            return Some(Frame::Malformed(
                "a frame longer than the client reads (Settings::max_response_bytes)".to_owned(),
            ));
        }
        self.field(line);
        None
    }

    /// Records the field of `line`; a comment and a field section 7 does
    /// not use are left out.
    fn field(&mut self, line: &str) {
        if line.starts_with(':') {
            return;
        }
        let (name, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value).to_owned();
        match name {
            "id" => self.id = Some(value),
            "event" => self.event = Some(value),
            "data" => match &mut self.data {
                Some(data) => {
                    data.push('\n');
                    data.push_str(&value);
                }
                None => self.data = Some(value),
            },
            _ => {}
        }
    }

    /// The frame these fields make, if any.
    fn frame(self) -> Option<Frame> {
        Some(match (self.id, self.event, self.data) {
            (None, None, None) => return None,
            (Some(id), None, data) => start(&id, data),
            (Some(id), Some(event), Some(data)) => Frame::Event { id, event, data },
            (Some(_), _, _) => {
                Frame::Malformed("a frame with an id and an event but no data".to_owned())
            }
            (None, Some(name), data) => match name.as_str() {
                STREAM_END => Frame::End,
                STREAM_ERROR => Frame::Error(data.unwrap_or_default()),
                _ => Frame::OtherControl,
            },
            (None, None, Some(_)) => {
                Frame::Malformed("a frame with data and neither an id nor an event".to_owned())
            }
        })
    }
}

/// The start frame whose `id` is `id` and whose data is `data`; an empty
/// `id` is a start at no sequence.
fn start(id: &str, data: Option<String>) -> Frame {
    if id.is_empty() {
        return Frame::Start(None, data);
    }
    match parse_id(id) {
        Some(seq) => Frame::Start(Some(seq), data),
        None => Frame::Malformed(format!(
            "a start frame whose id {id:?} is not an integer from 0 to {MAX_SEQUENCE}"
        )),
    }
}

/// `id` as an integer from 0 to [`MAX_SEQUENCE`]: decimal digits only, as
/// section 2 writes an integer that is not negative.
pub(crate) fn parse_id(id: &str) -> Option<i64> {
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    id.parse().ok().filter(|&value: &i64| value <= MAX_SEQUENCE)
}
