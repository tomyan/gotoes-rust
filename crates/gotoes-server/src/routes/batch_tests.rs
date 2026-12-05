//! `POST /v1/events/batch` (`PROTOCOL.md` section 5) over a `MemoryStore`.
//! The store behaviour the route exposes is ported from
//! `memorystore/batch_test.go` at d9c89c7, as each test names.

use std::num::NonZeroUsize;

use gotoes::{EventStore, Seq};
use http::StatusCode;
use serde_json::json;

use super::support_tests::{post, serve, serve_with};
use crate::RequestLimits;

const MARKER: i64 = 1_000_000_000_000_000;

fn seq(value: i64) -> Seq {
    Seq::try_from(value).unwrap()
}

fn event(id: &str, data: &str) -> String {
    format!(
        r#"{{"id": "{id}", "aggregate_type": "delivery", "aggregate_id": "delivery-1",
            "schema_type": "quote_received_v1", "data": {data}}}"#
    )
}

fn batch(events: &[String]) -> String {
    format!(r#"{{"events": [{}]}}"#, events.join(","))
}

// Go: TestAddEventBatch_GivenAnEmptyBatch_WhenAppended_ThenReturnsNoSequences.
#[tokio::test]
async fn given_an_empty_batch_then_the_answer_has_no_sequences() {
    let (_, router) = serve();
    let answer = post(&router, "/v1/events/batch", r#"{"events": []}"#).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.json(), json!({"seqs": []}));
}

#[tokio::test]
async fn given_events_when_appended_then_the_answer_has_their_sequences_in_order() {
    let (store, router) = serve();
    post(&router, "/v1/events", event("before", "{}")).await;

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("a", "1"), event("b", "2"), event("c", "3")]),
    )
    .await;

    assert_eq!(answer.json(), json!({"seqs": [2, 3, 4]}));
    assert_eq!(store.event_by_seq(seq(3)).await.unwrap().metadata.id, "b");
}

// Go: TestAddEventBatch_GivenAReferenceToAnEarlierEvent_WhenAppended_ThenResolvesItsSequence.
#[tokio::test]
async fn given_a_reference_to_an_earlier_event_then_the_stored_data_holds_its_sequence() {
    let (store, router) = serve();
    post(&router, "/v1/events", event("before", "{}")).await;
    let accepted = format!(
        r#"{{"id": "accepted", "aggregate_type": "delivery", "aggregate_id": "delivery-1",
            "schema_type": "quote_accepted_v1", "data": {{"quote": {MARKER}, "note": "{}"}},
            "seq_refs": [{{"marker": {MARKER}, "batch_index": 0}}, {{"marker": {}, "batch_index": 0}}]}}"#,
        MARKER + 1,
        MARKER + 1
    );

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("quote", "{}"), accepted]),
    )
    .await;

    assert_eq!(answer.json(), json!({"seqs": [2, 3]}), "{}", answer.text());
    let stored = store.event_by_seq(seq(3)).await.unwrap();
    let data: serde_json::Value = serde_json::from_str(stored.data.get()).unwrap();
    assert_eq!(data, json!({"quote": 2, "note": "2"}));
}

#[tokio::test]
async fn given_a_reference_the_structural_rules_refuse_then_it_is_invalid_seq_ref_at_its_position()
{
    let (store, router) = serve();
    let later = format!(
        r#"{{"aggregate_type": "d", "aggregate_id": "d", "schema_type": "q",
            "data": {{"q": {MARKER}}}, "seq_refs": [{{"marker": {MARKER}, "batch_index": 1}}]}}"#
    );

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("a", "{}"), later]),
    )
    .await;

    let error = answer.error("invalid_seq_ref", StatusCode::BAD_REQUEST);
    assert_eq!(error["position"], 1);
    assert!(store.event_by_seq(seq(1)).await.is_err());
}

#[tokio::test]
async fn given_a_marker_the_data_does_not_hold_then_it_is_invalid_seq_ref_at_its_position() {
    let (store, router) = serve();
    let missing = format!(
        r#"{{"aggregate_type": "d", "aggregate_id": "d", "schema_type": "q",
            "data": {{"q": 12}}, "seq_refs": [{{"marker": {MARKER}, "batch_index": 1}}]}}"#
    );

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("a", "{}"), event("b", "{}"), missing]),
    )
    .await;

    let error = answer.error("invalid_seq_ref", StatusCode::BAD_REQUEST);
    assert_eq!(error["position"], 2);
    assert!(store.event_by_seq(seq(1)).await.is_err());
}

// Go: TestAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenLeavesEventsAndSequenceUnchanged.
#[tokio::test]
async fn given_a_later_event_the_store_refuses_then_nothing_is_stored_and_the_next_sequence_is_unchanged()
 {
    let (store, router) = serve();
    let reserved = r#"{"namespace": "system", "aggregate_type": "watermark", "aggregate_id": "w",
        "schema_type": "q", "data": {}}"#;

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("a", "{}"), reserved.to_owned()]),
    )
    .await;

    answer.error("reserved_key", StatusCode::BAD_REQUEST);
    assert!(store.event_by_seq(seq(1)).await.is_err());
    let next = post(&router, "/v1/events", event("next", "{}")).await;
    assert_eq!(next.json(), json!({"seq": 1}));
}

// Go: TestAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_WhenAppended_ThenWritesNothing.
#[tokio::test]
async fn given_a_key_repeated_with_other_content_inside_the_batch_then_it_is_a_conflict_at_sequence_0()
 {
    let (store, router) = serve();

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("dup", "1"), event("dup", "2")]),
    )
    .await;

    let error = answer.error("idempotency_conflict", StatusCode::CONFLICT);
    assert_eq!(error["sequence"], 0);
    assert_eq!(error["reason"], "payload differs");
    assert!(store.event_by_seq(seq(1)).await.is_err());
}

// Go: TestAddEventBatch_GivenAConflictingIDAlreadyInTheStore_WhenAppended_ThenWritesNothing.
#[tokio::test]
async fn given_a_key_stored_with_other_content_then_it_is_a_conflict_with_the_stored_sequence() {
    let (store, router) = serve();
    post(&router, "/v1/events", event("existing", "1")).await;

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("new", "1"), event("existing", "2")]),
    )
    .await;

    let error = answer.error("idempotency_conflict", StatusCode::CONFLICT);
    assert_eq!(error["sequence"], 1);
    assert!(store.event_by_seq(seq(2)).await.is_err());
    let after = post(&router, "/v1/events", event("after", "1")).await;
    assert_eq!(after.json(), json!({"seq": 2}));
}

#[tokio::test]
async fn given_an_identical_event_stored_then_it_is_event_already_exists_with_its_sequence() {
    let (_, router) = serve();
    post(&router, "/v1/events", event("existing", "1")).await;

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("existing", "1")]),
    )
    .await;

    let error = answer.error("event_already_exists", StatusCode::CONFLICT);
    assert_eq!(error["sequence"], 1);
}

#[tokio::test]
async fn given_more_events_than_the_limit_then_it_is_invalid_request_and_the_limit_itself_is_accepted()
 {
    let limits = RequestLimits::default().with_max_batch_events(NonZeroUsize::new(2).unwrap());
    let (store, router) = serve_with(limits);

    let answer = post(
        &router,
        "/v1/events/batch",
        batch(&[event("a", "1"), event("b", "2"), event("c", "3")]),
    )
    .await;

    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    assert!(
        error["message"].as_str().unwrap().contains("3 events"),
        "{error}"
    );
    assert!(store.event_by_seq(seq(1)).await.is_err());
    let two = post(
        &router,
        "/v1/events/batch",
        batch(&[event("a", "1"), event("b", "2")]),
    )
    .await;
    assert_eq!(two.json(), json!({"seqs": [1, 2]}));
}

#[tokio::test]
async fn given_a_malformed_batch_then_it_is_invalid_request_naming_the_field() {
    let (_, router) = serve();
    let answer = post(
        &router,
        "/v1/events/batch",
        r#"{"events": [{"aggregate_type": "d"}]}"#,
    )
    .await;
    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    assert!(
        error["message"].as_str().unwrap().contains("events[0]"),
        "{error}"
    );
}
