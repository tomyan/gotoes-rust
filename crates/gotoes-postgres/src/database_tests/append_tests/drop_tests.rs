//! What a dropped append leaves behind. No Go test: a Go call cannot be
//! abandoned between two awaits (`PLAN.md`, section 8, "Cancellation by
//! drop"). Each test holds the append at one await by making the server
//! wait on a lock another session holds, drops the future there (by
//! aborting its task), lets the lock go, and reads what is stored.
//!
//! An append reaches the server at one await for each statement it runs:
//! the identity sequence read (until the name is kept), the append
//! statement, the primary key read and the stored-event reads that
//! classify a failure or report a repeated key, and the notification. Each
//! statement is sent whole as the unnamed statement, in one message, so it
//! runs to its end on the server whether or not its future is still there.
//! The tests here drop at the append statement and at the notification;
//! `drop_read_tests.rs` drops at each of the reads. Every one of them also
//! checks that the append's connection is left with no prepared statement.
//! That check can fail only where the drop lands while the statement is
//! parsed: the append statement and the stored-event reads, whose parse
//! waits on a table lock. The identity sequence read, the primary key read
//! and the notification cannot be held there, so `unnamed_tests.rs` checks
//! that they run as the unnamed statement.

use std::sync::Arc;
use std::time::Instant;

use tokio_postgres::{Client, GenericClient, SimpleQueryMessage, Transaction};

use super::{AppendTable, WAIT, test_event};
use crate::TableName;
use crate::append::{AppendError, Duplicate};
use crate::database_tests::{connect, fresh_table_name};

/// An insert of `id`'s key, as Go's `postgresSequenceControl.HoldAppend`
/// makes one, in a transaction left open: an append of the same key waits
/// on it.
pub(super) async fn hold_insert<'a>(
    holder: &'a mut Client,
    table: &TableName,
    id: &str,
) -> Transaction<'a> {
    let held = holder.transaction().await.expect("begin");
    insert_stored(
        &held,
        table,
        id,
        "test_event_v1",
        r#"{"message": "same payload"}"#,
    )
    .await;
    held
}

/// Inserts an event under `id`'s key of `test_event`'s aggregate, with
/// `schema_type` and the JSON text `data`.
pub(super) async fn insert_stored(
    client: &impl GenericClient,
    table: &TableName,
    id: &str,
    schema_type: &str,
    data: &str,
) {
    client
        .execute(
            &format!(
                "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                 VALUES ($1, 'default', NOW(), $2, 'order', 'order-1', 'batch-tests', $3::text::jsonb)"
            ),
            &[&id, &schema_type, &data],
        )
        .await
        .expect("insert an event");
}

/// Waits, at most [`WAIT`], until a backend is waiting on a lock while
/// running a statement that mentions `table`, and returns that statement's
/// text. It looks on a connection of its own: the append's connection is
/// busy with the statement that waits. Only client backends count:
/// autovacuum's query text names the table too, and it can wait on the
/// same lock before the append's statement has reached the server.
pub(super) async fn await_lock_wait(table: &str) -> String {
    await_lock_wait_in(table, table).await
}

/// As [`await_lock_wait`], for a statement that mentions both `table` and
/// `text`: tests run at once on one cluster, so `text` alone may match
/// another test's statement.
pub(super) async fn await_lock_wait_in(table: &str, text: &str) -> String {
    await_waiting(
        "position($1 IN query) > 0 AND position($2 IN query) > 0",
        &[&table, &text],
    )
    .await
}

/// The process id of `client`'s session on the server, read by a simple
/// query, which prepares nothing.
pub(super) async fn backend_pid(client: &Client) -> i32 {
    let messages = client
        .simple_query("SELECT pg_backend_pid()")
        .await
        .expect("read the backend's process id");
    messages
        .iter()
        .find_map(|message| match message {
            SimpleQueryMessage::Row(row) => row.get(0),
            _ => None,
        })
        .expect("a row")
        .parse()
        .expect("a process id")
}

/// As [`await_lock_wait`], for the statement of the session `pid`. A
/// statement whose text holds no table name, such as a call of a function
/// that takes the table as an argument, cannot be told from another
/// test's by its text: matched by the function's name, another session's
/// statement that names it and waits on a lock of its own was taken for
/// the append's, or made a second row, on which `query_opt` fails
/// (`TIDY.md` "2026-12-08, slice T17").
pub(super) async fn await_lock_wait_of(pid: i32) -> String {
    await_waiting("pid = $1", &[&pid]).await
}

/// The statement of the one client backend, other than this one, that
/// waits on a lock and meets `condition` on `parameters`, within [`WAIT`].
async fn await_waiting(
    condition: &str,
    parameters: &[&(dyn tokio_postgres::types::ToSql + Sync)],
) -> String {
    let client = connect().await;
    let deadline = Instant::now() + WAIT;
    let query = format!(
        "SELECT query FROM pg_stat_activity
         WHERE wait_event_type = 'Lock' AND pid <> pg_backend_pid()
         AND backend_type = 'client backend' AND {condition}"
    );
    loop {
        let waiting = client
            .query_opt(&query, parameters)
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

/// The prepared statements the server holds for `client`'s session, read
/// by a simple query, which prepares none. The client sends its messages
/// in order, so this runs after every statement sent before it has ended.
pub(super) async fn prepared_statements(client: &Client) -> Vec<String> {
    client
        .simple_query("SELECT name || ': ' || statement FROM pg_prepared_statements")
        .await
        .expect("read pg_prepared_statements")
        .into_iter()
        .filter_map(|message| match message {
            SimpleQueryMessage::Row(row) => row.get(0).map(str::to_owned),
            _ => None,
        })
        .collect()
}

/// A table whose client resolves `function`, through its search path, to
/// a function of the same arguments that first waits on an advisory lock
/// and then does what `pg_catalog`'s does. The returned client holds
/// the lock until it is dropped.
pub(super) async fn table_whose_function_waits(
    prefix: &str,
    function: &str,
    arguments: &str,
    returns: &str,
) -> (AppendTable, tokio_postgres::Client) {
    let table = AppendTable::new(prefix).await;
    let key = getrandom::u64().expect("random bits") >> 1;
    let schema = fresh_table_name(prefix);
    let parameters: Vec<String> = (1..=arguments.split(',').count())
        .map(|n| format!("${n}"))
        .collect();
    let call = format!("pg_catalog.{function}({})", parameters.join(", "));
    let call = if returns == "void" {
        format!("PERFORM {call}; RETURN;")
    } else {
        format!("RETURN {call};")
    };
    table
        .client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema};
             CREATE FUNCTION {schema}.{function}({arguments}) RETURNS {returns}
                 LANGUAGE plpgsql AS $$ BEGIN
                     PERFORM pg_advisory_lock({key});
                     PERFORM pg_advisory_unlock({key});
                     {call}
                 END $$;
             SET search_path TO {schema}, public, pg_catalog"
        ))
        .await
        .expect("shadow the function");
    let locker = connect().await;
    locker
        .execute(
            "SELECT pg_advisory_lock($1)",
            &[&i64::try_from(key).expect("63 bits")],
        )
        .await
        .expect("take the advisory lock");
    (table, locker)
}

/// Spawns an append of `event` on `table`.
pub(super) fn spawn_append(
    table: &Arc<AppendTable>,
    id: &str,
) -> tokio::task::JoinHandle<Result<crate::append::Appended, AppendError>> {
    let appending = Arc::clone(table);
    let event = test_event(id, "same payload");
    tokio::spawn(async move { appending.append(&[event]).await })
}

/// Aborts `append` and checks it had not finished.
pub(super) async fn drop_append(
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
    let waiting = await_lock_wait(table.table.as_str()).await;
    assert!(waiting.starts_with("\n\t\tWITH input"), "{waiting:?}");

    // When
    drop_append(append).await;
    held.rollback().await.expect("roll the held insert back");

    // Then
    let stored = await_row(&table, "dropped").await;
    assert_eq!(
        prepared_statements(&table.client).await,
        Vec::<String>::new()
    );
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
pub(super) async fn await_row(table: &AppendTable, id: &str) -> i64 {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(row) = table.rows().await.into_iter().find(|row| row.id == id) {
            return row.seq;
        }
        assert!(Instant::now() < deadline, "no row {id} within {WAIT:?}");
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

// No Go test. The statement waits, before it is parsed, on another
// session's ACCESS EXCLUSIVE lock on the table. The append is dropped
// there; the lock is let go. The whole statement had been sent, so it runs
// then: the event is stored, with the identity value it takes then, and
// no prepared statement is left on the connection. Go differs: lib/pq
// sends only the parse at this point, and a call whose context ends here
// (or while the statement runs) is cancelled by lib/pq's cancel request
// (57014), so nothing is stored. The store settles this with
// `withContextError` in slice E2c (its `MAPPING.md` row, and `PLAN.md`
// section 8); `TIDY.md`, 2026-12-02, slice E2a, item 10.
#[tokio::test]
async fn given_an_append_dropped_while_its_statement_waits_to_be_parsed_then_it_is_stored_when_the_lock_goes()
 {
    // Given: the identity sequence's name already read, so the next
    // statement the append sends is the append statement
    let table = Arc::new(AppendTable::new("drop_parse_").await);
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
    let waiting = await_lock_wait(table.table.as_str()).await;
    assert!(waiting.starts_with("\n\t\tWITH input"), "{waiting:?}");

    // When
    drop_append(append).await;
    locking.rollback().await.expect("let the lock go");

    // Then
    assert_eq!(await_row(&table, "dropped").await, next);
    assert_eq!(
        prepared_statements(&table.client).await,
        Vec::<String>::new()
    );
}

// No Go test. The statement committed and the notification waits:
// `pg_notify` resolves, through the search path, to one that waits on an
// advisory lock another session holds. The append is
// dropped there. Its event stands, and an identical append made again
// reports it with its sequence.
#[tokio::test]
async fn given_an_append_dropped_while_it_notifies_then_its_event_stands() {
    // Given
    let (table, locker) =
        table_whose_function_waits("drop_notify_", "pg_notify", "text, text", "void").await;
    let table = Arc::new(table);
    let pid = backend_pid(&table.client).await;
    let append = spawn_append(&table, "notified");
    let waiting = await_lock_wait_of(pid).await;
    assert_eq!(waiting, "SELECT pg_notify($1, $2)");

    // When
    drop_append(append).await;
    drop(locker);

    // Then
    let stored = await_row(&table, "notified").await;
    assert_eq!(
        prepared_statements(&table.client).await,
        Vec::<String>::new()
    );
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
