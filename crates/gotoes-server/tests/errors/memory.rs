//! The kinds a memory store returns through the routes: an identical
//! retry, a conflict (alone and in a batch) and a sequence not committed.

use gotoes::{
    Delivery, EventAlreadyExists, EventBatch, EventParams, EventStore, HistoricalRead,
    IdempotencyConflict, IdempotencyConflictReason, QueryOptions, SequenceNotCommitted, StoreError,
};
use gotoes_memorystore::MemoryStore;

use crate::support::{Quote, assert_came_back, query_error, seq, serve};

fn quote(carrier: &'static str) -> EventParams<Quote> {
    EventParams::new("delivery", "delivery-1", Quote { carrier }).with_id("quote-1")
}

#[tokio::test]
async fn given_an_identical_retry_then_the_client_has_the_existing_event_with_its_sequence() {
    let client = serve(MemoryStore::new()).await;
    let stored = client.add_event(quote("acme")).await.expect("stored");

    let error = client.add_event(quote("acme")).await.expect_err("a retry");

    assert_came_back(&error, &EventAlreadyExists::new(Some(stored)));
    assert_eq!(error.existing_seq(), Some(stored));
}

#[tokio::test]
async fn given_a_conflict_then_the_client_has_it_with_its_sequence_and_reason() {
    let client = serve(MemoryStore::new()).await;
    let stored = client.add_event(quote("acme")).await.expect("stored");

    let error = client
        .add_event(quote("other"))
        .await
        .expect_err("a conflict");

    let sent = IdempotencyConflict::new(Some(stored), IdempotencyConflictReason::PayloadDiffers);
    assert_came_back(&error, &sent);
    assert_eq!(
        error.conflict_reason(),
        Some(IdempotencyConflictReason::PayloadDiffers)
    );
}

#[tokio::test]
async fn given_a_key_repeated_inside_a_batch_then_the_client_has_the_conflict_with_no_sequence() {
    let client = serve(MemoryStore::new()).await;
    let mut batch = EventBatch::new();
    batch.push(quote("acme"));
    batch.push(quote("other"));

    let error = client.add_event_batch(batch).await.expect_err("a conflict");

    let sent = IdempotencyConflict::new(None, IdempotencyConflictReason::PayloadDiffers);
    assert_came_back(&error, &sent);
    assert_eq!(error.existing_seq(), None);
}

#[tokio::test]
async fn given_a_read_above_the_highest_sequence_then_the_client_has_both_sequences() {
    let store = MemoryStore::new();
    store.add_event(quote("acme")).await.expect("stored");
    let client = serve(store).await;
    let options = QueryOptions::default().with_delivery(Delivery::Historical(
        HistoricalRead::default().with_at_least(seq(5)),
    ));

    let error = query_error(&client, options).await;

    assert_came_back(&error, &SequenceNotCommitted::new(seq(5), Some(seq(1))));
}

#[tokio::test]
async fn given_a_read_of_a_store_with_no_sequence_then_highest_comes_back_as_none() {
    let client = serve(MemoryStore::new()).await;
    let options = QueryOptions::default().with_delivery(Delivery::Historical(
        HistoricalRead::default().with_at_least(seq(2)),
    ));

    let error = query_error(&client, options).await;

    assert_came_back(&error, &SequenceNotCommitted::new(seq(2), None));
}
