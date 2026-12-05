//! How the append reports each failure before and of its statement, with
//! Go's context, the server's message and the driver's error as the
//! source; and the catalogue names kept once read and not kept on a
//! failed read. No Go test covers these paths; Go's texts are in
//! `append_statement.go` and `sequence_taken.go`.

use std::error::Error;

use gotoes::SeqRefMarker;
use tokio_postgres::error::SqlState;

use super::{AppendTable, fixed_now, test_event};
use crate::append::{AppendCatalogue, AppendError, Appender};
use crate::database_tests::{closed_client, connect, fresh_table_name};
use crate::table_name::tests::table_name;

/// The SQLSTATE of the driver's error under `error`, which must be there.
fn source_code(error: &AppendError) -> SqlState {
    error
        .source()
        .and_then(|source| source.downcast_ref::<tokio_postgres::Error>())
        .and_then(tokio_postgres::Error::code)
        .cloned()
        .expect("a server error as the source")
}

// No Go test. The table does not exist, so reading its identity sequence
// fails, under Go's context.
#[tokio::test]
async fn given_no_table_when_appended_then_the_sequence_read_fails() {
    // Given
    let client = connect().await;
    let catalogue = AppendCatalogue::default();
    let table = fresh_table_name("missing_");
    let appender = Appender {
        client: &client,
        catalogue: &catalogue,
        table_name: &table,
        statements: crate::append::Unprepared,
    };

    // When
    let error = appender
        .append_batch(&[test_event("quote", "missing")], &fixed_now)
        .await
        .expect_err("there is no table");

    // Then
    assert_eq!(
        error.to_string(),
        format!("read identity sequence of {table}: relation \"{table}\" does not exist")
    );
    assert_eq!(source_code(&error), SqlState::UNDEFINED_TABLE);
}

// No Go test. Go refuses an empty name as it refuses NULL. No table gives
// an empty name, so a `pg_get_serial_sequence` that returns one shadows
// the built-in one on the append's search path.
#[tokio::test]
async fn given_an_empty_sequence_name_when_appended_then_it_fails_naming_the_table() {
    // Given
    let table = AppendTable::new("empty_identity_").await;
    let schema = fresh_table_name("empty_identity_");
    table
        .client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema};
             CREATE FUNCTION {schema}.pg_get_serial_sequence(text, text) RETURNS text
                 LANGUAGE sql AS $$ SELECT ''::text $$;
             SET search_path TO {schema}, public, pg_catalog"
        ))
        .await
        .expect("shadow pg_get_serial_sequence");

    // When
    let error = table
        .append(&[test_event("quote", "empty name")])
        .await
        .expect_err("the name is empty");

    // Then
    assert_eq!(
        error.to_string(),
        format!("table {} has no identity sequence on seq", table.table)
    );
    let unkept = table
        .catalogue
        .identity_sequence_name(&closed_client().await, &table.table)
        .await;
    assert_eq!(
        unkept.expect_err("nothing was kept").to_string(),
        format!(
            "read identity sequence of {}: connection closed",
            table.table
        )
    );
}

// No Go test. The seq column is a plain bigint with no identity sequence.
#[tokio::test]
async fn given_a_seq_column_with_no_sequence_when_appended_then_it_fails_naming_the_table() {
    // Given
    let table = AppendTable::new("no_identity_").await;
    table
        .client
        .batch_execute(&format!(
            "ALTER TABLE {} ALTER COLUMN seq DROP IDENTITY",
            table.table
        ))
        .await
        .expect("drop the identity");

    // When
    let error = table
        .append(&[test_event("quote", "no identity")])
        .await
        .expect_err("there is no sequence");

    // Then
    assert_eq!(
        error.to_string(),
        format!("table {} has no identity sequence on seq", table.table)
    );
    assert!(error.source().is_none());
}

// No Go test. A key repeated in a batch on a table that does not exist:
// the read for the earlier positions fails, under Go's context.
#[tokio::test]
async fn given_a_repeated_key_and_no_table_when_appended_then_the_duplicate_check_fails() {
    // Given
    let client = connect().await;
    let catalogue = AppendCatalogue::default();
    let table = fresh_table_name("missing_");
    let appender = Appender {
        client: &client,
        catalogue: &catalogue,
        table_name: &table,
        statements: crate::append::Unprepared,
    };

    // When
    let error = appender
        .append_batch(
            &[test_event("quote", "one"), test_event("quote", "one")],
            &fixed_now,
        )
        .await
        .expect_err("there is no table");

    // Then
    assert_eq!(
        error.to_string(),
        format!("check event 0 for duplicates: relation \"{table}\" does not exist")
    );
    assert_eq!(source_code(&error), SqlState::UNDEFINED_TABLE);
}

// No Go test. Data that is not JSON fails the statement's cast to jsonb:
// neither a taken sequence nor a duplicate key.
#[tokio::test]
async fn given_data_that_is_not_json_when_appended_then_the_statement_fails() {
    // Given
    let table = AppendTable::new("not_json_").await;
    let mut event = test_event("quote", "x");
    event.data = "{not json".to_owned();

    // When
    let error = table.append(&[event]).await.expect_err("the cast fails");

    // Then
    assert_eq!(
        error.to_string(),
        "append statement: invalid input syntax for type json"
    );
    assert_eq!(source_code(&error), SqlState::INVALID_TEXT_REPRESENTATION);
    assert!(table.rows().await.is_empty());
}

// No Go test. The table's primary key is replaced by a unique index on
// seq, so a gap marker at the next value makes a unique violation whose
// constraint cannot be compared with a primary key, and reading the
// primary key's name finds none.
#[tokio::test]
async fn given_a_table_with_no_primary_key_when_a_sequence_is_taken_then_classifying_fails() {
    // Given
    let table = AppendTable::new("no_primary_").await;
    let name = &table.table;
    table
        .client
        .batch_execute(&format!(
            "ALTER TABLE {name} DROP CONSTRAINT {name}_pkey;
             CREATE UNIQUE INDEX {name}_seq_unique ON {name} (seq)"
        ))
        .await
        .expect("replace the primary key");
    let next = table.next_identity_value().await;
    table.insert_gap_marker(next).await;

    // When
    let error = table
        .append(&[test_event("quote", "taken")])
        .await
        .expect_err("the classification fails");

    // Then
    assert_eq!(
        error.to_string(),
        format!(
            "append statement: duplicate key value violates unique constraint \"{name}_seq_unique\" \
             (classifying it failed: read primary key name of {name}: sql: no rows in result set)"
        )
    );
    assert_eq!(source_code(&error), SqlState::UNIQUE_VIOLATION);
}

// No Go test. A unique index the store does not make, one quote per
// carrier, refuses a new event of another key: the violation is not the
// primary key's, and no event is stored under the batch's keys.
#[tokio::test]
async fn given_a_unique_violation_on_no_event_key_when_appended_then_the_conflict_is_reported_unread()
 {
    // Given
    let table = AppendTable::new("other_unique_").await;
    let name = &table.table;
    table
        .client
        .batch_execute(&format!(
            "CREATE UNIQUE INDEX {name}_one_quote ON {name} (aggregate_id)"
        ))
        .await
        .expect("add the index");
    table.append_seqs(&[test_event("first", "carrier-a")]).await;

    // When
    let error = table
        .append(&[test_event("second", "carrier-a")])
        .await
        .expect_err("the index refuses it");

    // Then
    assert_eq!(
        error.to_string(),
        format!(
            "event key conflicted but no stored event under the batch's keys could be read: \
             duplicate key value violates unique constraint \"{name}_one_quote\""
        )
    );
    assert_eq!(source_code(&error), SqlState::UNIQUE_VIOLATION);
}

/// Inserts a row at each of `seqs` under the event id `id`, each of
/// another aggregate, so that only the primary key is violated.
async fn take_sequences_under_id(table: &AppendTable, seqs: std::ops::Range<i64>, id: &str) {
    let name = &table.table;
    for seq in seqs {
        table
            .client
            .execute(
                &format!(
                    "INSERT INTO {name} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                     OVERRIDING SYSTEM VALUE VALUES ($1, $2, 'default', NOW(), 'other_v1', 'other', $3, 'other', '{{}}')"
                ),
                &[&seq, &id, &format!("other-{seq}")],
            )
            .await
            .expect("take the sequence");
    }
}

// No Go test. The primary key is on (seq, id), so a row at the next value
// with the event's id violates it with a detail that names no "(seq)=(N)":
// each attempt's text says so, with PostgreSQL's detail.
#[tokio::test]
async fn given_a_violation_detail_that_names_no_sequence_when_every_attempt_loses_then_each_detail_is_given()
 {
    // Given
    let table = AppendTable::new("unnamed_").await;
    let name = &table.table;
    table
        .client
        .batch_execute(&format!(
            "ALTER TABLE {name} DROP CONSTRAINT {name}_pkey;
             ALTER TABLE {name} ADD CONSTRAINT {name}_pkey PRIMARY KEY (seq, id)"
        ))
        .await
        .expect("widen the primary key");
    let next = table.next_identity_value().await;
    take_sequences_under_id(&table, next..next + 5, "writer").await;

    // When
    let error = table
        .append(&[test_event("writer", "unnamed")])
        .await
        .expect_err("every attempt loses");

    // Then
    let lost: Vec<String> = (next..next + 5)
        .map(|seq| {
            format!(
                "sequence not named by PostgreSQL: Key (seq, id)=({seq}, writer) already exists."
            )
        })
        .collect();
    assert_eq!(
        error.to_string(),
        format!(
            "append failed: a gap marker took its sequence on all 5 attempts ({})",
            lost.join("; ")
        )
    );
}

// No Go test. A marker that names a position the event cannot reference
// (its own) is refused while the batch is prepared, before anything runs:
// the client's connection is closed.
#[tokio::test]
async fn given_a_marker_that_cannot_be_written_as_a_position_when_appended_then_it_is_refused_before_anything_runs()
 {
    // Given
    let client = closed_client().await;
    let catalogue = AppendCatalogue::default();
    let appender = Appender {
        client: &client,
        catalogue: &catalogue,
        table_name: &table_name("quotes"),
        statements: crate::append::Unprepared,
    };
    let mut event = test_event("own", "own");
    event.data = r#"{"event_seq":1234567890123456}"#.to_owned();
    event.markers = vec![SeqRefMarker {
        marker: 1_234_567_890_123_456,
        batch_index: 1,
        start: 13,
        end: 29,
    }];

    // When
    let error = appender
        .append_batch(&[test_event("first", "first"), event], &fixed_now)
        .await
        .expect_err("position 1 has no earlier sequence for itself");

    // Then
    assert!(
        matches!(error, AppendError::Prepare { position: 1, .. }),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        format!(
            "prepare event 1: {}",
            gotoes::SeqRefError::NoSequence {
                batch_index: 1,
                assigned: 1
            }
        )
    );
    assert!(error.source().is_some());
}

// No Go test. Each catalogue name is kept once read: later reads use no
// connection, so they succeed on a closed one. A failed read is not kept:
// after a read on a closed connection fails, a read on an open one
// succeeds.
#[tokio::test]
async fn given_catalogue_reads_then_names_are_kept_once_read_and_failures_are_not() {
    // Given
    let table = AppendTable::new("catalogue_").await;
    let closed = closed_client().await;
    let catalogue = AppendCatalogue::default();

    // When
    let failed_sequence = catalogue
        .identity_sequence_name(&closed, &table.table)
        .await;
    let failed_key = catalogue.primary_key_name(&closed, &table.table).await;
    let sequence = catalogue
        .identity_sequence_name(&table.client, &table.table)
        .await
        .expect("read the sequence name");
    let key = catalogue
        .primary_key_name(&table.client, &table.table)
        .await
        .expect("read the primary key name");

    // Then
    assert!(failed_sequence.is_err());
    assert_eq!(
        failed_key
            .expect_err("the connection is closed")
            .to_string(),
        "connection closed"
    );
    assert_eq!(sequence, format!("public.{}_seq_seq", table.table));
    assert_eq!(key, format!("{}_pkey", table.table));
    let kept_sequence = catalogue
        .identity_sequence_name(&closed, &table.table)
        .await;
    let kept_key = catalogue.primary_key_name(&closed, &table.table).await;
    assert_eq!(kept_sequence.expect("kept"), sequence);
    assert_eq!(kept_key.expect("kept"), key);
}
