//! The store's append: one connection from its source, the statement
//! through its cache (slice E2b).

use std::time::Duration;

use deadpool_postgres::{Manager, Pool, Runtime};
use tokio_postgres::NoTls;

use super::{AppendTable, WAIT, fixed_now, sequence_of, test_event};
use crate::PostgresStore;
use crate::database_tests::cluster_config;

/// A pool of `size` connections to the run's cluster, whose wait for a
/// connection has the tests' deadline.
pub(super) fn pool_of(size: usize) -> Pool {
    Pool::builder(Manager::new(cluster_config(), NoTls))
        .max_size(size)
        .wait_timeout(Some(WAIT))
        .runtime(Runtime::Tokio1)
        .build()
        .expect("build a pool")
}

/// A store on `table`'s table, on a pool of `size` connections, and the
/// pool, which the store shares.
pub(super) fn store_of(table: &AppendTable, size: usize) -> (PostgresStore, Pool) {
    let pool = pool_of(size);
    let store = PostgresStore::from_source(
        pool.clone(),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    );
    (store, pool)
}

// Go: TestAppendRetry_GivenAPoolOfOneConnection_WhenASequenceIsTaken_ThenTheRetrySucceedsWithoutWaitingForASecondConnection
// (append_sequence_retry_test.go). Go's store is not started; this store
// has no reader.
#[tokio::test]
async fn given_a_pool_of_one_connection_when_a_sequence_is_taken_then_the_retry_succeeds_without_waiting_for_a_second_connection()
 {
    // Given
    let table = AppendTable::new("test_events_pool_").await;
    let (store, _) = store_of(&table, 1);
    let next = table.next_identity_value().await;
    table.insert_gap_marker(next).await;
    // 2 s is Go's bound: the append takes milliseconds, and a deadlock on
    // the pool's only connection must fail here.
    let deadline = Duration::from_secs(2);

    // When
    let appended = tokio::time::timeout(
        deadline,
        store.append_batch(&[test_event("writer", "single connection")], &fixed_now),
    )
    .await
    .expect("the append returns within 2 s")
    .expect("the append succeeds");

    // Then
    assert_eq!(appended.seqs, [next + 1]);
    assert!(appended.notify_failure.is_none());
}

// No Go test: database/sql takes a connection inside each statement, and
// Go's runAppendStatement returns for an empty batch before it runs one.
// A source that gives no connection fails a batch with its error, and an
// empty batch takes none.
#[tokio::test]
async fn given_a_source_that_gives_no_connection_then_a_batch_fails_and_an_empty_batch_succeeds() {
    // Given: a socket directory with no server listening on this port
    let table = AppendTable::new("test_events_unreachable_").await;
    let mut config = cluster_config();
    config.port(1);
    let pool = Pool::builder(Manager::new(config.clone(), NoTls))
        .max_size(1)
        .wait_timeout(Some(WAIT))
        .runtime(Runtime::Tokio1)
        .build()
        .expect("build a pool");
    let store =
        PostgresStore::from_source(pool, config, tokio_postgres::NoTls, table.table.clone());

    // When
    let empty = store.append_batch(&[], &fixed_now).await;
    let refused = store
        .append_batch(&[test_event("unreachable", "quote")], &fixed_now)
        .await;

    // Then
    let empty = empty.expect("an empty batch takes no connection");
    assert!(empty.seqs.is_empty());
    assert!(empty.notify_failure.is_none());
    let error = refused.expect_err("no connection");
    assert!(
        error.to_string().starts_with("take a connection: "),
        "{error}"
    );
    let source = std::error::Error::source(&error).expect("the pool's error");
    assert!(
        source
            .downcast_ref::<deadpool_postgres::PoolError>()
            .is_some(),
        "{source:?}"
    );
    assert!(table.rows().await.is_empty());
}

// Go: the identity sequence's name is read once and kept
// (`Store.identitySequenceName`, sequence_taken.go), here by the store
// across its appends. A sequence renamed after the first append is still
// written by its first name, so the second append fails naming it; a store
// that read the name again would succeed.
#[tokio::test]
async fn given_a_store_that_has_appended_when_its_sequence_is_renamed_then_the_next_append_uses_the_name_it_kept()
 {
    // Given
    let table = AppendTable::new("test_events_kept_").await;
    let (store, _) = store_of(&table, 1);
    store
        .append_batch(&[test_event("first", "quote")], &fixed_now)
        .await
        .expect("the first append");
    let sequence = sequence_of(&table.client, &table.table).await;
    table
        .client
        .batch_execute(&format!(
            "ALTER SEQUENCE {sequence} RENAME TO {}_renamed",
            table.table
        ))
        .await
        .expect("rename the sequence");

    // When
    let error = store
        .append_batch(&[test_event("second", "quote")], &fixed_now)
        .await
        .expect_err("the kept name is gone");

    // Then
    let unqualified = sequence.rsplit('.').next().unwrap_or(&sequence);
    assert!(error.to_string().contains(unqualified), "{error}");
}
