//! What a dropped append leaves behind. No Go test: a Go call cannot be
//! abandoned between two awaits (`PLAN.md`, section 8, "Cancellation by
//! drop"). Each test holds the append at one await by making the server
//! wait on a lock another session holds, drops the future there (by
//! aborting its task), lets the lock go, and reads what is stored.
//!
//! The awaits of an append that reaches the server are: the identity
//! sequence read (first append only), the statement's prepare, its run,
//! the reads that classify a failure or report a repeated key, and the
//! notification. The reads change nothing, so a drop at one leaves nothing
//! to see; the three tests below drop at the prepare, the run and the
//! notification.

use std::sync::Arc;
use std::time::Instant;

use tokio_postgres::{Client, Transaction};

use super::{AppendTable, WAIT, test_event};
use crate::append::{AppendError, Duplicate};
use crate::database_tests::{connect, fresh_table_name};

/// An insert of `id`'s key, as Go's `postgresSequenceControl.HoldAppend`
/// makes one, in a transaction left open: an append of the same key waits
/// on it.
pub(super) async fn hold_insert<'a>(
    holder: &'a mut Client,
    table: &str,
    id: &str,
) -> Transaction<'a> {
    let held = holder.transaction().await.expect("begin");
    held.execute(
        &format!(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ($1, 'default', NOW(), 'test_event_v1', 'order', 'order-1', 'batch-tests', $2::text::jsonb)"
        ),
        &[&id, &r#"{"message": "same payload"}"#],
    )
    .await
    .expect("hold an insert");
    held
}

/// Waits, at most [`WAIT`], until a backend is waiting on a lock while
/// running a statement that mentions `table`, and returns that statement's
/// text. It looks on a connection of its own: the append's connection is
/// busy with the statement that waits.
pub(super) async fn await_lock_wait(table: &str) -> String {
    let client = connect().await;
    let deadline = Instant::now() + WAIT;
    loop {
        let waiting = client
            .query_opt(
                "SELECT query FROM pg_stat_activity
                 WHERE wait_event_type = 'Lock' AND pid <> pg_backend_pid()
                 AND position($1 IN query) > 0",
                &[&table],
            )
            .await
            .expect("read pg_stat_activity");
        if let Some(row) = waiting {
            return row.get(0);
        }
        assert!(
            Instant::now() < deadline,
            "nothing waited on a lock within {WAIT:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// Spawns an append of `event` on `table`.
fn spawn_append(
    table: &Arc<AppendTable>,
    id: &str,
) -> tokio::task::JoinHandle<Result<crate::append::Appended, AppendError>> {
    let appending = Arc::clone(table);
    let event = test_event(id, "same payload");
    tokio::spawn(async move { appending.append(&[event]).await })
}

/// Aborts `append` and checks it had not finished.
async fn drop_append(
    append: tokio::task::JoinHandle<Result<crate::append::Appended, AppendError>>,
) {
    append.abort();
    let ended = append.await.expect_err("the append was still waiting");
    assert!(ended.is_cancelled());
}

// No Go test. The statement reached the server and waits there on another
// session's insert of the same key. The append is dropped; the other
// session rolls back, so the statement goes on, inserts and commits,
// although no caller saw its answer. An identical append made again finds
// it and reports it as a duplicate with its sequence.
#[tokio::test]
async fn given_an_append_dropped_while_its_statement_runs_when_retried_then_the_stored_event_is_reported()
 {
    // Given
    let table = Arc::new(AppendTable::new("drop_run_").await);
    let mut holder = connect().await;
    let held = hold_insert(&mut holder, &table.table, "dropped").await;
    let append = spawn_append(&table, "dropped");
    let waiting = await_lock_wait(&table.table).await;
    assert!(waiting.starts_with("\n\t\tWITH input"), "{waiting:?}");

    // When
    drop_append(append).await;
    held.rollback().await.expect("roll the held insert back");

    // Then
    let stored = await_row(&table, "dropped").await;
    let retry = table.append(&[test_event("dropped", "same payload")]).await;
    assert!(
        matches!(
            retry,
            Err(AppendError::Duplicate(Duplicate::EventAlreadyExists { sequence })) if sequence == stored
        ),
        "{retry:?}"
    );
}

/// The sequence of the row stored under `id`, once it is there, waiting at
/// most [`WAIT`].
async fn await_row(table: &AppendTable, id: &str) -> i64 {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(row) = table.rows().await.into_iter().find(|row| row.id == id) {
            return row.seq;
        }
        assert!(Instant::now() < deadline, "no row {id} within {WAIT:?}");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

// No Go test. The statement's prepare waits on another session's ACCESS
// EXCLUSIVE lock on the table. The append is dropped there; the lock is
// let go. The driver had sent only the prepare, so nothing ran: no row is
// stored, no identity value is taken, and the client appends again.
#[tokio::test]
async fn given_an_append_dropped_while_its_statement_is_prepared_then_nothing_is_stored() {
    // Given: the identity sequence's name already read, so the next await
    // to reach the server is the prepare
    let table = Arc::new(AppendTable::new("drop_prepare_").await);
    table.append_seqs(&[test_event("first", "first")]).await;
    let next = table.next_identity_value().await;
    let mut locker = connect().await;
    let locking = locker.transaction().await.expect("begin");
    locking
        .batch_execute(&format!(
            "LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
            table.table
        ))
        .await
        .expect("lock the table");
    let append = spawn_append(&table, "dropped");
    let waiting = await_lock_wait(&table.table).await;
    assert!(waiting.starts_with("\n\t\tWITH input"), "{waiting:?}");

    // When
    drop_append(append).await;
    locking.rollback().await.expect("let the lock go");

    // Then
    let seqs = table.append_seqs(&[test_event("after", "after")]).await;
    assert_eq!(
        seqs,
        vec![next],
        "the dropped append took no identity value"
    );
    let ids: Vec<String> = table.rows().await.into_iter().map(|row| row.id).collect();
    assert_eq!(ids, ["first", "after"]);
}

// No Go test. The statement committed and the notification waits: the
// table's channel name resolves, through the search path, to a pg_notify
// that waits on an advisory lock another session holds. The append is
// dropped there. Its event stands, and an identical append made again
// reports it with its sequence.
#[tokio::test]
async fn given_an_append_dropped_while_it_notifies_then_its_event_stands() {
    // Given
    let mut table = AppendTable::new("drop_notify_").await;
    let key = getrandom::u64().expect("random bits") >> 1;
    let schema = fresh_table_name("notify_wait_");
    table
        .client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema};
             CREATE FUNCTION {schema}.pg_notify(channel text, payload text) RETURNS void
                 LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_lock({key}); END $$;
             SET search_path TO {schema}, public, pg_catalog"
        ))
        .await
        .expect("shadow pg_notify");
    table.catalogue = crate::append::AppendCatalogue::default();
    let table = Arc::new(table);
    let locker = connect().await;
    locker
        .execute(
            "SELECT pg_advisory_lock($1)",
            &[&i64::try_from(key).expect("63 bits")],
        )
        .await
        .expect("take the advisory lock");
    let append = spawn_append(&table, "notified");
    let waiting = await_lock_wait("pg_notify").await;
    assert_eq!(waiting, "SELECT pg_notify($1, $2)");

    // When
    drop_append(append).await;
    drop(locker);

    // Then
    let stored = await_row(&table, "notified").await;
    let retry = table
        .append(&[test_event("notified", "same payload")])
        .await;
    assert!(
        matches!(
            retry,
            Err(AppendError::Duplicate(Duplicate::EventAlreadyExists { sequence })) if sequence == stored
        ),
        "{retry:?}"
    );
}
