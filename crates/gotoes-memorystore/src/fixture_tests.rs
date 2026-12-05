//! Payloads and helpers the crate's tests share: quotes from carriers for
//! a delivery, as the Go repository's examples use.

use std::sync::Arc;

use gotoes::{Event, EventParams, EventSeqRef, Payload, QueryOptions, Seq};
use serde::Serialize;

use crate::MemoryStore;

/// A carrier's quote.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct QuoteReceived {
    pub(crate) carrier: String,
    pub(crate) price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A carrier's revised quote: the same fields under another schema type.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct QuoteRevised {
    pub(crate) carrier: String,
    pub(crate) price: String,
}

impl Payload for QuoteRevised {
    const SCHEMA_TYPE: &'static str = "quote_revised_v1";
}

/// A step of a delivery, which may name the event it accepts by its
/// position in the batch.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct DeliveryStep {
    pub(crate) note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) accepts: Option<EventSeqRef>,
}

impl Payload for DeliveryStep {
    const SCHEMA_TYPE: &'static str = "delivery_step_v1";
}

/// A quote from `carrier` at `price`.
pub(crate) fn quote_received(carrier: &str, price: &str) -> QuoteReceived {
    QuoteReceived {
        carrier: carrier.to_owned(),
        price: price.to_owned(),
    }
}

/// A quote from `carrier` with the ID `id`, for delivery `delivery-1` in
/// the namespace `quotes`.
pub(crate) fn quote(id: &str, carrier: &str) -> EventParams<QuoteReceived> {
    EventParams::new("delivery", "delivery-1", quote_received(carrier, "12.50"))
        .with_namespace("quotes")
        .with_id(id)
}

/// A step with `note`, accepting no event.
pub(crate) fn step(note: &str) -> DeliveryStep {
    DeliveryStep {
        note: note.to_owned(),
        accepts: None,
    }
}

/// A step with `note`, accepting the event at `position` of its batch.
pub(crate) fn accepting(note: &str, position: usize) -> DeliveryStep {
    DeliveryStep {
        note: note.to_owned(),
        accepts: Some(EventSeqRef::new(position)),
    }
}

/// The sequence `value`.
pub(crate) fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

/// Every event a historical read from the beginning returns. Go:
/// `collectMemoryEvents`.
pub(crate) fn all_events(store: &MemoryStore) -> Vec<Event> {
    store
        .query_events(&[], &QueryOptions::default())
        .expect("a historical read")
}

/// The IDs of `events`, in order.
pub(crate) fn ids(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .map(|event| event.metadata.id.clone())
        .collect()
}

/// The IDs of every event the store holds, expired or not, in sequence
/// order. Go: `StoredIDs` (`export_test.go`).
pub(crate) fn stored_ids(store: &MemoryStore) -> Vec<String> {
    ids(&store.read().events)
}

/// The number of keys in the store's idempotency index.
pub(crate) fn stored_keys(store: &MemoryStore) -> usize {
    store.read().keys.len()
}

/// A store whose every marker is `marker`. Go: `NewWithSeqRefMarkers`
/// with a fixed source.
pub(crate) fn store_with_marker(marker: i64) -> MemoryStore {
    MemoryStore::with_marker_source(Arc::new(move || Ok(marker)))
}
