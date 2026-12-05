//! Uses the server of slice B1 only through the crate's public items: a
//! router over a memory store, answering an append.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use gotoes_memorystore::MemoryStore;
use gotoes_server::{RequestLimits, Server};
use http::{Request, StatusCode};
use tower::ServiceExt;

/// A store in memory answers at once; this is far below the 5 s at which
/// nextest reports a test as slow.
const DEADLINE: Duration = Duration::from_secs(2);

#[tokio::test]
async fn given_only_public_items_then_a_router_over_a_store_answers_an_append() {
    let limits = RequestLimits::default().with_max_batch_events(NonZeroUsize::new(5).expect("5"));
    let server = Server::new(Arc::new(MemoryStore::new())).with_limits(limits);
    assert_eq!(server.limits(), limits);
    assert_eq!(server.clone().limits(), limits);
    assert!(format!("{server:?}").contains("max_batch_events"));
    let router = server.into_router();
    let body = r#"{"aggregate_type": "delivery", "aggregate_id": "delivery-1",
        "schema_type": "quote_received_v1", "data": {"carrier": "acme"}}"#;
    let request = Request::post("/v1/events")
        .body(Body::from(body))
        .expect("a request");
    let response = tokio::time::timeout(DEADLINE, router.oneshot(request))
        .await
        .expect("within the deadline")
        .expect("an answer");
    assert_eq!(response.status(), StatusCode::OK);
}
