//! Idempotency: a retry of a stored event, and a key reused with other
//! content. Go: `memorystore/idempotency_conflict_test.go`.

use gotoes::{EventParams, IdempotencyConflictReason, Origin, Payload, StoreError};

use crate::fixture_tests::Blocking;
use crate::fixture_tests::{
    QuoteReceived, QuoteRevised, all_events, quote_received, seq, stored_keys,
};
use crate::{Error, SqliteStore};

/// Go's `idempotencyParams`: one event key for every payload.
fn keyed<P: Payload>(payload: P, origin: Origin) -> EventParams<P> {
    EventParams::new("case", "case-1", payload)
        .with_id("stable-event-id")
        .with_namespace("idempotency-tests")
        .with_origin(origin)
}

fn original() -> QuoteReceived {
    quote_received("acme", "12.50")
}

// Go: TestMemoryAppend_GivenAnIdenticalEventKeyAndContent_WhenRetried_ThenReturnsTheOriginalSequenceAndKeepsOneEvent
#[test]
fn given_an_identical_key_and_content_when_retried_then_it_already_exists_at_the_original_sequence()
{
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let params = || keyed(original(), Origin::new("user:1"));
    let first = store.add_event_now(params()).expect("appended");

    let retry = store.add_event_now(params()).expect_err("a retry");

    assert_eq!(
        retry,
        Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(Some(first)))
    );
    assert!(retry.is_event_already_exists());
    assert_eq!(retry.to_string(), "event already exists at sequence 1");
    let events = all_events(&store);
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].data.get(),
        r#"{"carrier":"acme","price":"12.50"}"#
    );
    assert_eq!(stored_keys(&store), 1);
}

// Go: TestMemoryAppend_GivenAnIdenticalEventKeyAndPayloadWithDifferentOrigin_WhenRetried_ThenKeepsTheOriginalOrigin
#[test]
fn given_an_identical_key_and_payload_with_another_origin_when_retried_then_the_original_origin_is_kept()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let first_origin = Origin::new("user:1").with_agent("device:1");
    let first = store
        .add_event_now(keyed(original(), first_origin.clone()))
        .expect("appended");

    let retry = store.add_event_now(keyed(
        original(),
        Origin::new("user:2").with_agent("device:2"),
    ));

    assert_eq!(
        retry,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            Some(first)
        )))
    );
    let events = all_events(&store);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].metadata.origin, first_origin);
}

// Go: TestMemoryAppend_GivenAnIdenticalEventKeyWithDifferentContent_WhenRetried_ThenReturnsAConflictAndKeepsTheOriginal,
// case "different payload"
#[test]
fn given_an_identical_key_with_another_payload_when_retried_then_it_conflicts_and_keeps_the_original()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let first = store
        .add_event_now(keyed(original(), Origin::default()))
        .expect("appended");

    let conflict = store
        .add_event_now(keyed(quote_received("acme", "99.00"), Origin::default()))
        .expect_err("a conflict");

    assert_eq!(
        conflict,
        Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(
            Some(first),
            IdempotencyConflictReason::PayloadDiffers
        ))
    );
    assert!(conflict.is_idempotency_conflict());
    assert_eq!(
        conflict.to_string(),
        "idempotency key conflicts with event at sequence 1: payload differs"
    );
    let events = all_events(&store);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].metadata.schema_type, "quote_received_v1");
    assert_eq!(
        events[0].data.get(),
        r#"{"carrier":"acme","price":"12.50"}"#
    );
}

// Go: TestMemoryAppend_GivenAnIdenticalEventKeyWithDifferentContent_WhenRetried_ThenReturnsAConflictAndKeepsTheOriginal,
// case "different schema type"
#[test]
fn given_an_identical_key_with_another_schema_type_when_retried_then_it_conflicts_and_keeps_the_original()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let first = store
        .add_event_now(keyed(original(), Origin::default()))
        .expect("appended");
    let revised = QuoteRevised {
        carrier: "acme".to_owned(),
        price: "12.50".to_owned(),
    };

    let conflict = store.add_event_now(keyed(revised, Origin::default()));

    assert_eq!(
        conflict,
        Err(Error::IdempotencyConflict(
            gotoes::IdempotencyConflict::new(
                Some(first),
                IdempotencyConflictReason::SchemaTypeDiffers
            )
        ))
    );
    let events = all_events(&store);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].metadata.schema_type, "quote_received_v1");
}

/// A payload whose JSON is the text given, byte for byte, so that two
/// equal values can be written with keys in another order or numbers
/// spelled another way.
#[derive(serde::Serialize)]
#[serde(transparent)]
struct Json(Box<serde_json::value::RawValue>);

impl Payload for Json {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

fn json(text: &str) -> Json {
    Json(serde_json::value::RawValue::from_string(text.to_owned()).expect("JSON"))
}

#[test]
fn given_the_same_payload_with_keys_reordered_and_a_number_spelled_otherwise_when_retried_then_it_already_exists()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let first = store
        .add_event_now(keyed(
            json(r#"{"carrier":"acme","price":12.5}"#),
            Origin::default(),
        ))
        .expect("appended");

    let retry = store.add_event_now(keyed(
        json(r#"{"price":1.250e1, "carrier":"acme"}"#),
        Origin::default(),
    ));

    assert_eq!(
        retry,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            Some(first)
        )))
    );
    assert_eq!(
        all_events(&store)[0].data.get(),
        r#"{"carrier":"acme","price":12.5}"#
    );
}

// Go: TestMemoryAddEventBatch_GivenAConflictingStoredDuplicate_WhenAppended_ThenWritesNothingFromTheBatch
#[test]
fn given_a_batch_holding_a_conflicting_stored_key_when_appended_then_nothing_from_the_batch_is_stored()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let first = store
        .add_event_now(keyed(original(), Origin::default()))
        .expect("appended");

    let conflict = store.add_batch_now([
        keyed(quote_received("swift", "11.00"), Origin::default()).with_id("new-event-id"),
        keyed(quote_received("acme", "99.00"), Origin::default()),
    ]);

    assert_eq!(
        conflict,
        Err(Error::IdempotencyConflict(
            gotoes::IdempotencyConflict::new(
                Some(first),
                IdempotencyConflictReason::PayloadDiffers
            )
        ))
    );
    let events = all_events(&store);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].metadata.id, "stable-event-id");
    assert_eq!(
        events[0].data.get(),
        r#"{"carrier":"acme","price":"12.50"}"#
    );
    assert_eq!(stored_keys(&store), 1);
    assert_eq!(
        store.add_event_now(keyed(original(), Origin::default()).with_id("next")),
        Ok(seq(2))
    );
}

#[test]
fn given_a_key_with_another_owner_namespace_aggregate_or_id_when_appended_then_it_is_a_new_event() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    store
        .add_event_now(keyed(original(), Origin::default()))
        .expect("appended");

    let others = [
        keyed(original(), Origin::default()).with_owner("team:other"),
        keyed(original(), Origin::default()).with_namespace("other"),
        keyed(original(), Origin::default()).with_id("other-id"),
        EventParams::new("other", "case-1", original())
            .with_id("stable-event-id")
            .with_namespace("idempotency-tests"),
        EventParams::new("case", "case-2", original())
            .with_id("stable-event-id")
            .with_namespace("idempotency-tests"),
    ];

    for (index, params) in others.into_iter().enumerate() {
        let expected = seq(i64::try_from(index).expect("small") + 2);
        assert_eq!(store.add_event_now(params), Ok(expected));
    }
}
