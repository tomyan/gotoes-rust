//! Duplicate and conflict classification: a key already stored, a key
//! repeated in the batch, and an identical retry.

use gotoes::{EventParams, IdempotencyConflictReason, Origin};

use super::{AppendTable, PreparedEvent, TestEvent, prepared, test_event};
use crate::append::{AppendError, Duplicate};

/// The duplicate an append failed with.
fn duplicate(result: Result<crate::append::Appended, AppendError>) -> Duplicate {
    match result {
        Err(AppendError::Duplicate(duplicate)) => duplicate,
        other => panic!("want a duplicate, got {other:?}"),
    }
}

// Go: TestAppendStatement_GivenAKeyRepeatedInTheBatchAndAlreadyStored_WhenAppended_ThenTheStoredSequenceIsReported
// (append_statement_duplicate_test.go).
#[tokio::test]
async fn given_a_key_repeated_in_the_batch_and_already_stored_when_appended_then_the_stored_sequence_is_reported()
 {
    // Given
    let table = AppendTable::new("repeat_stored_").await;
    let stored = table.append_seqs(&[test_event("repeated", "same")]).await[0];

    // When
    let result = table
        .append(&[
            test_event("repeated", "same"),
            test_event("repeated", "same"),
        ])
        .await;

    // Then
    assert_eq!(
        duplicate(result),
        Duplicate::EventAlreadyExists { sequence: stored }
    );
    assert_eq!(table.rows().await.len(), 1);
}

// Go: TestAppendStatement_GivenAKeyRepeatedInTheBatchAndAnEarlierPositionAlreadyStored_WhenAppended_ThenTheEarlierPositionIsReported
// (append_statement_duplicate_test.go).
#[tokio::test]
async fn given_a_key_repeated_in_the_batch_and_an_earlier_position_already_stored_when_appended_then_the_earlier_position_is_reported()
 {
    // Given: position 0 is stored with a different payload, position 2
    // repeats position 1
    let table = AppendTable::new("repeat_earlier_").await;
    let stored = table
        .append_seqs(&[test_event("earlier", "stored payload")])
        .await[0];

    // When
    let result = table
        .append(&[
            test_event("earlier", "a different payload"),
            test_event("repeated", "x"),
            test_event("repeated", "x"),
        ])
        .await;

    // Then
    assert_eq!(
        duplicate(result),
        Duplicate::IdempotencyConflict {
            sequence: stored,
            reason: IdempotencyConflictReason::PayloadDiffers
        }
    );
}

// Go: TestAppendStatement_GivenAKeyRepeatedInTheBatchAndNothingStored_WhenAppended_ThenTheRepeatIsReportedWithNoSequence
// (append_statement_duplicate_test.go).
#[tokio::test]
async fn given_a_key_repeated_in_the_batch_and_nothing_stored_when_appended_then_the_repeat_is_reported_with_no_sequence()
 {
    // Given
    let table = AppendTable::new("repeat_none_").await;

    // When
    let result = table
        .append(&[
            test_event("repeated", "same"),
            test_event("repeated", "same"),
        ])
        .await;

    // Then
    assert_eq!(
        duplicate(result),
        Duplicate::EventAlreadyExists { sequence: 0 }
    );
    assert!(table.rows().await.is_empty());
}

// Go: TestPostgresAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_WhenAppended_ThenWritesNothing
// (append_get_by_seq_test.go) is the first half, `unstored`: a key
// repeated in the batch with another payload, nothing stored, is compared
// with its earlier copy, so it is a conflict with sequence 0. The second
// half has no Go test: a key stored at an earlier position than the
// repeat's copy wins over the repeat, and the first earlier position
// stored is the one reported, as the statement would report it.
#[tokio::test]
async fn given_a_key_repeated_with_another_payload_when_appended_then_it_conflicts_with_its_copy() {
    // Given
    let table = AppendTable::new("repeat_conflict_").await;
    let second_stored = table.append_seqs(&[test_event("second", "two")]).await[0];
    let third_stored = table.append_seqs(&[test_event("third", "three")]).await[0];

    // When
    let unstored = table
        .append(&[test_event("repeated", "one"), test_event("repeated", "two")])
        .await;
    let earliest = table
        .append(&[
            test_event("first", "one"),
            test_event("second", "two"),
            test_event("third", "changed"),
            test_event("first", "one"),
        ])
        .await;

    // Then
    assert_eq!(
        duplicate(unstored),
        Duplicate::IdempotencyConflict {
            sequence: 0,
            reason: IdempotencyConflictReason::PayloadDiffers
        }
    );
    assert_eq!(
        duplicate(earliest),
        Duplicate::EventAlreadyExists {
            sequence: second_stored
        }
    );
    assert_ne!(second_stored, third_stored);
    assert_eq!(table.rows().await.len(), 2);
}

/// Go's `postgresIdempotencyParams` with a `TestEvent` payload.
fn idempotency_event(message: &str, origin: Origin) -> PreparedEvent {
    let payload = TestEvent {
        message: message.to_owned(),
    };
    let params = EventParams::new("case", "case-1", payload)
        .with_namespace("idempotency-tests")
        .with_id("stable-event-id")
        .with_origin(origin);
    prepared(0, params)
}

fn origin(actor: &str, agent: &str) -> Origin {
    Origin::new(actor).with_agent(agent)
}

// Go: TestPostgresAppend_GivenAnIdenticalEventKeyAndContent_WhenRetried_ThenReturnsTheOriginalSequenceAndKeepsOneEvent
// (idempotency_conflict_test.go). That AddEvent returns the sequence with
// the error is the store's (slice E2c); here the error carries it.
#[tokio::test]
async fn given_an_identical_event_key_and_content_when_retried_then_it_reports_the_original_sequence_and_keeps_one_event()
 {
    // Given
    let table = AppendTable::new("identical_").await;
    let event = idempotency_event("original", origin("user:1", ""));
    let first = table.append_seqs(std::slice::from_ref(&event)).await[0];

    // When
    let retry = table.append(&[event]).await;

    // Then
    assert_eq!(
        duplicate(retry),
        Duplicate::EventAlreadyExists { sequence: first }
    );
    let rows = table.rows().await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].data, r#"{"message": "original"}"#);
}

// Go: TestPostgresAppend_GivenAnIdenticalEventKeyAndPayloadWithDifferentOrigin_WhenRetried_ThenKeepsTheOriginalOrigin
// (idempotency_conflict_test.go).
#[tokio::test]
async fn given_an_identical_event_key_and_payload_with_different_origin_when_retried_then_it_keeps_the_original_origin()
 {
    // Given
    let table = AppendTable::new("origin_").await;
    let first = table
        .append_seqs(&[idempotency_event("original", origin("user:1", "device:1"))])
        .await[0];

    // When
    let retry = table
        .append(&[idempotency_event("original", origin("user:2", "device:2"))])
        .await;

    // Then
    assert_eq!(
        duplicate(retry),
        Duplicate::EventAlreadyExists { sequence: first }
    );
    let rows = table.rows().await;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].origin_actor.as_str(), rows[0].origin_agent.as_str()),
        ("user:1", "device:1")
    );
}

// Go: TestPostgresAppend_GivenAnIdenticalEventKeyWithDifferentContent_WhenRetried_ThenReturnsAConflictAndKeepsTheOriginal
// (idempotency_conflict_test.go), its two cases.
#[tokio::test]
async fn given_an_identical_event_key_with_different_content_when_retried_then_it_conflicts_and_keeps_the_original()
 {
    let mut alternative = idempotency_event("original", Origin::default());
    alternative.schema_type = "alternative_test_event_v1".to_owned();
    let cases = [
        (
            "different payload",
            idempotency_event("changed", Origin::default()),
            IdempotencyConflictReason::PayloadDiffers,
        ),
        (
            "different schema type",
            alternative,
            IdempotencyConflictReason::SchemaTypeDiffers,
        ),
    ];
    for (name, retried, reason) in cases {
        // Given
        let table = AppendTable::new("conflict_").await;
        let first = table
            .append_seqs(&[idempotency_event("original", Origin::default())])
            .await[0];

        // When
        let retry = table.append(&[retried]).await;

        // Then
        assert_eq!(
            duplicate(retry),
            Duplicate::IdempotencyConflict {
                sequence: first,
                reason
            },
            "{name}"
        );
        let rows = table.rows().await;
        assert_eq!(rows.len(), 1, "{name}");
        assert_eq!(rows[0].schema_type, "test_event_v1", "{name}");
        assert_eq!(rows[0].data, r#"{"message": "original"}"#, "{name}");
    }
}

// Go: TestPostgresAddEventBatch_GivenAConflictingStoredDuplicate_WhenAppended_ThenWritesNothingFromTheBatch
// (idempotency_conflict_test.go).
// Go: also TestPostgresAddEventBatch_GivenAConflictingIDAlreadyInTheStore_WhenAppended_ThenWritesNothing
// (append_get_by_seq_test.go), which has the same shape.
#[tokio::test]
async fn given_a_conflicting_stored_duplicate_when_a_batch_is_appended_then_nothing_from_the_batch_is_written()
 {
    // Given
    let table = AppendTable::new("batch_conflict_").await;
    let first = table
        .append_seqs(&[idempotency_event("original", Origin::default())])
        .await[0];
    let mut new_event = idempotency_event("new", Origin::default());
    new_event.key.id = "new-event-id".to_owned();

    // When
    let result = table
        .append(&[new_event, idempotency_event("changed", Origin::default())])
        .await;

    // Then
    assert_eq!(
        duplicate(result),
        Duplicate::IdempotencyConflict {
            sequence: first,
            reason: IdempotencyConflictReason::PayloadDiffers
        }
    );
    let rows = table.rows().await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "stable-event-id");
    assert_eq!(rows[0].data, r#"{"message": "original"}"#);
}
