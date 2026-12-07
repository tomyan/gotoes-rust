//! Section 7: the live stream over Server-Sent Events.

use std::time::Duration;

use bytes::Bytes;
use http::Method;
use serde_json::{Value, json};

use crate::events::{append, quote, stored};
use crate::refusals::{any_refusal, names_field, refused};
use crate::target::{base_url, unique};
use crate::wire::{DEADLINE, Open, get, media_type, open};

/// A frame of the stream: a comment, or its fields in order.
#[derive(Debug, PartialEq)]
enum Frame {
    Comment(String),
    Fields(Vec<(String, String)>),
}

/// A stream's frames, read from its body as they come.
struct Frames {
    open: Open,
    buffer: String,
}

impl Frames {
    /// The next frame, each piece of it within `within`, or `None`
    /// when the body ends.
    async fn next(&mut self, within: Duration) -> Option<Frame> {
        loop {
            if let Some(end) = self.buffer.find("\n\n") {
                let text: String = self.buffer.drain(..end + 2).collect();
                return Some(parse(text.trim_end_matches('\n')));
            }
            let piece = self.open.piece(within).await;
            let Some(piece) = piece else {
                assert!(self.buffer.is_empty(), "a frame cut off: {:?}", self.buffer);
                return None;
            };
            self.buffer
                .push_str(std::str::from_utf8(&piece).expect("UTF-8"));
        }
    }

    /// The next frame that is not a comment, which must come: a
    /// heartbeat may come between any two frames.
    async fn frame(&mut self) -> Frame {
        loop {
            match self
                .next(DEADLINE)
                .await
                .expect("a frame before the body ends")
            {
                Frame::Comment(_) => {}
                frame @ Frame::Fields(_) => return frame,
            }
        }
    }

    /// Checks that the body ends with no other frame than comments.
    async fn end(&mut self) {
        while let Some(frame) = self.next(DEADLINE).await {
            assert!(
                matches!(frame, Frame::Comment(_)),
                "{frame:?} after the end"
            );
        }
    }
}

fn parse(text: &str) -> Frame {
    if let Some(comment) = text.strip_prefix(':') {
        assert!(!comment.contains('\n'), "{text}");
        return Frame::Comment(comment.trim_start().to_owned());
    }
    let fields = text
        .lines()
        .map(|line| {
            // The event stream format: a field's name, and after the first
            // colon its value, less one leading space.
            let (name, value) = line.split_once(':').unwrap_or((line, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            (name.to_owned(), value.to_owned())
        })
        .collect();
    Frame::Fields(fields)
}

fn start_frame(seq: i64) -> Frame {
    Frame::Fields(vec![("id".to_owned(), seq.to_string())])
}

/// `text` URL-encoded: every byte but the unreserved ones as `%XX`.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn path(query: &Value) -> String {
    format!("/v1/events/stream?query={}", encoded(&query.to_string()))
}

/// Opens the stream of `query`, which must be answered 200 with section
/// 7's headers.
async fn stream(base_url: &str, query: &Value, headers: &[(&str, &str)]) -> Frames {
    let open = open(base_url, Method::GET, &path(query), headers, Bytes::new()).await;
    assert_eq!(open.status, 200, "{query}");
    let header = |name: &str| {
        open.headers
            .get(name)
            .map(|value| value.to_str().expect("ASCII"))
    };
    let content_type = header("content-type").expect("a Content-Type");
    assert_eq!(media_type(content_type), "text/event-stream");
    assert_eq!(header("cache-control"), Some("no-cache, no-transform"));
    assert_eq!(header("x-accel-buffering"), Some("no"));
    Frames {
        open,
        buffer: String::new(),
    }
}

/// Opens the stream of `query` with `headers` and checks that its first
/// frame is the start frame naming `start`.
async fn opened(base_url: &str, query: &Value, headers: &[(&str, &str)], start: i64) -> Frames {
    let mut frames = stream(base_url, query, headers).await;
    assert_eq!(frames.frame().await, start_frame(start));
    frames
}

/// The event frame section 7 writes for the event at `seq`.
async fn event_frame(base_url: &str, seq: i64) -> Frame {
    let event = stored(base_url, seq).await;
    let schema_type = event["metadata"]["schema_type"]
        .as_str()
        .expect("a schema type")
        .to_owned();
    let data = Value::Object(event);
    Frame::Fields(vec![
        ("id".to_owned(), seq.to_string()),
        ("event".to_owned(), schema_type),
        ("data".to_owned(), data.to_string()),
    ])
}

/// Reads an event frame and checks it against the stored event: its
/// `data` is compared as JSON.
async fn assert_event(base_url: &str, frames: &mut Frames, seq: i64) {
    let (Frame::Fields(got), Frame::Fields(want)) =
        (frames.frame().await, event_frame(base_url, seq).await)
    else {
        unreachable!("frame() reads no comment, and event_frame() writes fields")
    };
    let field = |fields: &[(String, String)], name: &str| {
        let mut values = fields.iter().filter(|(field, _)| field == name);
        let (_, value) = values
            .next()
            .unwrap_or_else(|| panic!("no {name}: {fields:?}"));
        assert!(values.next().is_none(), "{name} twice: {fields:?}");
        value.clone()
    };
    assert_eq!(field(&got, "id"), field(&want, "id"));
    assert_eq!(field(&got, "event"), field(&want, "event"));
    let data = |fields: &[(String, String)]| {
        serde_json::from_str::<Value>(&field(fields, "data")).expect("JSON")
    };
    assert_eq!(data(&got), data(&want));
}

/// The headers, the start frame and then one event frame per event, in
/// order, for events stored before and after the open.
pub(crate) async fn frames_in_order(base_url: &str) {
    let namespace = unique("quotes");
    let seqs = quotes(base_url, &namespace, 2).await;
    let options = json!({"since_sequence": seqs[0]});
    let query = json!({"filters": [{"namespace": namespace}], "options": options});
    let mut frames = opened(base_url, &query, &[], seqs[0]).await;
    assert_event(base_url, &mut frames, seqs[1]).await;
    // An event whose schema type is a control frame's name is sent in an
    // event frame: no prefix is reserved.
    let mut named = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
    named["schema_type"] = json!("gotoes.stream_end");
    let third = append(base_url, &named).await;
    assert_event(base_url, &mut frames, third).await;
}

/// At `to_sequence` the stream sends `gotoes.stream_end` with `{}` and
/// the server closes the connection.
pub(crate) async fn ends_at_to_sequence(base_url: &str) {
    let namespace = unique("quotes");
    let seqs = quotes(base_url, &namespace, 3).await;
    let options = json!({"since_sequence": seqs[0], "to_sequence": seqs[1]});
    let query = json!({"filters": [{"namespace": namespace}], "options": options});
    let mut frames = opened(base_url, &query, &[], seqs[0]).await;
    assert_event(base_url, &mut frames, seqs[1]).await;
    let end = vec![
        ("event".to_owned(), "gotoes.stream_end".to_owned()),
        ("data".to_owned(), "{}".to_owned()),
    ];
    assert_eq!(frames.frame().await, Frame::Fields(end));
    frames.end().await;
}

/// Appends `count` quotes in `namespace` and returns their sequences.
async fn quotes(base_url: &str, namespace: &str, count: usize) -> Vec<i64> {
    let mut seqs = Vec::new();
    for n in 0..count {
        let request = quote(namespace, "delivery-1", json!({"carrier": "acme", "n": n}));
        seqs.push(append(base_url, &request).await);
    }
    seqs
}

/// `Last-Event-ID` replaces the start selector with `since_sequence`; a
/// value that is not a non-negative integer is 400.
pub(crate) async fn resumed(base_url: &str) {
    let namespace = unique("quotes");
    let seqs = quotes(base_url, &namespace, 2).await;
    let query = json!({"filters": [{"namespace": namespace}], "options": {"from_now": true}});
    let id = seqs[0].to_string();
    let mut frames = opened(base_url, &query, &[("last-event-id", &id)], seqs[0]).await;
    assert_event(base_url, &mut frames, seqs[1]).await;
    for id in ["quote", "-1", "1.5"] {
        refused_last_event_id(base_url, &query, id).await;
    }
}

/// Checks that the stream of `query` with `Last-Event-ID: id` is 400 with
/// an error body.
async fn refused_last_event_id(base_url: &str, query: &Value, id: &str) {
    let headers = [("last-event-id", id)];
    let open = open(base_url, Method::GET, &path(query), &headers, Bytes::new()).await;
    let response = open.rest().await;
    assert_eq!(response.status, 400, "{id:?}");
    any_refusal(&response);
}

/// The interval a stream's server states in `GoToES-Heartbeat-Ms`: an
/// integer of 1 or above.
fn stated_interval(frames: &Frames) -> Duration {
    let stated = frames.open.headers.get("gotoes-heartbeat-ms");
    let stated = stated
        .expect("GoToES-Heartbeat-Ms")
        .to_str()
        .expect("ASCII");
    let interval: u64 = stated.parse().expect("an integer");
    assert!(interval >= 1, "{stated}");
    Duration::from_millis(interval)
}

/// What the heartbeat check allows beyond three intervals, for the frame to
/// be written and read on a loaded machine: a tenth of nextest's 5 s.
const HEARTBEAT_MARGIN: Duration = Duration::from_millis(500);

/// A heartbeat comment comes within three of the intervals the server
/// states in `GoToES-Heartbeat-Ms` (section 7's rule for a client), plus
/// [`HEARTBEAT_MARGIN`].
pub(crate) async fn heartbeats(base_url: &str) {
    let filters = [json!({"namespace": unique("quotes")})];
    let query = json!({"filters": filters, "options": {"from_now": true}});
    let mut frames = stream(base_url, &query, &[]).await;
    let within = stated_interval(&frames) * 3 + HEARTBEAT_MARGIN;
    let Frame::Fields(start) = frames.frame().await else {
        unreachable!("frame() reads no comment")
    };
    assert_eq!(start[0].0, "id", "the start frame first");
    let heartbeat = Some(Frame::Comment("heartbeat".to_owned()));
    assert_eq!(frames.next(within).await, heartbeat);
}

/// A live query asking a historical read, a missing or malformed `query`,
/// and an undefined field are refused before the stream, with an error
/// body.
pub(crate) async fn refused_streams(base_url: &str) {
    // Section 7: refused as the store refuses them on a live query, which
    // is section 6's `invalid_query_options`.
    for options in [
        json!({"from_primary": true}),
        json!({"at_least_sequence": 1}),
    ] {
        let response = get(base_url, &path(&json!({"options": options}))).await;
        refused(&response, "invalid_query_options");
    }
    // A request with no `query` is not checked: section 7 does not say
    // what it gets (`TIDY.md`, "2026-12-07, slice B5" item 7).
    let malformed = [
        "/v1/events/stream?query=%7B".to_owned(),
        "/v1/events/stream?query=%5B%5D".to_owned(),
    ];
    for target in malformed {
        refused(&get(base_url, &target).await, "invalid_request");
    }
    named_in_the_query(base_url).await;
}

/// Section 2's strictness in the `query` of section 7, which is section
/// 6's object: an undefined field, and an integer written `7.0`, `1e0` or
/// `-0`, are refused naming the field.
async fn named_in_the_query(base_url: &str) {
    let undefined = get(base_url, &path(&json!({"carriers": []}))).await;
    names_field(&undefined, "carriers");
    for written in ["7.0", "1e0", "-0"] {
        let query = format!(r#"{{"options": {{"since_sequence": {written}}}}}"#);
        let target = format!("/v1/events/stream?query={}", encoded(&query));
        names_field(&get(base_url, &target).await, "since_sequence");
    }
}

#[tokio::test]
async fn given_a_stream_then_the_start_frame_comes_first_and_each_event_frame_in_order() {
    frames_in_order(&base_url().await).await;
}

#[tokio::test]
async fn given_a_to_sequence_then_the_stream_ends_with_gotoes_stream_end() {
    ends_at_to_sequence(&base_url().await).await;
}

#[tokio::test]
async fn given_last_event_id_then_the_stream_resumes_after_it() {
    resumed(&base_url().await).await;
}

#[tokio::test]
async fn given_an_idle_stream_then_a_heartbeat_comes_within_three_intervals() {
    heartbeats(&base_url().await).await;
}

#[tokio::test]
async fn given_a_stream_request_the_server_refuses_then_it_has_the_error_body() {
    refused_streams(&base_url().await).await;
}
