//! The payloads of Go's tests of every store: Go's `TestEvent` and the
//! `RawEventPayload` data of each test, as JSON under the test's schema
//! type.

use gotoes::{EventParams, Payload};
use serde::Serialize;
use serde_json::Value;

/// Go's `TestEvent` and the `RawEventPayload` data of each test, as JSON
/// under the test's schema type.
#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct TestEvent(pub(super) Value);

impl Payload for TestEvent {
    const SCHEMA_TYPE: &'static str = "test_event_v1";
}

#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct OrderCreated(pub(super) Value);

impl Payload for OrderCreated {
    const SCHEMA_TYPE: &'static str = "order_created_v1";
}

#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct CustomerCreated(pub(super) Value);

impl Payload for CustomerCreated {
    const SCHEMA_TYPE: &'static str = "customer_created_v1";
}

#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct ExampleEvent(pub(super) Value);

impl Payload for ExampleEvent {
    const SCHEMA_TYPE: &'static str = "example_event_v1";
}

pub(super) fn test_event(
    id: &str,
    namespace: &str,
    aggregate_id: &str,
    data: Value,
) -> EventParams<TestEvent> {
    EventParams::new("test", aggregate_id, TestEvent(data))
        .with_id(id)
        .with_namespace(namespace)
}
