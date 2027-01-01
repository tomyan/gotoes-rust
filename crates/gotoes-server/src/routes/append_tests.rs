//! `POST /v1/events` (`PROTOCOL.md` section 4) over a `MemoryStore`. Go has
//! no server of this protocol at d9c89c7; the store behaviour the route
//! exposes is ported from `memorystore/store_test.go`
//! (`TestMemoryStore_BasicOperations`, `TestMemoryStore_Idempotency`) and
//! `memorystore/batch_test.go`, as each test names.

use std::num::NonZeroUsize;

use gotoes::EventStore;
use http::{Method, StatusCode};

use super::support_tests::{post, quote, send, seq, serve, serve_with};
use crate::RequestLimits;

// Go: TestMemoryStore_BasicOperations (the append and its sequence).
#[tokio::test]
async fn given_an_event_when_appended_then_the_answer_is_its_sequence_and_the_store_holds_it() {
    let (store, router) = serve();

    let answer = post(&router, "/v1/events", quote("quote-1", "12.50")).await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.content_type.as_deref(), Some("application/json"));
    assert_eq!(answer.json(), serde_json::json!({"seq": 1}));
    let stored = store.event_by_seq(seq(1)).await.unwrap();
    assert_eq!(stored.metadata.id, "quote-1");
    assert_eq!(stored.metadata.schema_type, "quote_received_v1");
    assert_eq!(stored.metadata.aggregate_type, "delivery");
    assert_eq!(stored.metadata.aggregate_id, "delivery-1");
    assert_eq!(stored.metadata.namespace, "default");
    assert_eq!(stored.metadata.owner, "default");
    assert_eq!(stored.metadata.origin, gotoes::Origin::default());
    let data: serde_json::Value = serde_json::from_str(stored.data.get()).unwrap();
    assert_eq!(
        data,
        serde_json::json!({"carrier": "acme", "price": "12.50"})
    );
    let second = post(&router, "/v1/events", quote("quote-2", "13.00")).await;
    assert_eq!(second.json(), serde_json::json!({"seq": 2}));
}

#[tokio::test]
async fn given_the_optional_fields_when_appended_then_the_store_holds_each() {
    let (store, router) = serve();
    // The store runs on the system clock and hides an expired event, so the
    // expiry must stay in the future: 2027-01-01 expired at midnight UTC on
    // that day and failed this test in every run.
    let body = r#"{"owner": "carrier:acme", "namespace": "quotes", "aggregate_type": "delivery",
        "aggregate_id": "delivery-1", "schema_type": "quote_received_v1", "data": [1, 2],
        "erasure": {"expires_at": "2099-01-01T01:00:00+01:00"}}"#;

    let answer = post(&router, "/v1/events", body).await;

    assert_eq!(answer.json(), serde_json::json!({"seq": 1}));
    let stored = store.event_by_seq(seq(1)).await.unwrap();
    assert_eq!(stored.metadata.owner, "carrier:acme");
    assert_eq!(stored.metadata.namespace, "quotes");
    assert_eq!(
        stored.metadata.id.len(),
        26,
        "a ULID: {}",
        stored.metadata.id
    );
    let expires = stored
        .metadata
        .erasure
        .and_then(|erasure| erasure.expires_at);
    assert_eq!(expires, Some(time::macros::datetime!(2099-01-01 00:00 UTC)));
}

// Go: TestMemoryStore_Idempotency, with the protocol's answer (S4): an
// identical retry is 409 `event_already_exists` with the stored sequence
// and no `position`.
#[tokio::test]
async fn given_an_identical_retry_then_it_is_event_already_exists_with_the_stored_sequence() {
    let (_, router) = serve();
    post(&router, "/v1/events", quote("quote-0", "9.00")).await;
    post(&router, "/v1/events", quote("quote-1", "12.50")).await;

    let answer = post(&router, "/v1/events", quote("quote-1", "12.50")).await;

    let error = answer.error("event_already_exists", StatusCode::CONFLICT);
    assert_eq!(error["sequence"], 2);
    assert!(error.get("position").is_none(), "{error}");
}

// Go: the conflict of `TestMemoryAddEventBatch_GivenAConflictingStoredDuplicate_*`
// for one event: the reason is Go's `payload differs`.
#[tokio::test]
async fn given_a_retry_with_other_content_then_it_is_idempotency_conflict_with_the_reason() {
    let (_, router) = serve();
    post(&router, "/v1/events", quote("quote-1", "12.50")).await;

    let answer = post(&router, "/v1/events", quote("quote-1", "99.00")).await;

    let error = answer.error("idempotency_conflict", StatusCode::CONFLICT);
    assert_eq!(error["sequence"], 1);
    assert_eq!(error["reason"], "payload differs");
    assert!(error.get("position").is_none(), "{error}");
    let other_type = quote("quote-1", "12.50").replace("quote_received_v1", "quote_withdrawn_v1");
    let answer = post(&router, "/v1/events", other_type).await;
    let error = answer.error("idempotency_conflict", StatusCode::CONFLICT);
    assert_eq!(error["reason"], "schema type differs");
}

// Go: TestReservedKeyContract (`internal/testutil/reserved_key_contract.go`):
// both reserved keys, refused with the store's text naming the key.
#[tokio::test]
async fn given_a_reserved_key_then_it_is_reserved_key_naming_it_and_nothing_is_stored() {
    let (store, router) = serve();
    for aggregate_type in ["system", "watermark"] {
        let body = format!(
            r#"{{"namespace": "system", "aggregate_type": "{aggregate_type}", "aggregate_id": "w",
                "schema_type": "quote_received_v1", "data": {{}}}}"#
        );

        let answer = post(&router, "/v1/events", body).await;

        let error = answer.error("reserved_key", StatusCode::BAD_REQUEST);
        let message = error["message"].as_str().unwrap();
        let key = format!(r#"namespace "system", aggregate type "{aggregate_type}" is reserved"#);
        assert!(message.contains(&key), "{message}");
    }
    assert!(store.event_by_seq(seq(1)).await.is_err());
}

#[tokio::test]
async fn given_a_body_the_section_refuses_then_it_is_invalid_request_naming_the_field() {
    let (_, router) = serve();
    let cases = [
        (
            r#"{"aggregate_id": "d", "schema_type": "q", "data": {}}"#,
            "aggregate_type",
        ),
        (
            r#"{"aggregate_type": "d", "aggregate_id": "d", "schema_type": "q", "data": null}"#,
            "data",
        ),
        (
            r#"{"aggregate_type": "d", "aggregate_id": "d", "schema_type": "q", "data": {}, "origin": {}}"#,
            "origin",
        ),
        ("not json", ""),
    ];
    for (body, field) in cases {
        let answer = post(&router, "/v1/events", body).await;
        let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
        let message = error["message"].as_str().unwrap();
        assert!(message.contains(field), "{body}: {message}");
    }
}

#[tokio::test]
async fn given_an_expiry_with_no_utc_form_then_it_is_invalid_request() {
    let (_, router) = serve();
    let body = r#"{"aggregate_type": "d", "aggregate_id": "d", "schema_type": "q", "data": {},
        "erasure": {"expires_at": "9999-12-31T23:30:00-01:00"}}"#;

    let answer = post(&router, "/v1/events", body).await;

    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("erasure.expires_at"),
        "{error}"
    );
}

#[tokio::test]
async fn given_a_body_longer_than_the_limit_then_it_is_body_too_large() {
    let body = quote("quote-1", "12.50");
    let limit = NonZeroUsize::new(body.len() - 1).unwrap();
    let (store, router) = serve_with(RequestLimits::default().with_max_body_bytes(limit));

    let answer = post(&router, "/v1/events", body.clone()).await;

    let error = answer.error("body_too_large", StatusCode::PAYLOAD_TOO_LARGE);
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains(&limit.to_string()),
        "{error}"
    );
    assert!(store.event_by_seq(seq(1)).await.is_err());
    let (_, exact) = serve_with(
        RequestLimits::default().with_max_body_bytes(NonZeroUsize::new(body.len()).unwrap()),
    );
    assert_eq!(
        post(&exact, "/v1/events", body).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn given_an_unknown_path_or_another_method_then_it_is_not_found() {
    let (_, router) = serve();
    for (method, path) in [
        (Method::POST, "/v1/event"),
        (Method::GET, "/v1/events"),
        (Method::PUT, "/v1/events/batch"),
        (Method::GET, "/v1/events/query"),
        (Method::POST, "/"),
    ] {
        let answer = send(&router, method.clone(), path, "{}").await;
        let error = answer.error("not_found", StatusCode::NOT_FOUND);
        assert!(error["message"].is_string(), "{method} {path}");
    }
}

/// A request body that breaks after its first bytes, as a dropped
/// connection does.
struct Broken(bool);

impl futures_core::Stream for Broken {
    type Item = Result<bytes::Bytes, std::io::Error>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        let this = self.get_mut();
        let item = if this.0 {
            Err(std::io::Error::other("connection reset by the carrier"))
        } else {
            this.0 = true;
            Ok(bytes::Bytes::from_static(b"{\"aggregate_type\""))
        };
        std::task::Poll::Ready(Some(item))
    }
}

#[tokio::test]
async fn given_a_body_that_breaks_then_it_is_invalid_request_not_body_too_large() {
    let (_, router) = serve();

    let answer = post(
        &router,
        "/v1/events",
        axum::body::Body::from_stream(Broken(false)),
    )
    .await;

    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    let message = error["message"].as_str().unwrap();
    assert!(
        message.starts_with("the request body could not be read: "),
        "{message}"
    );
}
