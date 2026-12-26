//! Batch appends. Go: `memorystore/batch_test.go`.

use gotoes::{EventParams, EventSeqRef, IdempotencyConflictReason, Seq};
use serde::Deserialize;

use crate::fixture_tests::Blocking;
use crate::fixture_tests::{
    DeliveryStep, accepting, all_events, ids, quote, quote_received, seq, step, stored_ids,
};
use crate::{Error, SqliteStore};

/// A step of the batch tests' delivery: Go's `batchParams`, with one
/// payload type for both of Go's (`MAPPING.md`, "Store core (slice M1)").
fn step_params(id: &str, payload: DeliveryStep) -> EventParams<DeliveryStep> {
    EventParams::new("order", "order-1", payload)
        .with_namespace("batch-tests")
        .with_id(id)
}

/// The JSON of a step as read back.
#[derive(Debug, PartialEq, Deserialize)]
struct StepRead {
    note: String,
    accepts: Option<EventSeqRef>,
}

// Go: TestAddEventBatch_GivenAnEmptyBatch_WhenAppended_ThenReturnsNoSequences
#[test]
fn given_an_empty_batch_when_appended_then_it_returns_no_sequences() {
    let store = SqliteStore::open_in_memory().expect("a store opens");

    let seqs = store.add_batch_now(Vec::<EventParams<DeliveryStep>>::new());

    assert_eq!(seqs, Ok(Vec::new()));
    assert!(stored_ids(&store).is_empty());
    assert_eq!(store.add_event_now(quote("first", "acme")), Ok(seq(1)));
}

// Go: TestAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenLeavesEventsAndSequenceUnchanged
#[test]
fn given_a_later_event_that_is_refused_when_appended_then_nothing_is_stored_and_sequences_are_unchanged()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let invalid = EventParams::new("order", "", step("missing aggregate ID"))
        .with_namespace("batch-tests")
        .with_id("invalid-event");

    let refused = store
        .add_batch_now([step_params("valid-event", step("valid")), invalid])
        .expect_err("refused");

    assert!(
        refused.to_string().contains("aggregate ID is required"),
        "{refused}"
    );
    assert_eq!(
        refused.to_string(),
        "prepare event 1: aggregate ID is required"
    );
    assert!(all_events(&store).is_empty());
    assert_eq!(
        store.add_event_now(step_params("next-event", step("next"))),
        Ok(seq(1))
    );
}

// Go: TestAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_WhenAppended_ThenWritesNothing
#[test]
fn given_an_id_repeated_with_another_payload_within_the_batch_when_appended_then_it_conflicts_at_no_sequence_and_nothing_is_stored()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");

    let refused = store.add_batch_now([
        step_params("duplicate", step("first")),
        step_params("duplicate", step("second")),
    ]);

    assert_eq!(
        refused,
        Err(Error::IdempotencyConflict(
            gotoes::IdempotencyConflict::new(None, IdempotencyConflictReason::PayloadDiffers)
        ))
    );
    assert!(all_events(&store).is_empty());
}

#[test]
fn given_an_id_repeated_with_the_same_payload_within_the_batch_when_appended_then_it_already_exists_at_no_sequence()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");

    let refused = store.add_batch_now([
        step_params("duplicate", step("same")),
        step_params("duplicate", step("same")),
    ]);

    assert_eq!(
        refused,
        Err(Error::EventAlreadyExists(gotoes::EventAlreadyExists::new(
            None
        )))
    );
    assert_eq!(
        refused.expect_err("refused").to_string(),
        "event already exists at sequence 0"
    );
    assert!(all_events(&store).is_empty());
}

// Go: TestAddEventBatch_GivenAConflictingIDAlreadyInTheStore_WhenAppended_ThenWritesNothing
#[test]
fn given_an_id_already_stored_with_another_payload_when_a_batch_repeats_it_then_nothing_from_the_batch_is_stored()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    store
        .add_event_now(step_params("existing", step("existing")))
        .expect("appended");

    let refused = store.add_batch_now([
        step_params("new", step("new")),
        step_params("existing", step("duplicate")),
    ]);

    assert_eq!(
        refused,
        Err(Error::IdempotencyConflict(
            gotoes::IdempotencyConflict::new(
                Some(seq(1)),
                IdempotencyConflictReason::PayloadDiffers
            )
        ))
    );
    assert_eq!(ids(&all_events(&store)), ["existing"]);
    assert_eq!(
        store.add_event_now(step_params("after-failure", step("after"))),
        Ok(seq(2))
    );
}

// Go: TestAddEventBatch_GivenAReferenceToAnEarlierEvent_WhenAppended_ThenResolvesItsSequence
#[test]
fn given_a_reference_to_an_earlier_event_when_appended_then_it_reads_back_as_that_events_sequence()
{
    let store = SqliteStore::open_in_memory().expect("a store opens");
    store
        .add_event_now(quote("earlier", "acme"))
        .expect("appended");

    let seqs = store
        .add_batch_now([
            step_params("domain-event", step("domain")),
            EventParams::new("workflow", "workflow-1", accepting("reference", 0))
                .with_namespace("batch-tests")
                .with_id("reference-event"),
        ])
        .expect("appended");

    assert_eq!(seqs, [seq(2), seq(3)]);
    let stored = store.event_by_seq_now(seqs[1]).expect("stored");
    let read: StepRead = serde_json::from_str(stored.data.get()).expect("a step");
    assert_eq!(read.accepts.and_then(EventSeqRef::seq), Some(seqs[0]));
    assert_eq!(
        stored.data.get(),
        r#"{"note":"reference","accepts":{"batch_index":2}}"#
    );
}

#[test]
fn given_references_to_each_earlier_event_when_appended_then_each_reads_back_as_its_sequence() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    store
        .add_event_now(quote("earlier", "acme"))
        .expect("appended");
    let batch: Vec<_> = (0..5)
        .map(|position| {
            let payload = if position == 0 {
                step("first")
            } else {
                accepting("next", position - 1)
            };
            step_params(&format!("step-{position}"), payload)
        })
        .collect();

    let seqs = store.add_batch_now(batch).expect("appended");

    assert_eq!(seqs, [seq(2), seq(3), seq(4), seq(5), seq(6)]);
    for pair in seqs.windows(2) {
        let stored = store.event_by_seq_now(pair[1]).expect("stored");
        let read: StepRead = serde_json::from_str(stored.data.get()).expect("a step");
        assert_eq!(read.accepts.and_then(EventSeqRef::seq), Some(pair[0]));
    }
}

// Go: TestAppend_GivenOneEvent_WhenUsingSingleOrBatchAppend_ThenStoresEquivalentEvents
#[test]
fn given_one_event_when_appended_alone_or_as_a_batch_then_the_stored_events_are_the_same() {
    let single_store = SqliteStore::open_in_memory().expect("a store opens");
    let batch_store = SqliteStore::open_in_memory().expect("a store opens");
    let params = || step_params("same-event", step("same payload"));

    let single_seq = single_store.add_event_now(params()).expect("appended");
    let batch_seqs = batch_store.add_batch_now([params()]).expect("appended");

    assert_eq!(batch_seqs, [single_seq]);
    let mut single = single_store.event_by_seq_now(single_seq).expect("stored");
    let batch = batch_store.event_by_seq_now(batch_seqs[0]).expect("stored");
    single.metadata.created = batch.metadata.created;
    assert_eq!(single.metadata, batch.metadata);
    assert_eq!(single.data.get(), batch.data.get());
}

#[test]
fn given_a_batch_when_appended_then_its_events_share_one_created_time() {
    let store = SqliteStore::open_in_memory().expect("a store opens");

    store
        .add_batch_now([quote("a", "acme"), quote("b", "swift"), quote("c", "acme")])
        .expect("appended");

    let events = all_events(&store);
    assert!(
        events
            .iter()
            .all(|event| event.metadata.created == events[0].metadata.created)
    );
}

#[test]
fn given_a_batch_from_a_lazy_iterator_when_appended_then_each_event_is_stored_in_order() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    let carriers = ["acme", "swift", "parcel"];

    let seqs = store
        .add_batch_now(carriers.iter().map(|carrier| {
            EventParams::new("delivery", "delivery-1", quote_received(carrier, "9.99"))
                .with_id(*carrier)
        }))
        .expect("appended");

    let expected: Vec<Seq> = (1..=3).map(seq).collect();
    assert_eq!(seqs, expected);
    assert_eq!(stored_ids(&store), carriers);
}
