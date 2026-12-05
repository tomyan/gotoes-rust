//! The order in which a failed statement is classified, and what a stored
//! event is compared with. No Go test reaches these; each follows Go's
//! `statementFailure`, `sequenceTaken`, `readAppendResult` and
//! `inBatchDuplicateError` at d9c89c7.

use std::sync::Arc;

use gotoes::IdempotencyConflictReason;

use super::drop_tests::{await_lock_wait, hold_insert, insert_stored};
use super::{AppendTable, WAIT, fixed_now, reference_event, test_event};
use crate::append::{AppendError, Appended, Appender, Duplicate};
use crate::database_tests::{closed_client, connect};

/// The duplicate an append failed with.
fn duplicate(result: Result<Appended, AppendError>) -> Duplicate {
    match result {
        Err(AppendError::Duplicate(duplicate)) => duplicate,
        other => panic!("want a duplicate, got {other:?}"),
    }
}

// No Go test. Go's `sequenceTaken` returns before it reads the primary key
// when the code is not 23505, so a statement that fails on a lost
// connection is "append statement" whatever the primary key read would
// do. The sequence name is kept from a live client, so the statement is
// the first thing sent on the closed one.
#[tokio::test]
async fn given_a_closed_connection_when_the_statement_is_sent_then_it_fails_as_the_statement() {
    // Given
    let table = AppendTable::new("closed_statement_").await;
    table
        .catalogue
        .identity_sequence_name(&table.client, &table.table)
        .await
        .expect("keep the sequence name");
    let closed = closed_client().await;
    let appender = Appender {
        client: &closed,
        catalogue: &table.catalogue,
        table_name: &table.table,
        statements: crate::append::Unprepared,
    };

    // When
    let error = appender
        .append_batch(&[test_event("quote", "closed")], &fixed_now)
        .await
        .expect_err("the connection is closed");

    // Then
    assert_eq!(error.to_string(), "append statement: connection closed");
    assert!(matches!(error, AppendError::Driver { .. }), "{error:?}");
}

// No Go test. Data that is not JSON fails the statement with 22P02. On a
// table with no primary key, a read of the primary key would fail; the
// code is checked first, so it is not read.
#[tokio::test]
async fn given_data_that_is_not_json_on_a_table_with_no_primary_key_then_it_fails_as_the_statement()
{
    // Given
    let table = AppendTable::new("not_json_no_key_").await;
    let name = &table.table;
    table
        .client
        .batch_execute(&format!("ALTER TABLE {name} DROP CONSTRAINT {name}_pkey"))
        .await
        .expect("drop the primary key");
    let mut event = test_event("quote", "x");
    event.data = "{not json".to_owned();

    // When
    let error = table.append(&[event]).await.expect_err("the cast fails");

    // Then
    assert_eq!(
        error.to_string(),
        "append statement: invalid input syntax for type json"
    );
}

// No Go test. An operator's CHECK constraint, which the start-up check
// allows, refuses the event with 23514. Go's `sequenceTaken` returns at
// once for any code other than 23505, so the error is the statement's:
// only a unique violation is classified further.
#[tokio::test]
async fn given_a_check_constraint_that_refuses_the_event_then_it_fails_as_the_statement() {
    // Given
    let table = AppendTable::new("check_refuses_").await;
    let name = &table.table;
    table
        .client
        .batch_execute(&format!(
            "ALTER TABLE {name} ADD CONSTRAINT {name}_no_withdrawn
                 CHECK (schema_type <> 'quote_withdrawn_v1')"
        ))
        .await
        .expect("add the check");
    let mut event = test_event("quote", "withdrawn");
    event.schema_type = "quote_withdrawn_v1".to_owned();

    // When
    let error = table
        .append(&[event])
        .await
        .expect_err("the check refuses it");

    // Then
    assert_eq!(
        error.to_string(),
        format!(
            "append statement: new row for relation \"{name}\" violates check constraint \"{name}_no_withdrawn\""
        )
    );
    assert!(matches!(error, AppendError::Driver { .. }), "{error:?}");
}

// No Go test. A trigger raises 23505 with no constraint name. Go compares
// the empty name with the primary key's, so it is not a taken sequence:
// no stored event is found under the batch's keys, and the conflict is
// reported unread, not retried.
#[tokio::test]
async fn given_a_unique_violation_naming_no_constraint_then_it_is_not_a_taken_sequence() {
    // Given
    let table = AppendTable::new("unnamed_violation_").await;
    let name = &table.table;
    table
        .client
        .batch_execute(&format!(
            "CREATE FUNCTION {name}_refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
                 RAISE EXCEPTION USING ERRCODE = 'unique_violation', MESSAGE = 'carrier already quoted';
             END $$;
             CREATE TRIGGER {name}_refuse BEFORE INSERT ON {name}
                 FOR EACH ROW EXECUTE FUNCTION {name}_refuse()"
        ))
        .await
        .expect("add the trigger");

    // When
    let error = table
        .append(&[test_event("quote", "x")])
        .await
        .expect_err("the trigger refuses it");

    // Then
    assert_eq!(
        error.to_string(),
        "event key conflicted but no stored event under the batch's keys could be read: carrier already quoted"
    );
}

// No Go test. Two sessions' inserts of both keys of a batch commit first:
// the duplicate is the first position's, as Go's loop over the batch
// returns at the first stored key.
#[tokio::test]
async fn given_both_keys_of_a_batch_stored_first_when_appended_then_the_first_position_is_reported()
{
    // Given
    let table = Arc::new(AppendTable::new("two_held_").await);
    let mut holder = connect().await;
    let held = hold_insert(&mut holder, &table.table, "held-a").await;
    let payload = r#"{"message": "same payload"}"#;
    insert_stored(&held, &table.table, "held-b", "test_event_v1", payload).await;
    let appending = Arc::clone(&table);
    let append = tokio::spawn(async move {
        appending
            .append(&[
                test_event("held-a", "same payload"),
                test_event("held-b", "same payload"),
            ])
            .await
    });
    await_lock_wait(table.table.as_str()).await;

    // When
    held.commit().await.expect("commit the held inserts");

    // Then
    let result = tokio::time::timeout(WAIT, append)
        .await
        .expect("the append returns")
        .expect("the append task ran");
    let first = table.rows_where("WHERE id = 'held-a'").await[0].seq;
    assert_eq!(
        duplicate(result),
        Duplicate::EventAlreadyExists { sequence: first }
    );
}

/// The conflict Go reports for an event with a reference sent again: a
/// stored event is compared with the data that holds the markers, which
/// never equals the sequences stored.
fn conflict_at(sequence: i64) -> Duplicate {
    Duplicate::IdempotencyConflict {
        sequence,
        reason: IdempotencyConflictReason::PayloadDiffers,
    }
}

/// A fresh table holding `a` at 1 and `b`, referring to `a`, at 2: `b`'s
/// stored data is `{"event_seq": 1}`.
async fn table_with_a_stored_reference(prefix: &str) -> AppendTable {
    let table = AppendTable::new(prefix).await;
    let seqs = table
        .append_seqs(&[test_event("a", "a"), reference_event("b", 0)])
        .await;
    assert_eq!(seqs, [1, 2]);
    table
}

// No Go test. `b` is sent again at position 2 referring to position 1: as
// written, its data is `{"event_seq":1}`, what is stored. Go compares the
// stored row with the data holding the marker, so the statement's
// `existing` row is a conflict.
#[tokio::test]
async fn given_a_stored_reference_sent_again_when_the_statement_finds_it_then_it_conflicts() {
    // Given
    let table = table_with_a_stored_reference("resent_result_").await;

    // When
    let result = table
        .append(&[
            test_event("c", "c"),
            test_event("d", "d"),
            reference_event("b", 1),
        ])
        .await;

    // Then
    assert_eq!(duplicate(result), conflict_at(2));
}

// No Go test. As above, for a key repeated later in the batch: the earlier
// position's stored event is read and compared with its data as Go holds
// it, before the repeat is.
#[tokio::test]
async fn given_a_stored_reference_sent_again_before_a_repeated_key_then_it_conflicts() {
    // Given
    let table = table_with_a_stored_reference("resent_repeat_").await;

    // When
    let result = table
        .append(&[
            test_event("c", "c"),
            test_event("d", "d"),
            reference_event("b", 1),
            test_event("c", "c"),
        ])
        .await;

    // Then
    assert_eq!(duplicate(result), conflict_at(2));
}

// No Go test. As above, for a reference event another session stores
// while the statement waits: the read after the duplicate key compares
// it with the data holding the marker.
#[tokio::test]
async fn given_a_reference_stored_first_by_another_session_then_it_conflicts() {
    // Given
    let table = Arc::new(AppendTable::new("resent_race_").await);
    let mut holder = connect().await;
    let held = holder.transaction().await.expect("begin");
    let stored = r#"{"event_seq": 1}"#;
    insert_stored(&held, &table.table, "b", "batch_reference_event_v1", stored).await;
    let appending = Arc::clone(&table);
    let append = tokio::spawn(async move {
        appending
            .append(&[
                test_event("c", "c"),
                test_event("d", "d"),
                reference_event("b", 1),
            ])
            .await
    });
    await_lock_wait(table.table.as_str()).await;

    // When
    held.commit().await.expect("commit the held insert");

    // Then
    let result = tokio::time::timeout(WAIT, append)
        .await
        .expect("the append returns")
        .expect("the append task ran");
    let sequence = table.rows_where("WHERE id = 'b'").await[0].seq;
    assert_eq!(duplicate(result), conflict_at(sequence));
}

// No Go test. Go's `sequenceTaken` compares the violated constraint with
// the primary key's name as the catalogue gives it, whatever that name
// is: a gap marker taking the next value is retried under a primary key
// renamed away from `<table>_pkey`.
#[tokio::test]
async fn given_a_renamed_primary_key_when_a_gap_marker_takes_the_sequence_then_the_retry_succeeds()
{
    // Given
    let table = AppendTable::new("renamed_key_").await;
    let name = &table.table;
    table
        .client
        .batch_execute(&format!(
            "ALTER TABLE {name} RENAME CONSTRAINT {name}_pkey TO {name}_seq_key"
        ))
        .await
        .expect("rename the primary key");
    let next = table.next_identity_value().await;
    table.insert_gap_marker(next).await;

    // When
    let seqs = table.append_seqs(&[test_event("quote", "renamed")]).await;

    // Then
    assert_eq!(seqs, [next + 1]);
}
