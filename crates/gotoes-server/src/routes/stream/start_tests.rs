//! The start frame: the sequence a stream starts after, for each start a
//! query can name (`PROTOCOL.md` section 7), and the reads that find it.

use std::num::NonZeroU32;

use gotoes::{Delivery, EventParams, EventStore, Seq, Start, StoreErrorKind};
use gotoes_protocol::ErrorKind;
use http::StatusCode;
use serde::Serialize;

use super::super::scripted_tests::{refused, scripted};
use super::support_tests::{Spy, router, stream};
use crate::StreamSettings;

/// A delivery booked, an event of a second schema type.
#[derive(Serialize)]
struct Booked {
    carrier: &'static str,
}

impl gotoes::Payload for Booked {
    const SCHEMA_TYPE: &'static str = "delivery_booked_v1";
}

fn seq(value: i64) -> Seq {
    Seq::try_from(value).unwrap()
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
async fn given_from_now_then_the_stream_starts_after_the_newest_event_its_filters_match() {
    let spy = Spy::started();
    three_quotes(&spy).await;
    spy.quote("owner-b", "east").await;

    let query = format!(r#"{{{OWNER_A}, "options": {{"from_now": true}}}}"#);
    let mut opened = stream(&router(&spy, StreamSettings::default()), &query, None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 3\n\n"));
    let queries = spy.queries();
    assert_eq!(queries.len(), 2);
    assert_eq!(queries[0].start, Start::LatestN(NonZeroU32::MIN));
    assert!(matches!(queries[0].delivery, Delivery::Historical(_)));
    assert_eq!(queries[1].start, Start::Now);
    assert_eq!(queries[1].delivery, Delivery::Live);
    let filters = spy.filters();
    assert_eq!(filters[0], filters[1]);
    assert_eq!(filters[0].len(), 1);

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
async fn given_latest_n_then_the_stream_starts_below_the_first_of_them() {
    let spy = Spy::started();
    three_quotes(&spy).await;
    spy.quote("owner-a", "south").await;

    let latest_two = format!(r#"{{{OWNER_A}, "options": {{"latest_n": 2}}}}"#);
    assert_eq!(start_frame(&spy, &latest_two).await, "id: 2\n\n");
    let latest_ten = format!(r#"{{{OWNER_A}, "options": {{"latest_n": 10}}}}"#);
    assert_eq!(start_frame(&spy, &latest_ten).await, "id: 1\n\n");
    let queries = spy.queries();
    assert_eq!(queries.len(), 6);
    assert_eq!(
        queries[1].start,
        Start::LatestN(NonZeroU32::new(2).unwrap())
    );
    assert!(matches!(queries[1].delivery, Delivery::Historical(_)));
    assert_eq!(
        queries[2].start,
        Start::LatestN(NonZeroU32::new(2).unwrap())
    );
    assert_eq!(queries[2].delivery, Delivery::Live);
}

#[tokio::test]
async fn given_a_start_time_then_the_stream_starts_below_the_first_event_selected() {
    let spy = Spy::started();
    three_quotes(&spy).await;

    let past = format!(r#"{{{OWNER_A}, "options": {{"from_time": "2020-01-01T00:00:00Z"}}}}"#);
    assert_eq!(start_frame(&spy, &past).await, "id: 1\n\n");
    let interval = format!(r#"{{{OWNER_A}, "options": {{"from_interval_ms": 3600000}}}}"#);
    assert_eq!(start_frame(&spy, &interval).await, "id: 1\n\n");
}

#[tokio::test]
async fn given_a_start_that_selects_nothing_then_the_stream_starts_after_the_newest_match() {
    let spy = Spy::started();
    three_quotes(&spy).await;
    spy.quote("owner-b", "east").await;

    let future = format!(r#"{{{OWNER_A}, "options": {{"from_time": "2999-01-01T00:00:00Z"}}}}"#);
    assert_eq!(start_frame(&spy, &future).await, "id: 3\n\n");
}

#[tokio::test]
async fn given_from_latest_schema_type_then_the_stream_starts_below_its_newest_event() {
    let spy = Spy::started();
    spy.quote("owner-a", "acme").await;
    let booked = EventParams::new("delivery", "delivery-1", Booked { carrier: "acme" });
    spy.store.add_event(booked).await.unwrap();
    spy.quote("owner-a", "north").await;
    let booked = EventParams::new("delivery", "delivery-1", Booked { carrier: "north" });
    spy.store.add_event(booked).await.unwrap();

    let query = r#"{"options": {"from_latest_schema_type": "quote_received_v1"}}"#;
    let mut opened = stream(&router(&spy, StreamSettings::default()), query, None).await;

    assert_eq!(opened.frame().await.as_deref(), Some("id: 2\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 3\n"));
    let start = Start::LatestOfSchemaType("quote_received_v1".to_owned());
    assert_eq!(spy.queries()[1].start, start);
    assert_eq!(spy.queries()[2].start, start);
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

#[tokio::test]
async fn given_a_read_for_the_start_that_fails_then_the_error_is_the_response() {
    let queries = [
        r#"{"options": {"from_now": true}}"#,
        r#"{"options": {"from_time": "2999-01-01T00:00:00Z"}}"#,
        r#"{"options": {"latest_n": 2}}"#,
    ];
    for query in queries {
        // The scripted store gives its items to the first query, the
        // read of the newest event; the second read finds nothing.
        let router = scripted(vec![refused(StoreErrorKind::StoreClosed)]);
        let opened = stream(&router, query, None).await;

        assert_eq!(opened.status, ErrorKind::StoreClosed.status(), "{query}");
        assert_eq!(opened.headers["content-type"], "application/json");
        let body = opened.error_body().await;
        assert_eq!(body["error"]["kind"], "store_closed", "{body}");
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
    assert_eq!(spy.queries()[0].to_seq, None);
}
