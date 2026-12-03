//! How the append reports a row it cannot read: the result of its
//! statement, an earlier position's stored event while a repeated key is
//! reported, and a stored event after a duplicate key. Each uses a table
//! whose `seq` column is an `integer`, which the driver will not read as
//! the `bigint` the store's table has. No Go test: Go's lib/pq reads every
//! value as text and scans an `integer` into an `int64`, so in Go these
//! reads do not fail on such a table; they fail on a broken connection,
//! which a test cannot place between two statements.

use std::error::Error;
use std::sync::Arc;

use super::{AppendTable, WAIT, test_event};
use crate::append::AppendError;
use crate::database_tests::connect;

/// The driver's text for an `integer` column read as an `i64`.
fn wrong_type(column: usize) -> String {
    format!(
        "error deserializing column {column}: \
         cannot convert between the Rust type `i64` and the Postgres type `int4`"
    )
}

/// A table made by `apply_schema` whose `seq` column is then made an
/// `integer`.
async fn integer_seq_table(prefix: &str) -> AppendTable {
    let table = AppendTable::new(prefix).await;
    table
        .client
        .batch_execute(&format!(
            "ALTER TABLE {} ALTER COLUMN seq TYPE integer",
            table.table
        ))
        .await
        .expect("make seq an integer");
    table
}

/// Inserts an event under `id`'s key with plain SQL.
async fn insert_stored(table: &AppendTable, id: &str) {
    table
        .client
        .execute(
            &format!(
                "INSERT INTO {} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                 VALUES ($1, 'default', NOW(), 'test_event_v1', 'order', 'order-1', 'batch-tests', '{{}}')",
                table.table
            ),
            &[&id],
        )
        .await
        .expect("store an event");
}

/// The driver's error under `error` has no SQLSTATE: the server sent no
/// error.
fn assert_driver_side(error: &AppendError) {
    let source = error
        .source()
        .and_then(|source| source.downcast_ref::<tokio_postgres::Error>())
        .expect("the driver's error as the source");
    assert!(source.code().is_none());
}

#[tokio::test]
async fn given_a_result_the_driver_cannot_read_when_appended_then_reading_the_result_fails() {
    // Given
    let table = integer_seq_table("result_int_").await;

    // When
    let error = table
        .append(&[test_event("quote", "x")])
        .await
        .expect_err("the result does not scan");

    // Then: the statement committed before its result was read
    assert_eq!(
        error.to_string(),
        format!("read append result: {}", wrong_type(2))
    );
    assert_driver_side(&error);
    assert_eq!(table.rows().await.len(), 1);
}

#[tokio::test]
async fn given_a_repeated_key_and_an_earlier_stored_row_the_driver_cannot_read_then_the_duplicate_check_names_its_position()
 {
    // Given: position 1's key is stored; position 2 repeats position 0
    let table = integer_seq_table("repeat_int_").await;
    insert_stored(&table, "stored").await;

    // When
    let error = table
        .append(&[
            test_event("repeated", "x"),
            test_event("stored", "x"),
            test_event("repeated", "x"),
        ])
        .await
        .expect_err("the stored row does not scan");

    // Then
    assert_eq!(
        error.to_string(),
        format!("check event 1 for duplicates: {}", wrong_type(0))
    );
    assert_driver_side(&error);
}

#[tokio::test]
async fn given_a_duplicate_key_whose_stored_row_the_driver_cannot_read_then_the_read_names_its_position()
 {
    // Given: another session holds an insert of position 1's key
    let table = Arc::new(integer_seq_table("after_int_").await);
    let mut holder = connect().await;
    let held = super::drop_tests::hold_insert(&mut holder, &table.table, "held").await;
    let appending = Arc::clone(&table);
    let append = tokio::spawn(async move {
        appending
            .append(&[test_event("new", "x"), test_event("held", "x")])
            .await
    });
    super::drop_tests::await_lock_wait(table.table.as_str()).await;

    // When the held insert commits first
    held.commit().await.expect("commit the held insert");

    // Then
    let error = tokio::time::timeout(WAIT, append)
        .await
        .expect("the append returns")
        .expect("the append task ran")
        .expect_err("the stored row does not scan");
    assert_eq!(
        error.to_string(),
        format!("read event 1 after duplicate insert: {}", wrong_type(0))
    );
    assert_driver_side(&error);
}
