//! The start frame: the sequence a stream starts after, for each start a
//! query can name (`PROTOCOL.md` section 7), as the store's live stream
//! reports it (`gotoes::QueryStart`, founder decision 77), here the memory
//! store's: unfiltered, with no read of the store but the live query.

use std::num::NonZeroU32;

use gotoes::{Delivery, EventParams, EventStore, Start};
use http::StatusCode;
use serde::Serialize;

use super::super::support_tests::seq;
use super::support_tests::{Spy, Spying, router, stream};
use crate::StreamSettings;

/// A delivery booked, an event of a second schema type.
#[derive(Serialize)]
struct Booked {
    carrier: &'static str,
}

impl gotoes::Payload for Booked {
    const SCHEMA_TYPE: &'static str = "delivery_booked_v1";
}

/// The `id` line of a start frame with a `data:` line, and the window that
/// line carries.
fn id_and_window(frame: &str) -> (String, serde_json::Value) {
    let lines: Vec<&str> = frame.trim_end().lines().collect();
    assert_eq!(lines.len(), 2, "{frame:?}");
    let data = lines[1].strip_prefix("data: ").expect("a data line");
    let data: serde_json::Value = serde_json::from_str(data).expect("JSON");
    assert_eq!(
        data.as_object().map(serde_json::Map::len),
        Some(1),
        "{data}"
    );
    (lines[0].to_owned(), data["window"].clone())
}

/// The start frame of a stream of `query` over `spy`, and the event frame
/// after it, if one is sent at once.
async fn start_frame(spy: &std::sync::Arc<Spy>, query: &str) -> String {
    let mut opened = stream(&router(spy, StreamSettings::default()), query, None).await;
    assert_eq!(opened.status, StatusCode::OK);
    opened.frame().await.expect("a start frame")
}

/// Appends a quote by `owner-b`, then two by `owner-a`: sequences 1, 2, 3.
async fn three_quotes(spy: &Spy) {
    spy.quote("owner-b", "west").await;
    spy.quote("owner-a", "acme").await;
    spy.quote("owner-a", "north").await;
}

const OWNER_A: &str = r#""filters": [{"owners": ["owner-a"]}]"#;

#[tokio::test]
async fn given_no_start_then_the_stream_starts_after_0_and_makes_one_query() {
    let spy = Spy::started();
    three_quotes(&spy).await;

    assert_eq!(start_frame(&spy, "{}").await, "id: 0\n\n");
    assert_eq!(
        start_frame(&spy, r#"{"options": {"since_sequence": 0}}"#).await,
        "id: 0\n\n"
    );
    assert_eq!(
        start_frame(&spy, r#"{"options": {"latest_n": 0}}"#).await,
        "id: 0\n\n"
    );
    let queries = spy.queries();
    assert_eq!(queries.len(), 3);
    for options in queries {
        assert_eq!(options.start, Start::Beginning);
        assert_eq!(options.delivery, Delivery::Live);
    }
}

#[tokio::test]
async fn given_a_since_sequence_then_the_stream_starts_after_it() {
    let spy = Spy::started();
    three_quotes(&spy).await;

    let mut opened = stream(
        &router(&spy, StreamSettings::default()),
        r#"{"options": {"since_sequence": 2}}"#,
        None,
    )
    .await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 2\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 3\n"));
    assert_eq!(spy.queries().len(), 1);
}

#[tokio::test]
async fn given_from_now_then_the_stream_starts_after_the_store_highest_sequence_unfiltered() {
    let spy = Spy::started();
    three_quotes(&spy).await;
    spy.quote("owner-b", "east").await;

    let query = format!(r#"{{{OWNER_A}, "options": {{"from_now": true}}}}"#);
    let mut opened = stream(&router(&spy, StreamSettings::default()), &query, None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 4\n\n"));
    let queries = spy.queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(queries[0].start, Start::Now);
    assert_eq!(queries[0].delivery, Delivery::Live);
    assert_eq!(spy.filters()[0].len(), 1);

    let appended = spy.quote("owner-a", "south").await;
    let frame = opened.frame().await.unwrap();
    assert!(frame.starts_with(&format!("id: {appended}\n")), "{frame}");
}

#[tokio::test]
async fn given_from_now_on_an_empty_store_then_the_stream_starts_after_0() {
    let spy = Spy::started();
    assert_eq!(
        start_frame(&spy, r#"{"options": {"from_now": true}}"#).await,
        "id: 0\n\n"
    );
}

#[tokio::test]
async fn given_latest_n_then_the_stream_starts_where_the_store_says() {
    let spy = Spy::started();
    three_quotes(&spy).await;
    spy.quote("owner-a", "south").await;

    // Founder decision 94: one below the first of the latest n, in place
    // of the memory store's cursor (Go's cursorBeforeLatestN). The window (slice Q2) is on the `data:` line: owner-a's events are
    // 2, 3 and 4.
    let latest_two = format!(r#"{{{OWNER_A}, "options": {{"latest_n": 2}}}}"#);
    let (id, window) = id_and_window(&start_frame(&spy, &latest_two).await);
    assert_eq!(id, "id: 2");
    assert_eq!(
        (window["count"].clone(), window["first"]["seq"].clone()),
        (2.into(), 3.into())
    );
    assert_eq!(window["last"]["seq"], 4);
    let latest_ten = format!(r#"{{{OWNER_A}, "options": {{"latest_n": 10}}}}"#);
    let (id, window) = id_and_window(&start_frame(&spy, &latest_ten).await);
    assert_eq!(id, "id: 1");
    assert_eq!(
        (window["count"].clone(), window["first"]["seq"].clone()),
        (3.into(), 2.into())
    );
    assert_eq!(window["last"]["seq"], 4);
    let queries = spy.queries();
    assert_eq!(queries.len(), 2);
    assert_eq!(
        queries[0].start,
        Start::LatestN(NonZeroU32::new(2).unwrap())
    );
    assert_eq!(queries[0].delivery, Delivery::Live);
}

#[tokio::test]
async fn given_a_start_time_then_the_start_frame_has_an_empty_id_and_the_stream_delivers_from_the_time()
 {
    let spy = Spy::started();
    three_quotes(&spy).await;

    // Founder decision 78: a stream from a time or an interval does not
    // start at a sequence, so its start frame's id is empty. Founder
    // decision 92: its `data:` line has the time it starts from.
    let past = format!(r#"{{{OWNER_A}, "options": {{"from_time": "2020-01-01T00:00:00Z"}}}}"#);
    let mut opened = stream(&router(&spy, StreamSettings::default()), &past, None).await;
    assert_eq!(
        opened.frame().await.as_deref(),
        Some("id:\ndata: {\"from_time\":\"2020-01-01T00:00:00Z\"}\n\n")
    );
    assert!(opened.frame().await.unwrap().starts_with("id: 2\n"));
    let interval = format!(r#"{{{OWNER_A}, "options": {{"from_interval_ms": 3600000}}}}"#);
    let frame = start_frame(&spy, &interval).await;
    assert!(frame.starts_with("id:\ndata: {\"from_time\":\""), "{frame}");
    let future = format!(r#"{{{OWNER_A}, "options": {{"from_time": "2999-01-01T00:00:00Z"}}}}"#);
    assert_eq!(
        start_frame(&spy, &future).await,
        "id:\ndata: {\"from_time\":\"2999-01-01T00:00:00Z\"}\n\n"
    );
    assert_eq!(spy.queries().len(), 3);
}

#[tokio::test]
async fn given_from_latest_schema_type_then_the_start_frame_has_the_sequence_below_its_newest_event_and_the_stream_delivers_from_it()
 {
    let spy = Spy::started();
    spy.quote("owner-a", "acme").await;
    let booked = EventParams::new("delivery", "delivery-1", Booked { carrier: "acme" });
    spy.store().add_event(booked).await.unwrap();
    spy.quote("owner-a", "north").await;
    let booked = EventParams::new("delivery", "delivery-1", Booked { carrier: "north" });
    spy.store().add_event(booked).await.unwrap();

    let query = r#"{"options": {"from_latest_schema_type": "quote_received_v1"}}"#;
    let mut opened = stream(&router(&spy, StreamSettings::default()), query, None).await;

    // Founder decision 92: with no filter, one sequence resumes the stream.
    assert_eq!(opened.frame().await.as_deref(), Some("id: 2\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 3\n"));
    let start = Start::LatestOfSchemaType("quote_received_v1".to_owned());
    assert_eq!(spy.queries().len(), 1);
    assert_eq!(spy.queries()[0].start, start);
}

#[tokio::test]
async fn given_a_last_event_id_then_the_stream_starts_after_it_whatever_the_query_names() {
    let spy = Spy::started();
    three_quotes(&spy).await;

    let mut opened = stream(
        &router(&spy, StreamSettings::default()),
        r#"{"options": {"from_now": true}}"#,
        Some("1"),
    )
    .await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 1\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 2\n"));
    let queries = spy.queries();
    assert_eq!(queries.len(), 1);
    assert_eq!(queries[0].start, Start::AfterSeq(seq(1)));
}

// New (founder decision 78): a resume is a start after a sequence,
// whatever start the query names, so its start frame has that sequence.
#[tokio::test]
async fn given_a_last_event_id_on_a_query_from_a_time_an_interval_or_a_schema_type_then_the_start_frame_has_its_sequence()
 {
    let spy = Spy::started();
    three_quotes(&spy).await;
    let queries = [
        r#"{"options": {"from_time": "2020-01-01T00:00:00Z"}}"#,
        r#"{"options": {"from_interval_ms": 3600000}}"#,
        r#"{"options": {"from_latest_schema_type": "quote_received_v1"}}"#,
    ];
    for query in queries {
        let router = router(&spy, StreamSettings::default());
        let mut opened = stream(&router, query, Some("2")).await;
        assert_eq!(
            opened.frame().await.as_deref(),
            Some("id: 2\n\n"),
            "{query}"
        );
        assert!(
            opened.frame().await.unwrap().starts_with("id: 3\n"),
            "{query}"
        );
        let mut zero = stream(&router, query, Some("0")).await;
        assert_eq!(zero.frame().await.as_deref(), Some("id: 0\n\n"), "{query}");
    }
}

#[tokio::test]
async fn given_a_start_the_store_cannot_report_then_gotoes_error_is_sent_in_place_of_the_start_frame()
 {
    let queries = [
        r#"{"options": {"from_now": true}}"#,
        r#"{"options": {"since_sequence": 2}}"#,
        r#"{"options": {"latest_n": 2}}"#,
    ];
    for query in queries {
        let spy = Spy::started();
        spy.store().close();
        let mut opened = stream(&router(&spy, StreamSettings::default()), query, None).await;

        assert_eq!(opened.status, StatusCode::OK, "{query}");
        let frame = opened.frame().await.expect("a frame");
        assert!(frame.starts_with("event: gotoes.error\n"), "{frame}");
        assert!(frame.contains(r#""kind":"store_closed""#), "{frame}");
        assert_eq!(opened.frame().await, None, "{query}");
        assert_eq!(spy.queries().len(), 1);
    }
}

#[tokio::test]
async fn given_from_now_and_a_to_sequence_below_the_newest_match_then_the_stream_ends_at_once() {
    let spy = Spy::started();
    spy.quote("owner-a", "acme").await;
    spy.quote("owner-b", "west").await;
    spy.quote("owner-a", "north").await;
    let query = format!(r#"{{{OWNER_A}, "options": {{"from_now": true, "to_sequence": 2}}}}"#);

    let mut opened = stream(&router(&spy, StreamSettings::default()), &query, None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 3\n\n"));
    let end = opened.frame().await;
    assert_eq!(
        end.as_deref(),
        Some("event: gotoes.stream_end\ndata: {}\n\n")
    );
    assert_eq!(spy.queries().len(), 1);
    assert_eq!(spy.queries()[0].to_seq, Some(seq(2)));
}
