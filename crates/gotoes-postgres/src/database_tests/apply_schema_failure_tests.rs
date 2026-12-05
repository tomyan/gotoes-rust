//! How `apply_schema` reports a failure of each step of the retired-column
//! migration: Go's context for the step, the server's message, and the
//! driver's error as the source. No Go test covers these steps; Go's text is
//! in `retired_columns.go`. The tests come from the test adversary's review
//! of slice E1 (`reviews/E1/adversary.md`).

use std::error::Error;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::UnixStream;
use tokio_postgres::NoTls;
use tokio_postgres::error::SqlState;

use super::{applied_table, cluster_config, connect, required_env};
use gotoes::{StoreError, StoreErrorKind};

use crate::{ApplySchemaError, Error as CrateError, TableName, apply_schema};

/// Asserts that `error` is none of Go's sentinels, alone and in the
/// crate's error, as no error of `ApplySchema` is in Go (slice I5b).
pub(super) fn assert_kind_other(error: ApplySchemaError) {
    assert_eq!(error.kind(), StoreErrorKind::Other, "{error:?}");
    assert!(!error.is_store_closed() && !error.is_event_already_exists());
    let error = CrateError::from(error);
    assert_eq!(error.kind(), StoreErrorKind::Other, "{error:?}");
}

/// The driver's error under `error`, which must be there.
fn driver_error(error: &ApplySchemaError) -> &tokio_postgres::Error {
    error
        .source()
        .and_then(|source| source.downcast_ref::<tokio_postgres::Error>())
        .expect("the driver's error as the source")
}

// No Go test. Another session reads the table and so holds ACCESS SHARE on
// it until the end of the test. The ACCESS EXCLUSIVE lock Go takes first
// conflicts with it, so the wait ends at the lock step, under that step's
// context. Without the lock, or with a weaker one, it would end at the
// ALTER, under "drop retired columns".
#[tokio::test]
async fn given_another_session_reading_the_table_when_applied_then_the_lock_step_times_out() {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "lock_").await;
    let mut reader = connect().await;
    let reading = reader.transaction().await.expect("begin");
    reading
        .batch_execute(&format!("SELECT count(*) FROM {table}"))
        .await
        .expect("read the table");
    // The reader never lets go, so any timeout ends the wait at the lock;
    // 100 ms keeps the test short and is far above the 2 ms after which the
    // E0 driver check saw a 1 ms lock timeout reported (FACTORY.md, "Tests
    // that need PostgreSQL").
    client
        .batch_execute("SET lock_timeout = '100ms'")
        .await
        .expect("set the lock timeout");

    // When
    let error = apply_schema(&mut client, &table)
        .await
        .expect_err("the lock times out");

    // Then
    assert_eq!(
        error.to_string(),
        "lock events table for retired column migration: canceling statement due to lock timeout"
    );
    assert!(
        matches!(
            error,
            ApplySchemaError::LockForRetiredColumnMigration { .. }
        ),
        "{error:?}"
    );
    assert_eq!(
        driver_error(&error).code(),
        Some(&SqlState::LOCK_NOT_AVAILABLE)
    );
    drop(reading);
    assert_kind_other(error);
}

// No Go test. A view selects the retired column, so dropping the column
// fails, and apply_schema reports it under the drop step's context and
// keeps the column.
#[tokio::test]
async fn given_a_view_on_the_retired_column_when_applied_then_the_drop_step_fails() {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "view_").await;
    client
        .batch_execute(&format!(
            "ALTER TABLE {table} ADD COLUMN erasure_on_newer_aggregate_event BOOLEAN DEFAULT FALSE;
             CREATE VIEW {table}_quotes AS SELECT erasure_on_newer_aggregate_event FROM {table}"
        ))
        .await
        .expect("add the column and a view on it");

    // When
    let error = apply_schema(&mut client, &table)
        .await
        .expect_err("the column cannot be dropped");

    // Then
    assert_eq!(
        error.to_string(),
        format!(
            "drop retired columns: cannot drop column erasure_on_newer_aggregate_event \
             of table {table} because other objects depend on it"
        )
    );
    assert!(
        matches!(error, ApplySchemaError::DropRetiredColumns { .. }),
        "{error:?}"
    );
    assert_eq!(
        driver_error(&error).code(),
        Some(&SqlState::DEPENDENT_OBJECTS_STILL_EXIST)
    );
    assert_kind_other(error);
}

/// An event trigger that, when the test's table is altered, inserts into a
/// guard table whose deferred constraint trigger refuses the row, so the
/// transaction fails at COMMIT. The trigger acts only on `table`.
fn commit_refusal(table: &TableName) -> String {
    format!(
        "CREATE TABLE {table}_guard (id int);
         CREATE FUNCTION {table}_refuse() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'quote guard refused'; END $$;
         CREATE CONSTRAINT TRIGGER {table}_deferred AFTER INSERT ON {table}_guard
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION {table}_refuse();
         CREATE FUNCTION {table}_on_alter() RETURNS event_trigger LANGUAGE plpgsql AS $$
         BEGIN
             IF EXISTS (SELECT 1 FROM pg_event_trigger_ddl_commands() c
                        WHERE c.object_identity = 'public.{table}') THEN
                 INSERT INTO {table}_guard VALUES (1);
             END IF;
         END $$;
         CREATE EVENT TRIGGER {table}_altered ON ddl_command_end WHEN TAG IN ('ALTER TABLE')
             EXECUTE FUNCTION {table}_on_alter()"
    )
}

// No Go test. The commit of the retired-column migration fails, and
// apply_schema reports it under the commit step's context. The event
// trigger applies to the whole database, so it is dropped before the
// assertions; until then it acts only on this test's table.
#[tokio::test]
async fn given_a_commit_the_database_refuses_when_applied_then_the_commit_step_fails() {
    // Given
    let mut client = connect().await;
    let table = applied_table(&mut client, "commit_").await;
    client
        .batch_execute(&commit_refusal(&table))
        .await
        .expect("make the commit fail");

    // When
    let result = apply_schema(&mut client, &table).await;

    // Then
    client
        .batch_execute(&format!("DROP EVENT TRIGGER {table}_altered"))
        .await
        .expect("drop the event trigger");
    let error = result.expect_err("the commit is refused");
    assert_eq!(
        error.to_string(),
        "commit retired column migration: quote guard refused"
    );
    assert!(
        matches!(error, ApplySchemaError::CommitRetiredColumnMigration { .. }),
        "{error:?}"
    );
    assert_eq!(
        driver_error(&error).code(),
        Some(&SqlState::RAISE_EXCEPTION)
    );
    assert_kind_other(error);
}

/// A Unix socket to the run's cluster whose writes fail once one holds
/// `refused`, and pass through otherwise.
struct RefusingWrites {
    socket: UnixStream,
    refused: &'static [u8],
}

impl AsyncRead for RefusingWrites {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_read(context, buffer)
    }
}

impl AsyncWrite for RefusingWrites {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let refused = self.refused;
        if bytes.windows(refused.len()).any(|window| window == refused) {
            return Poll::Ready(Err(io::Error::from(io::ErrorKind::BrokenPipe)));
        }
        Pin::new(&mut self.socket).poll_write(context, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.socket).poll_shutdown(context)
    }
}

/// The simple-query message with which `tokio_postgres::Client::transaction`
/// starts a transaction: the tag `Q`, the length 22, and `START
/// TRANSACTION` with its terminating zero.
const START_MESSAGE: &[u8] = b"Q\0\0\0\x16START TRANSACTION\0";

// No Go test. The connection is lost after the table is created and before
// the transaction of the retired-column migration starts, and apply_schema
// reports it under the start step's context.
#[tokio::test]
async fn given_a_connection_lost_before_the_migration_begins_when_applied_then_the_start_step_fails()
 {
    // Given
    let host = required_env("GOTOES_TEST_PGHOST");
    let port = required_env("GOTOES_TEST_PGPORT");
    let socket = UnixStream::connect(format!("{host}/.s.PGSQL.{port}"))
        .await
        .expect("connect to the run's cluster");
    let stream = RefusingWrites {
        socket,
        refused: START_MESSAGE,
    };
    let (mut client, connection) = cluster_config()
        .connect_raw(stream, NoTls)
        .await
        .expect("start up over the socket");
    tokio::spawn(connection);
    let table = super::fresh_table_name("begin_");

    // When
    let error = apply_schema(&mut client, &table)
        .await
        .expect_err("the transaction is not started");

    // Then
    assert_eq!(
        error.to_string(),
        "start retired column migration: connection closed"
    );
    assert!(
        matches!(error, ApplySchemaError::StartRetiredColumnMigration { .. }),
        "{error:?}"
    );
    assert!(driver_error(&error).is_closed());
    assert_kind_other(error);
}
