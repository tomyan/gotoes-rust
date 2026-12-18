//! The query option `limit` (founder decision 87) through the query and
//! stream routes: passed to the store, kept by a resume with
//! `Last-Event-ID`, ended with `{"done":true}` or `gotoes.stream_end`, and,
//! on an authorised server with a filter/map, counted after it. Go has no
//! such option, so no Go test is ported here.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use gotoes::{Delivery, Start};
use http::{Method, StatusCode};
use serde_json::{Value, json};

use super::authorised_support_tests::{
    FeedOrigin, OwnMapped, OwnScope, Redacting, authorised_router, send_as,
};
use super::stream::support_tests::{Spy, Spying, router, stream, stream_as};
use super::support_tests::{Answer, post, seq};
use crate::StreamSettings;

fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a test's count is 1 or more")
}

/// A started spy holding four quotes of `north`: sequences 1 to 4.
async fn four() -> Arc<Spy> {
    let store = Spy::started();
    for carrier in ["one", "two", "three", "four"] {
        store.quote("north", carrier).await;
    }
    store
}

/// The sequences of a query's event lines, and its last line.
fn read(answer: &Answer) -> (Vec<i64>, Value) {
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    let lines: Vec<Value> = answer
        .text()
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON line"))
        .collect();
    let seqs = lines
        .iter()
        .filter_map(|line| line["event"]["metadata"]["seq"].as_i64())
        .collect();
    (seqs, lines.last().cloned().unwrap_or(Value::Null))
}

/// The router over `store` with north's own events, the second left out
/// by the filter/map.
fn dropping_the_second(store: &Arc<Spy>) -> axum::Router {
    let filter_map = Redacting {
        drop: Some(2),
        fail: None,
    };
    let resolved = Arc::new(AtomicUsize::new(0));
    authorised_router(
        store,
        OwnMapped {
            filter_map,
            resolved,
        },
        OwnScope,
        FeedOrigin,
    )
}

#[tokio::test]
async fn given_a_limit_when_queried_then_the_store_is_asked_for_it_and_the_response_ends_with_done()
{
    let store = four().await;
    let router = router(&store, StreamSettings::default());
    let answer = post(&router, "/v1/events/query", r#"{"options": {"limit": 2}}"#).await;
    assert_eq!(read(&answer), (vec![1, 2], json!({"done": true})));
    let asked = store.queries();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].limit, Some(count(2)));
    assert!(matches!(asked[0].delivery, Delivery::Historical(_)));
}

#[tokio::test]
async fn given_a_limit_out_of_range_when_queried_then_it_is_invalid_query_options() {
    let store = four().await;
    let router = router(&store, StreamSettings::default());
    for (limit, message) in [
        ("0", "the query option limit must be 1 or above; it is 0"),
        (
            "4294967296",
            "the query option limit must be at most 4294967295; it is 4294967296",
        ),
    ] {
        let body = format!(r#"{{"options": {{"limit": {limit}}}}}"#);
        let answer = post(&router, "/v1/events/query", body).await;
        let error = answer.error("invalid_query_options", StatusCode::BAD_REQUEST);
        assert_eq!(error["message"], message);
    }
    assert!(store.queries().is_empty(), "the store is not asked");
}

#[tokio::test]
async fn given_a_limit_when_streamed_then_the_stream_ends_with_stream_end_after_that_many() {
    let store = four().await;
    let router = router(&store, StreamSettings::default());
    let mut opened = stream(&router, r#"{"options": {"limit": 2}}"#, None).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    for expected in ["id: 1\n", "id: 2\n"] {
        let frame = opened.frame_past_heartbeats().await.expect("an event");
        assert!(frame.starts_with(expected), "{frame}");
    }
    let end = opened.frame_past_heartbeats().await.expect("the end");
    assert!(end.starts_with("event: gotoes.stream_end\n"), "{end}");
    assert_eq!(opened.frame().await, None);
    assert_eq!(store.queries()[0].limit, Some(count(2)));
    assert_eq!(store.queries()[0].delivery, Delivery::Live);
}

#[tokio::test]
async fn given_a_limit_when_resumed_with_last_event_id_then_the_limit_is_kept_as_sent() {
    let store = four().await;
    let router = router(&store, StreamSettings::default());
    let query = r#"{"options": {"latest_n": 3, "limit": 2}}"#;
    let mut opened = stream(&router, query, Some("1")).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 1\n\n"));
    for expected in ["id: 2\n", "id: 3\n"] {
        let frame = opened.frame_past_heartbeats().await.expect("an event");
        assert!(frame.starts_with(expected), "{frame}");
    }
    let end = opened.frame_past_heartbeats().await.expect("the end");
    assert!(end.starts_with("event: gotoes.stream_end\n"), "{end}");
    let asked = &store.queries()[0];
    assert_eq!(asked.start, Start::AfterSeq(seq(1)));
    assert_eq!(asked.limit, Some(count(2)));
}

#[tokio::test]
async fn given_a_filter_map_when_queried_with_a_limit_then_it_counts_the_events_sent() {
    let store = four().await;
    let router = dropping_the_second(&store);
    let body = r#"{"options": {"limit": 2}}"#;
    let answer = send_as(
        &router,
        Method::POST,
        "/v1/events/query",
        Some("north"),
        body,
    )
    .await;
    assert_eq!(read(&answer), (vec![1, 3], json!({"done": true})));
    assert_eq!(
        store.queries()[0].limit,
        None,
        "the store is asked with none"
    );
}

#[tokio::test]
async fn given_a_filter_map_when_streamed_with_a_limit_then_it_counts_the_events_sent() {
    let store = four().await;
    let router = dropping_the_second(&store);
    let query = r#"{"options": {"limit": 2}}"#;
    let mut opened = stream_as(&router, query, None, Some("north")).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    for expected in ["id: 1\n", "id: 3\n"] {
        let frame = opened.frame_past_heartbeats().await.expect("an event");
        assert!(frame.starts_with(expected), "{frame}");
    }
    let end = opened.frame_past_heartbeats().await.expect("the end");
    assert!(end.starts_with("event: gotoes.stream_end\n"), "{end}");
    assert_eq!(
        store.queries()[0].limit,
        None,
        "the store is asked with none"
    );
}

// The limit's last visible event is the last stored: the stream ends with
// no further append (adversary, slice Q1, survivor S2).
#[tokio::test]
async fn given_a_filter_map_when_the_limits_last_event_is_the_last_stored_then_the_stream_ends() {
    let store = Spy::started();
    for carrier in ["one", "two", "three"] {
        store.quote("north", carrier).await;
    }
    let router = dropping_the_second(&store);
    let query = r#"{"options": {"limit": 2}}"#;
    let mut opened = stream_as(&router, query, None, Some("north")).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    for expected in ["id: 1\n", "id: 3\n"] {
        let frame = opened.frame_past_heartbeats().await.expect("an event");
        assert!(frame.starts_with(expected), "{frame}");
    }
    let end = opened.frame_past_heartbeats().await.expect("the end");
    assert!(end.starts_with("event: gotoes.stream_end\n"), "{end}");
}
