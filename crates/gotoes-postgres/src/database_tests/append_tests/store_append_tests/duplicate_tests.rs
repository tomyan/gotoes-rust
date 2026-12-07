//! Identical retries, conflicts and refusals through the store, with the
//! errors `add_event` and `add_event_batch` return.

use gotoes::{EventBatch, EventParams, IdempotencyConflictReason, Origin, StoreError};

use super::{
    AlternativeTestEvent, AppendTable, batch_params, data_of, idempotency_params, seq, store_on,
    test_payload,
};
use crate::Error;

// Go: TestPostgresAppend_GivenAnIdenticalEventKeyAndContent_WhenRetried_ThenReturnsTheOriginalSequenceAndKeepsOneEvent
// (idempotency_conflict_test.go). Go returns the sequence beside the
// error; here the error carries it.
#[tokio::test]
async fn given_an_identical_event_key_and_content_when_retried_then_the_error_carries_the_original_sequence()
 {
    // Given
    let table = AppendTable::new("store_identical_").await;
    let (store, _) = store_on(&table);
    let params = || idempotency_params(test_payload("original"), Origin::new("user:1"));
    let first = store.add_event(params()).await.expect("the first append");

    // When
    let retry = store.add_event(params()).await;

    // Then
    let error = retry.expect_err("a duplicate");
    assert!(matches!(&error, Error::EventAlreadyExists(stored) if stored.seq == Some(first)));
    assert_eq!(error.existing_seq(), Some(first));
    let rows = table.rows().await;
    assert_eq!(data_of(&rows), [r#"{"message": "original"}"#]);
}

// Go: TestPostgresAppend_GivenAnIdenticalEventKeyAndPayloadWithDifferentOrigin_WhenRetried_ThenKeepsTheOriginalOrigin
// (idempotency_conflict_test.go), and
// TestPostgresOrigin_GivenTheSameEventKeyWithDifferentOrigins_WhenAppended_ThenIdempotencyKeepsTheFirstOrigin
// (origin_integration_test.go), which differs only in its values.
#[tokio::test]
async fn given_an_identical_event_key_and_payload_with_another_origin_when_retried_then_the_first_origin_is_kept()
 {
    // Given
    let table = AppendTable::new("store_origin_").await;
    let (store, _) = store_on(&table);
    let origin = |actor, agent| Origin::new(actor).with_agent(agent);
    let first = store
        .add_event(idempotency_params(
            test_payload("original"),
            origin("user:u-7", "device:d-2"),
        ))
        .await
        .expect("the first append");

    // When
    let retry = store
        .add_event(idempotency_params(
            test_payload("original"),
            origin("user:u-8", "device:d-3"),
        ))
        .await;

    // Then
    let error = retry.expect_err("a duplicate");
    assert!(matches!(&error, Error::EventAlreadyExists(stored) if stored.seq == Some(first)));
    let rows = table.rows().await;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].origin_actor.as_str(), rows[0].origin_agent.as_str()),
        ("user:u-7", "device:d-2")
    );
}

// Go: TestPostgresAppend_GivenAnIdenticalEventKeyWithDifferentContent_WhenRetried_ThenReturnsAConflictAndKeepsTheOriginal
// (idempotency_conflict_test.go), both cases.
#[tokio::test]
async fn given_an_identical_event_key_with_other_content_when_retried_then_it_conflicts_and_keeps_the_original()
 {
    for (case, reason) in [
        ("payload", IdempotencyConflictReason::PayloadDiffers),
        ("schema", IdempotencyConflictReason::SchemaTypeDiffers),
    ] {
        // Given
        let table = AppendTable::new("store_conflict_").await;
        let (store, _) = store_on(&table);
        let first = store
            .add_event(idempotency_params(
                test_payload("original"),
                Origin::default(),
            ))
            .await
            .expect("the first append");

        // When
        let retry = if case == "payload" {
            let params = idempotency_params(test_payload("changed"), Origin::default());
            store.add_event(params).await
        } else {
            let payload = AlternativeTestEvent {
                message: "original".to_owned(),
            };
            store
                .add_event(idempotency_params(payload, Origin::default()))
                .await
        };

        // Then
        let error = retry.expect_err("a conflict");
        let expected =
            Error::IdempotencyConflict(gotoes::IdempotencyConflict::new(Some(first), reason));
        assert_eq!(error.to_string(), expected.to_string(), "{case}");
        assert!(error.is_idempotency_conflict(), "{case}");
        assert_eq!(error.existing_seq(), Some(first), "{case}");
        let rows = table.rows().await;
        assert_eq!(data_of(&rows), [r#"{"message": "original"}"#], "{case}");
        assert_eq!(rows[0].schema_type, "test_event_v1", "{case}");
    }
}

// Go: TestPostgresAddEventBatch_GivenAConflictingStoredDuplicate_WhenAppended_ThenWritesNothingFromTheBatch
// (idempotency_conflict_test.go).
#[tokio::test]
async fn given_a_conflicting_stored_duplicate_when_a_batch_is_appended_then_nothing_from_it_is_written()
 {
    // Given
    let table = AppendTable::new("store_batch_conflict_").await;
    let (store, _) = store_on(&table);
    let first = store
        .add_event(idempotency_params(
            test_payload("original"),
            Origin::default(),
        ))
        .await
        .expect("the first append");
    let new_event =
        idempotency_params(test_payload("new"), Origin::default()).with_id("new-event-id");
    let changed = idempotency_params(test_payload("changed"), Origin::default());

    // When
    let result = store
        .add_event_batch(EventBatch::from_iter([new_event, changed]))
        .await;

    // Then
    let error = result.expect_err("a conflict");
    assert!(matches!(&error, Error::IdempotencyConflict(stored) if stored.seq == Some(first)));
    let rows = table.rows().await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "stable-event-id");
    assert_eq!(data_of(&rows), [r#"{"message": "original"}"#]);
}

// Go: TestPostgresAddEventBatch_GivenALaterValidationFailure_WhenAppended_ThenWritesNothing
// (append_get_by_seq_test.go).
#[tokio::test]
async fn given_a_later_validation_failure_when_a_batch_is_appended_then_nothing_is_written() {
    // Given
    let table = AppendTable::new("store_later_invalid_").await;
    let (store, _) = store_on(&table);
    let invalid = EventParams::new("order", "", test_payload("missing aggregate ID"))
        .with_namespace("batch-tests")
        .with_id("invalid-event");

    // When
    let result = store
        .add_event_batch(EventBatch::from_iter([
            batch_params("valid-event", "valid"),
            invalid,
        ]))
        .await;

    // Then
    let error = result.expect_err("refused");
    assert!(matches!(&error, Error::Prepare(refusal) if refusal.position() == 1));
    assert_eq!(gotoes::StoreError::batch_position(&error), Some(1));
    assert_eq!(
        error.to_string(),
        "prepare event 1: aggregate ID is required"
    );
    assert!(table.rows().await.is_empty());
}

// No Go test: Go's prepareBatch checks each event's key against the
// batch's earlier ones before it prepares the next, so a key repeated
// before a refused event is reported, not the refusal.
#[tokio::test]
async fn given_a_key_repeated_before_a_refused_event_when_appended_then_the_repeat_is_reported() {
    // Given
    let table = AppendTable::new("store_repeat_first_").await;
    let (store, _) = store_on(&table);
    let invalid = || EventParams::new("order", "", test_payload("missing aggregate ID"));
    let same = EventBatch::from_iter([
        batch_params("repeated", "one"),
        batch_params("repeated", "one"),
        invalid(),
    ]);
    let other = EventBatch::from_iter([
        batch_params("repeated", "one"),
        batch_params("repeated", "two"),
        invalid(),
    ]);

    // When
    let same = store.add_event_batch(same).await;
    let other = store.add_event_batch(other).await;

    // Then
    assert!(
        matches!(&same, Err(Error::EventAlreadyExists(stored)) if stored.seq.is_none()),
        "{same:?}"
    );
    assert!(
        matches!(
            &other,
            Err(Error::IdempotencyConflict(conflict))
                if conflict.seq.is_none()
                    && conflict.reason == IdempotencyConflictReason::PayloadDiffers
        ),
        "{other:?}"
    );
    assert!(table.rows().await.is_empty());
    let valid = EventBatch::from_iter([batch_params("first", "one"), invalid()]);
    let refused = store.add_event_batch(valid).await;
    assert!(matches!(refused, Err(Error::Prepare(_))), "{refused:?}");
}

// Go: TestPostgresAppend_GivenOneEvent_WhenUsingSingleOrBatchAppend_ThenStoresEquivalentEvents
// (append_get_by_seq_test.go). The rows are compared with SQL in place of
// GetEventBySeq, all but the sequence and the creation time.
#[tokio::test]
async fn given_one_event_when_appended_alone_or_as_a_batch_then_the_stored_events_are_equivalent() {
    // Given
    let single_table = AppendTable::new("store_single_").await;
    let batch_table = AppendTable::new("store_batch_").await;
    let (single_store, _) = store_on(&single_table);
    let (batch_store, _) = store_on(&batch_table);

    // When
    let single = single_store
        .add_event(batch_params("same-event", "same payload"))
        .await
        .expect("the single append");
    let batch = batch_store
        .add_event_batch(EventBatch::from(batch_params("same-event", "same payload")))
        .await
        .expect("the batch append");

    // Then
    assert_eq!((single, batch.as_slice()), (seq(1), [seq(1)].as_slice()));
    let mut single_row = single_table.row(single.get()).await;
    let batch_row = batch_table.row(batch[0].get()).await;
    single_row.created.clone_from(&batch_row.created);
    assert_eq!(single_row, batch_row);
}
