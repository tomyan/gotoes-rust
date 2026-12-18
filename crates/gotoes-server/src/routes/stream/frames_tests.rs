//! The frames and headers of a stream response, read from the router
//! without a socket.

use std::sync::Arc;
use std::time::Duration;

use gotoes::{EventStore, StoreErrorKind};
use gotoes_memorystore::MemoryStore;
use gotoes_protocol::MAX_SEQUENCE;
use http::StatusCode;
use tokio::time::Instant;

use super::super::scripted_tests::{refused, scripted, stream_event};
use super::heartbeat_ms;
use super::support_tests::{Spy, Spying, router, stream};
use crate::{NonZeroDuration, StreamSettings};

fn millis(value: u64) -> NonZeroDuration {
    NonZeroDuration::new(Duration::from_millis(value)).expect("not zero")
}

fn data_of(frame: &str) -> serde_json::Value {
    let data = frame
        .lines()
        .find_map(|line| line.strip_prefix("data: "))
        .expect("a data line");
    serde_json::from_str(data).expect("JSON data")
}

// Go: TestHandler_GivenMatchingEvent_WhenFrameIsWritten_ThenProtocolFieldsAndHeadersMatch
// (sse/handler_stream_test.go); the data is section 8's event object.
#[tokio::test]
async fn given_a_stored_event_then_the_frames_and_headers_are_the_protocols() {
    let spy = Spy::started();
    let seq = spy.quote("owner-a", "acme").await;
    let event = spy.store().event_by_seq(seq).await.unwrap();

    let mut opened = stream(&router(&spy, StreamSettings::default()), "{}", None).await;

    assert_eq!(opened.status, StatusCode::OK);
    let header = |name: &str| {
        opened
            .headers
            .get(name)
            .map(|value| value.to_str().unwrap())
    };
    assert_eq!(header("content-type"), Some("text/event-stream"));
    assert_eq!(header("cache-control"), Some("no-cache, no-transform"));
    assert_eq!(header("x-accel-buffering"), Some("no"));
    assert_eq!(header("gotoes-heartbeat-ms"), Some("15000"));
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let want = format!(
        "id: 1\nevent: quote_received_v1\ndata: {}\n\n",
        serde_json::to_string(&event).unwrap()
    );
    assert_eq!(opened.frame().await, Some(want));
}

#[test]
fn the_heartbeat_header_is_whole_milliseconds_rounded_up() {
    let cases = [
        (Duration::from_millis(50), "50"),
        (Duration::from_micros(1_500), "2"),
        (Duration::from_nanos(1), "1"),
        (Duration::from_nanos(2_000_001), "3"),
        (Duration::from_secs(15), "15000"),
    ];
    for (heartbeat, want) in cases {
        let heartbeat = NonZeroDuration::new(heartbeat).unwrap();
        assert_eq!(heartbeat_ms(heartbeat), want, "{heartbeat:?}");
    }
}

// Go: TestHandler_GivenIdleStream_WhenHeartbeatElapses_ThenCommentFrameIsEmittedWithoutCursor
// (sse/handler_stream_test.go).
#[tokio::test]
async fn given_an_idle_stream_when_the_heartbeat_elapses_then_a_comment_frame_is_sent() {
    let spy = Spy::started();
    let settings = StreamSettings::default().with_heartbeat(millis(5));
    let mut opened = stream(&router(&spy, settings), "{}", None).await;

    assert_eq!(opened.headers["gotoes-heartbeat-ms"], "5");
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let started = Instant::now();
    assert_eq!(opened.frame().await.as_deref(), Some(": heartbeat\n\n"));
    assert!(
        started.elapsed() >= Duration::from_millis(4),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(opened.frame().await.as_deref(), Some(": heartbeat\n\n"));
}

// Go: TestHandler_GivenConnectedSubscriber_WhenEventIsAppended_ThenLiveTailIsDelivered
// (sse/handler_stream_test.go).
#[tokio::test]
async fn given_an_open_stream_when_an_event_is_appended_then_it_is_delivered() {
    let spy = Spy::started();
    let query = r#"{"options": {"from_now": true}}"#;
    let mut opened = stream(&router(&spy, StreamSettings::default()), query, None).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));

    let seq = spy.quote("owner-a", "live").await;

    let frame = opened.frame().await.unwrap();
    assert!(frame.starts_with(&format!("id: {seq}\n")), "{frame}");
    assert_eq!(data_of(&frame)["data"]["carrier"], "live");
}

#[tokio::test]
async fn given_a_to_sequence_when_it_is_reached_then_stream_end_is_sent_and_the_body_ends() {
    let spy = Spy::started();
    for carrier in ["acme", "north", "south"] {
        spy.quote("owner-a", carrier).await;
    }
    let query = r#"{"options": {"to_sequence": 2}}"#;
    let mut opened = stream(&router(&spy, StreamSettings::default()), query, None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 1\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 2\n"));
    let end = opened.frame().await;
    assert_eq!(
        end.as_deref(),
        Some("event: gotoes.stream_end\ndata: {}\n\n")
    );
    assert_eq!(opened.frame().await, None);
}

// Go: TestHandler_GivenAnUnstartedStore_WhenAClientConnects_ThenTheConnectionClosesWithStreamError
// (sse/handler_unstarted_store_test.go).
#[tokio::test]
async fn given_an_unstarted_store_then_gotoes_error_is_sent_and_the_body_ends() {
    let store = Arc::new(MemoryStore::new());
    let mut opened = stream(&router(&store, StreamSettings::default()), "{}", None).await;

    // The store reports no start, so gotoes.error comes in place of the
    // start frame (founder decision 77; TIDY.md "2026-12-12, slice B6"
    // item 3).
    assert_eq!(opened.status, StatusCode::OK);
    let frame = opened.frame().await.unwrap();
    assert!(frame.starts_with("event: gotoes.error\ndata: {"), "{frame}");
    assert_eq!(
        frame.lines().count(),
        3,
        "two fields and the blank line: {frame}"
    );
    let body = data_of(&frame);
    assert_eq!(body["error"]["kind"], "store_not_started", "{body}");
    assert!(body["error"]["message"].is_string(), "{body}");
    assert_eq!(opened.frame().await, None);
}

#[tokio::test]
async fn given_an_error_after_an_event_then_gotoes_error_carries_its_kind_and_the_body_ends() {
    let router = scripted(vec![
        Ok(stream_event(1)),
        refused(StoreErrorKind::StoreClosed),
    ]);
    let mut opened = stream(&router, "{}", None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let event = opened.frame().await.unwrap();
    assert!(
        event.starts_with("id: 1\nevent: quote_received_v1\ndata: {"),
        "{event}"
    );
    assert_eq!(event.lines().count(), 4, "the data is one line: {event:?}");
    let sent: gotoes::Event = serde_json::from_value(data_of(&event)).unwrap();
    assert_eq!(
        serde_json::to_value(&sent).unwrap(),
        serde_json::to_value(stream_event(1).event).unwrap()
    );
    let error = data_of(&opened.frame().await.unwrap());
    assert_eq!(error["error"]["kind"], "store_closed", "{error}");
    assert_eq!(opened.frame().await, None);
}

#[tokio::test]
async fn given_a_store_that_ends_then_stream_end_is_sent() {
    let mut opened = stream(&scripted(vec![Ok(stream_event(1))]), "{}", None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 1\n"));
    let end = opened.frame().await;
    assert_eq!(
        end.as_deref(),
        Some("event: gotoes.stream_end\ndata: {}\n\n")
    );
    assert_eq!(opened.frame().await, None);
}

/// The frames after the start frame of a stream whose store yields
/// `first`, then an event that is never reached.
async fn internal_error_for(first: gotoes::StreamEvent) {
    let mut opened = stream(&scripted(vec![Ok(first), Ok(stream_event(2))]), "{}", None).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let frame = opened.frame().await.unwrap();
    assert_internal_error(&frame);
    assert_eq!(opened.frame().await, None);
}

fn assert_internal_error(frame: &str) {
    assert!(frame.starts_with("event: gotoes.error\n"), "{frame:?}");
    let body = data_of(frame);
    assert_eq!(body["error"]["kind"], "internal", "{body}");
}

#[tokio::test]
async fn given_a_schema_type_with_a_line_break_then_gotoes_error_internal_is_sent_in_its_place() {
    for schema_type in [
        "quote\nreceived_v1",
        "quote\rreceived_v1",
        "quote_received_v1\n",
    ] {
        let mut event = stream_event(1);
        event.event.metadata.schema_type = schema_type.to_owned();
        internal_error_for(event).await;
    }
}

#[tokio::test]
async fn given_a_sequence_above_the_protocols_highest_then_gotoes_error_internal_is_sent() {
    internal_error_for(stream_event(MAX_SEQUENCE + 1)).await;
    let mut opened = stream(&scripted(vec![Ok(stream_event(MAX_SEQUENCE))]), "{}", None).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let frame = opened.frame().await.unwrap();
    assert!(
        frame.starts_with(&format!("id: {MAX_SEQUENCE}\n")),
        "{frame}"
    );
}

#[tokio::test]
async fn given_the_maximum_duration_when_it_passes_then_the_body_ends_with_no_final_frame() {
    let spy = Spy::started();
    let settings = StreamSettings::default()
        .with_heartbeat(millis(20))
        .with_max_connection_duration(millis(120));
    let started = Instant::now();
    let mut opened = stream(&router(&spy, settings), "{}", None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    assert_eq!(opened.frame().await.as_deref(), Some(": heartbeat\n\n"));
    assert_eq!(opened.frame_past_heartbeats().await, None);
    assert!(
        started.elapsed() >= Duration::from_millis(120),
        "{:?}",
        started.elapsed()
    );
}

// Go: TestHandler_GivenConnectedSubscriber_WhenRequestIsCancelled_ThenEventStreamIsClosed
// (sse/handler_stream_test.go): dropping the response drops the store's
// stream, Go's `Close`.
#[tokio::test]
async fn given_an_open_stream_when_the_response_is_dropped_then_the_stores_stream_is_dropped() {
    let spy = Spy::started();
    let mut opened = stream(&router(&spy, StreamSettings::default()), "{}", None).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    assert_eq!(spy.queries().len(), 1);
    assert_eq!(spy.dropped(), 0);

    drop(opened);

    assert_eq!(spy.dropped(), 1);
}

#[tokio::test]
async fn given_a_start_at_or_after_to_sequence_then_stream_end_follows_the_start_frame() {
    let spy = Spy::started();
    for carrier in ["acme", "north", "south"] {
        spy.quote("owner-a", carrier).await;
    }
    let router = router(&spy, StreamSettings::default());
    let cases = [
        (
            r#"{"options": {"since_sequence": 2, "to_sequence": 2}}"#,
            None,
            "id: 2\n\n",
        ),
        (
            r#"{"options": {"since_sequence": 3, "to_sequence": 2}}"#,
            None,
            "id: 3\n\n",
        ),
        (r#"{"options": {"to_sequence": 2}}"#, Some("2"), "id: 2\n\n"),
    ];
    for (query, last_event_id, start) in cases {
        let mut opened = stream(&router, query, last_event_id).await;
        assert_eq!(opened.frame().await.as_deref(), Some(start), "{query}");
        let end = opened.frame().await;
        assert_eq!(
            end.as_deref(),
            Some("event: gotoes.stream_end\ndata: {}\n\n"),
            "{query}"
        );
        assert_eq!(opened.frame().await, None, "{query}");
    }
}

#[tokio::test]
async fn given_to_sequence_held_by_an_event_the_query_does_not_match_then_the_stream_stays_open() {
    let spy = Spy::started();
    spy.quote("owner-a", "acme").await;
    spy.quote("owner-b", "north").await;
    let settings = StreamSettings::default().with_heartbeat(millis(10));
    let query = r#"{"filters": [{"owners": ["owner-a"]}], "options": {"to_sequence": 2}}"#;
    let mut opened = stream(&router(&spy, settings), query, None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 1\n"));
    assert_eq!(opened.frame().await.as_deref(), Some(": heartbeat\n\n"));
}
