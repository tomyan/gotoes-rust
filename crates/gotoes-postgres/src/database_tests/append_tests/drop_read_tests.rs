//! What an append dropped at one of its reads leaves behind: the identity
//! sequence read, the primary key read after a unique violation, and the
//! stored-event reads for a repeated key and after a duplicate key. No Go
//! test (`drop_tests.rs` says why). A read changes nothing, so each test
//! checks that nothing is stored by the dropped append and that the
//! append's connection is left with no prepared statement: each read is
//! sent as the unnamed statement, which the next one replaces.

use std::sync::Arc;

use super::drop_tests::{
    await_lock_wait, await_lock_wait_in, await_lock_wait_of, backend_pid, drop_append, hold_insert,
    prepared_statements, spawn_append, table_whose_function_waits,
};
use super::{AppendTable, test_event};
use crate::TableName;
use crate::database_tests::connect;

// No Go test. The first append's identity sequence read waits; the append
// is dropped there. Nothing is kept or stored, and the next append reads
// the name and succeeds.
#[tokio::test]
async fn given_an_append_dropped_while_it_reads_the_identity_sequence_then_nothing_is_left() {
    // Given
    let (table, locker) = table_whose_function_waits(
        "drop_seq_read_",
        "pg_get_serial_sequence",
        "text, text",
        "text",
    )
    .await;
    let table = Arc::new(table);
    let pid = backend_pid(&table.client).await;
    let append = spawn_append(&table, "dropped");
    let waiting = await_lock_wait_of(pid).await;
    assert_eq!(waiting, "SELECT pg_get_serial_sequence($1, 'seq')");

    // When
    drop_append(append).await;
    drop(locker);

    // Then
    assert_eq!(
        prepared_statements(&table.client).await,
        Vec::<String>::new()
    );
    assert!(table.rows().await.is_empty());
    let seqs = table.append_seqs(&[test_event("after", "after")]).await;
    assert_eq!(seqs.len(), 1);
}

// No Go test. A gap marker holds the next identity value, so the statement
// fails on the primary key and the append reads the primary key's name;
// that read waits, and the append is dropped there. Only the marker is
// stored.
#[tokio::test]
async fn given_an_append_dropped_while_it_reads_the_primary_key_then_nothing_is_left() {
    // Given
    let (table, locker) =
        table_whose_function_waits("drop_key_read_", "to_regclass", "text", "regclass").await;
    let next = table.next_identity_value().await;
    table.insert_gap_marker(next).await;
    let table = Arc::new(table);
    let pid = backend_pid(&table.client).await;
    let append = spawn_append(&table, "dropped");
    let waiting = await_lock_wait_of(pid).await;
    assert!(waiting.starts_with("SELECT conname::text"), "{waiting:?}");

    // When
    drop_append(append).await;
    drop(locker);

    // Then
    assert_eq!(
        prepared_statements(&table.client).await,
        Vec::<String>::new()
    );
    let ids: Vec<String> = table.rows().await.into_iter().map(|row| row.id).collect();
    assert_eq!(ids.len(), 1);
    assert_ne!(ids[0], "dropped");
}

/// A transaction on `locker` holding `table` in ACCESS EXCLUSIVE mode.
async fn lock_table<'a>(
    locker: &'a mut tokio_postgres::Client,
    table: &TableName,
) -> tokio_postgres::Transaction<'a> {
    let locking = locker.transaction().await.expect("begin");
    locking
        .batch_execute(&format!("LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"))
        .await
        .expect("lock the table");
    locking
}

// No Go test. A batch that repeats a key reads the stored event of each
// earlier position; that read waits on another session's lock on the
// table, and the append is dropped there. Nothing is stored.
#[tokio::test]
async fn given_an_append_dropped_while_it_reads_for_a_repeated_key_then_nothing_is_left() {
    // Given
    let table = Arc::new(AppendTable::new("drop_repeat_read_").await);
    let mut locker = connect().await;
    let locking = lock_table(&mut locker, &table.table).await;
    let appending = Arc::clone(&table);
    let append = tokio::spawn(async move {
        appending
            .append(&[test_event("twice", "x"), test_event("twice", "x")])
            .await
    });
    let waiting = await_lock_wait_in(table.table.as_str(), "SELECT seq, schema_type, data").await;
    assert!(waiting.starts_with("\n\t\tSELECT seq"), "{waiting:?}");

    // When
    drop_append(append).await;
    locking.rollback().await.expect("let the lock go");

    // Then
    assert_eq!(
        prepared_statements(&table.client).await,
        Vec::<String>::new()
    );
    assert!(table.rows().await.is_empty());
}

// No Go test. Another session's insert of the batch's key commits first,
// so the statement fails on the event key and the append reads the stored
// event. That read waits on a third session's lock on the table, queued
// while the statement waited, and the append is dropped there. Only the
// other session's event is stored.
#[tokio::test]
async fn given_an_append_dropped_while_it_reads_after_a_duplicate_key_then_nothing_is_left() {
    // Given: the primary key's name kept, so the read after the duplicate
    // is the next statement
    let table = Arc::new(AppendTable::new("drop_dup_read_").await);
    table
        .catalogue
        .primary_key_name(&table.client, &table.table)
        .await
        .expect("keep the primary key's name");
    let mut holder = connect().await;
    let held = hold_insert(&mut holder, &table.table, "held").await;
    let append = spawn_append(&table, "held");
    await_lock_wait(table.table.as_str()).await;
    let locker = connect().await;
    let lock = format!("BEGIN; LOCK TABLE {} IN ACCESS EXCLUSIVE MODE", table.table);
    let locking = tokio::spawn(async move {
        locker.batch_execute(&lock).await.expect("lock the table");
        locker
    });
    await_lock_wait_in(table.table.as_str(), "ACCESS EXCLUSIVE").await;
    held.commit().await.expect("commit the held insert");
    let waiting = await_lock_wait_in(table.table.as_str(), "SELECT seq, schema_type, data").await;
    assert!(waiting.starts_with("\n\t\tSELECT seq"), "{waiting:?}");

    // When
    drop_append(append).await;
    let locker = locking.await.expect("the lock was taken");
    locker
        .batch_execute("ROLLBACK")
        .await
        .expect("let the lock go");

    // Then
    assert_eq!(
        prepared_statements(&table.client).await,
        Vec::<String>::new()
    );
    let ids: Vec<String> = table.rows().await.into_iter().map(|row| row.id).collect();
    assert_eq!(ids, ["held"]);
}
