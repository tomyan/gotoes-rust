//! A read whose future is dropped while its statement waits on a lock.
//! Go: the `GetEventBySeq`, `WaitForSequence` and `QueryEvents` cases of
//! `TestStoreCall_GivenAStatementBlockedOnALock_WhenTheContextEnds_ReturnsTheContextError`
//! (`context_error_test.go`), as decision 7 restates them: a dropped
//! future returns nothing, and once the lock is released the store reads
//! again on a new call. What the dropped statement leaves is `TIDY.md`,
//! "2026-12-05, slice E3", item 2.

use gotoes::{EventStore, QueryOptions};

use super::{ReadTable, WAIT, WINDOW, ids_of};
use crate::database_tests::{connect, poll_next};

/// A client holding the table's lock until it commits.
async fn lock(table: &ReadTable) -> tokio_postgres::Client {
    let holder = connect().await;
    holder
        .batch_execute(&format!(
            "BEGIN; LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
            table.table
        ))
        .await
        .expect("lock the table");
    holder
}

// Go: the GetEventBySeq, WaitForSequence and QueryEvents cases of
// TestStoreCall_GivenAStatementBlockedOnALock_WhenTheContextEnds_ReturnsTheContextError
#[tokio::test]
async fn given_reads_blocked_on_a_lock_when_their_deadline_passes_then_they_end_and_the_store_reads_again()
 {
    let table = ReadTable::new().await;
    let stored = table.append("before").await;
    let holder = lock(&table).await;
    let by_seq = tokio::time::timeout(WINDOW, table.store.event_by_seq(stored)).await;
    assert!(by_seq.is_err(), "event_by_seq did not wait on the lock");
    let wait = tokio::time::timeout(WINDOW, table.store.wait_for_sequence(stored)).await;
    assert!(wait.is_err(), "wait_for_sequence did not wait on the lock");
    let mut stream = table
        .store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert!(
        tokio::time::timeout(WINDOW, poll_next(&mut stream))
            .await
            .is_err(),
        "the query did not wait"
    );
    drop(stream);
    holder
        .batch_execute("COMMIT")
        .await
        .expect("release the lock");
    let read = tokio::time::timeout(WAIT, table.store.event_by_seq(stored)).await;
    assert_eq!(read.expect("in time").expect("found").metadata.id, "before");
    table
        .store
        .wait_for_sequence(stored)
        .await
        .expect("visible");
    assert_eq!(
        ids_of(&table.store, Vec::new(), QueryOptions::default()).await,
        ["before"]
    );
}
