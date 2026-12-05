//! `GET /v1/events/{seq}` (`PROTOCOL.md` section 9), through the router:
//! over a memory store, and over a stand-in store for an event the memory
//! store cannot hold.

use std::sync::Arc;

use gotoes::EventStore;
use http::{Method, StatusCode};
use serde_json::{Value, json};

use super::read_support_tests::{Reading, Wait, reading_router};
use super::scripted_tests::stream_event;
use super::support_tests::{Answer, post, quote, send, seq, serve};
use crate::RequestLimits;

async fn get(router: &axum::Router, path: &str) -> Answer {
    send(router, Method::GET, path, "").await
}

/// A store holding three quotes for a delivery, and the router over it.
async fn three_quotes() -> (Arc<gotoes_memorystore::MemoryStore>, axum::Router) {
    let (store, router) = serve();
    for (id, price) in [("q1", "12.50"), ("q2", "11.00"), ("q3", "13.75")] {
        let answer = post(&router, "/v1/events", quote(id, price)).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    }
    (store, router)
}

// Go: memorystore/get_by_seq_test.go,
// TestGetEventBySeq_GivenAStoredEvent_WhenReadBySequence_ThenReturnsIt.
#[tokio::test]
async fn given_a_stored_event_then_it_is_the_event_object_the_store_holds() {
    let (store, router) = three_quotes().await;

    let answer = get(&router, "/v1/events/2").await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.content_type.as_deref(), Some("application/json"));
    let stored = store.event_by_seq(seq(2)).await.unwrap();
    assert_eq!(answer.json(), serde_json::to_value(&stored).unwrap());
    assert_eq!(answer.json()["metadata"]["id"], "q2");
    assert_eq!(answer.json()["data"]["price"], "11.00");
}

// Go: memorystore/get_by_seq_test.go,
// TestGetEventBySeq_GivenAMissingSequence_WhenRead_ThenReturnsTypedNotFound.
#[tokio::test]
async fn given_a_sequence_no_event_has_then_it_is_event_not_found_with_the_sequence() {
    let (_, router) = three_quotes().await;

    let answer = get(&router, "/v1/events/4").await;

    let error = answer.error("event_not_found", StatusCode::NOT_FOUND);
    assert_eq!(error["sequence"], 4);
    assert_eq!(error["message"], "event with sequence 4 not found");
}

// Go: memorystore/get_by_seq_test.go,
// TestGetEventBySeq_GivenAnExpiredEvent_WhenRead_ThenReturnsTypedNotFound.
#[tokio::test]
async fn given_an_expired_event_then_it_is_event_not_found() {
    let (_, router) = serve();
    let expired = r#"{"id": "q1", "aggregate_type": "delivery", "aggregate_id": "delivery-1",
        "schema_type": "quote_received_v1", "data": {"carrier": "acme"},
        "erasure": {"expires_at": "2001-01-01T00:00:00Z"}}"#;
    assert_eq!(
        post(&router, "/v1/events", expired).await.status,
        StatusCode::OK
    );

    let answer = get(&router, "/v1/events/1").await;

    let error = answer.error("event_not_found", StatusCode::NOT_FOUND);
    assert_eq!(error["sequence"], 1);
}

#[tokio::test]
async fn given_a_sequence_below_one_then_it_is_not_found_without_asking_the_store() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());
    for (path, sequence) in [
        ("/v1/events/0", 0),
        ("/v1/events/-3", -3),
        ("/v1/events/-9223372036854775808", i64::MIN),
    ] {
        let answer = get(&router, path).await;

        let error = answer.error("event_not_found", StatusCode::NOT_FOUND);
        assert_eq!(error["sequence"], sequence, "{path}");
        let text = format!("event with sequence {sequence} not found");
        assert_eq!(error["message"], text.as_str(), "{path}");
    }
    assert_eq!(store.asked(), Vec::<i64>::new());
}

#[tokio::test]
async fn given_a_sequence_written_as_go_reads_an_integer_then_the_store_is_asked_for_it() {
    let (_, router) = three_quotes().await;
    for (path, id) in [
        ("/v1/events/+1", "q1"),
        ("/v1/events/003", "q3"),
        ("/v1/events/%32", "q2"),
    ] {
        let answer = get(&router, path).await;

        assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.text());
        assert_eq!(answer.json()["metadata"]["id"], id, "{path}");
    }
}

#[tokio::test]
async fn given_a_segment_that_is_not_an_integer_then_it_is_invalid_request() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());
    for path in [
        "/v1/events/seven",
        "/v1/events/7.0",
        "/v1/events/1e0",
        "/v1/events/%207",
        "/v1/events/7%20",
        "/v1/events/0x7",
        "/v1/events/9223372036854775808",
        "/v1/events/-9223372036854775809",
        "/v1/events/%FF",
        "/v1/events/+-7",
        "/v1/events/-0",
        "/v1/events/-000",
    ] {
        let answer = get(&router, path).await;

        answer.error("invalid_request", StatusCode::BAD_REQUEST);
    }
    assert_eq!(store.asked(), Vec::<i64>::new());
}

#[tokio::test]
async fn given_the_largest_sequence_then_the_store_is_asked_for_it() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());

    let answer = get(&router, "/v1/events/9223372036854775807").await;

    answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(store.asked(), vec![i64::MAX]);
}

#[tokio::test]
async fn given_an_event_above_the_highest_sequence_then_it_is_internal() {
    let highest = gotoes_protocol::MAX_SEQUENCE;
    for (sequence, allowed) in [(highest, true), (highest + 1, false)] {
        let store = Arc::new(Reading {
            event: Some(stream_event(sequence).event),
            ..Reading::waiting(Wait::Done)
        });
        let router = reading_router(&store, RequestLimits::default());

        let answer = get(&router, &format!("/v1/events/{sequence}")).await;

        if allowed {
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
            assert_eq!(answer.json()["metadata"]["seq"], sequence);
        } else {
            let error = answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
            assert!(
                error["message"]
                    .as_str()
                    .unwrap()
                    .contains(&sequence.to_string())
            );
        }
        assert_eq!(store.asked(), vec![sequence]);
    }
}

#[tokio::test]
async fn given_a_store_error_then_it_is_answered_by_its_kind() {
    let store = Arc::new(Reading::waiting(Wait::Done));
    let router = reading_router(&store, RequestLimits::default());

    let answer = get(&router, "/v1/events/12").await;

    let error = answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(error["message"], "the quote store refused: None");
    assert_eq!(store.asked(), vec![12]);
}

#[tokio::test]
async fn given_another_method_then_it_is_not_found() {
    let (_, router) = three_quotes().await;
    for method in [Method::HEAD, Method::POST, Method::PUT, Method::DELETE] {
        let answer = send(&router, method.clone(), "/v1/events/1", "").await;

        if method == Method::HEAD {
            assert_eq!(answer.status, StatusCode::NOT_FOUND);
        } else {
            answer.error("not_found", StatusCode::NOT_FOUND);
        }
    }
}

#[tokio::test]
async fn given_the_paths_of_the_other_routes_then_they_are_not_read_as_a_sequence() {
    let (_, router) = three_quotes().await;
    for path in ["/v1/events/query", "/v1/events/batch"] {
        let answer = get(&router, path).await;

        answer.error("not_found", StatusCode::NOT_FOUND);
    }
    let answer = get(&router, "/v1/events/1/more").await;
    answer.error("not_found", StatusCode::NOT_FOUND);
    let body: Value = get(&router, "/v1/events/1").await.json();
    assert_eq!(body["metadata"]["seq"], json!(1));
}
