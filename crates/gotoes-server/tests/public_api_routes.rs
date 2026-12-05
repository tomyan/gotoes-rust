//! Uses the server of slices B1 and B3 only through the crate's public
//! items: a router over a memory store, answering an append, with stream
//! settings of its own.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use gotoes_memorystore::MemoryStore;
use gotoes_server::{NonZeroDuration, RequestLimits, Server, StreamSettings};
use http::{Request, StatusCode};
use tower::ServiceExt;

/// A store in memory answers at once; this is far below the 5 s at which
/// nextest reports a test as slow.
const DEADLINE: Duration = Duration::from_secs(2);

#[tokio::test]
async fn given_only_public_items_then_a_router_over_a_store_answers_an_append() {
    let limits = RequestLimits::default().with_max_batch_events(NonZeroUsize::new(5).expect("5"));
    let heartbeat = NonZeroDuration::new(Duration::from_millis(250)).expect("250 ms");
    let settings = StreamSettings::default().with_heartbeat(heartbeat);
    let server = Server::new(Arc::new(MemoryStore::new()))
        .with_stream_settings(settings.clone())
        .with_limits(limits);
    assert_eq!(server.limits(), limits);
    assert_eq!(server.clone().limits(), limits);
    let kept: &StreamSettings = server.stream_settings();
    assert_eq!(kept, &settings);
    let server = server.with_stream_settings(StreamSettings::default());
    assert_eq!(server.stream_settings(), &StreamSettings::default());
    assert_eq!(server.limits(), limits);
    assert_eq!(
        Server::new(Arc::new(MemoryStore::new())).stream_settings(),
        &StreamSettings::default()
    );
    let written = format!("{server:?}");
    assert!(written.contains("max_batch_events"), "{written}");
    assert!(written.contains("stream_settings"), "{written}");
    assert!(written.contains("heartbeat"), "{written}");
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
