//! The running reader after a failure it can recover from: it backs off,
//! tries again and delivers, and a later failure backs off from the start
//! again.

use std::time::Duration;

use gotoes::{EventStore, Start};
use tokio::time::Instant;

use super::{DELIVERY, LiveTable, WINDOW, live, poll_next, start};
use crate::database_tests::cluster_config;
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;

/// How long after the held append commits the stream may take to deliver
/// it: the reader's fill was refused about [`WINDOW`] before, and it tries
/// again 1 s after that (Go's `readerRetryFirst`); a second back-off of the
/// same problem, 2 s, would come after this.
const AFTER_FIRST_BACK_OFF: Duration = Duration::from_millis(1400);

// Go: handleReadFailure and readerProblem (shared_reader_failure.go): a
// fill refused as a write (25006) while the reader runs is recoverable;
// the reader tries again after 1 s and delivers. A success ends the
// problem, so a second refusal is also tried again after 1 s, not 2 s.
#[tokio::test]
async fn given_a_refused_fill_while_running_then_the_reader_tries_again_after_1_s_each_time() {
    let table = LiveTable::new().await;
    let store = read_only_store(&table);
    start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    for round in 0..2_i64 {
        let held = hold(&table.table, &format!("held-{round}"), "delivery-1").await;
        insert_later(&table, &format!("later-{round}")).await;
        // The reader's fill of the held sequence is refused within a poll.
        tokio::time::sleep(WINDOW).await;
        held.commit().await;
        let committed = Instant::now();
        for expected in [2 * round + 1, 2 * round + 2] {
            assert_eq!(
                next_within(&mut stream, AFTER_FIRST_BACK_OFF).await,
                seq(expected)
            );
        }
        assert!(committed.elapsed() < AFTER_FIRST_BACK_OFF);
    }
}

/// A store on `table` whose connections are read-only, so that every fill
/// it tries is refused (25006), and whose `LISTEN` connection is not.
fn read_only_store(table: &LiveTable) -> crate::PostgresStore {
    let mut read_only = cluster_config();
    read_only.options("-c default_transaction_read_only=on");
    let pool = deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(
        read_only,
        tokio_postgres::NoTls,
    ))
    .max_size(4)
    .runtime(deadpool_postgres::Runtime::Tokio1)
    .build()
    .expect("build a pool");
    crate::PostgresStore::from_source(
        pool,
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
}

/// Inserts a row through a writable connection of the test's.
async fn insert_later(table: &LiveTable, id: &str) {
    table
        .execute(&format!(
            "INSERT INTO {{table}} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             VALUES ('{id}', 'default', now(), 'quote_received_v1', 'delivery', 'd1', 'quotes', '{{}}')"
        ))
        .await;
}

/// The sequence of `stream`'s next event, which must come within `wait`.
async fn next_within(stream: &mut crate::QueryStream, wait: Duration) -> gotoes::Seq {
    tokio::time::timeout(wait, poll_next(stream))
        .await
        .expect("an event in time")
        .expect("the stream has not ended")
        .expect("an event")
        .event
        .metadata
        .seq
}

// Go: readerProblem.record's `progressed` (shared_reader_failure.go): two
// refusals in a row with no progress wait 1 s and then 2 s; a refusal
// that came after the advance moved the watermark waits 1 s again.
#[tokio::test]
async fn given_refusals_with_and_without_progress_then_only_progress_starts_the_back_off_again() {
    let table = LiveTable::new().await;
    let store = read_only_store(&table);
    start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    let first_hold = hold(&table.table, "held-1", "delivery-1").await;
    insert_later(&table, "later-1").await;
    // Refused within a poll, and again at 1 s: the next try is at 3 s.
    tokio::time::sleep(Duration::from_millis(1400)).await;
    first_hold.commit().await;
    let second_hold = hold(&table.table, "held-2", "delivery-1").await;
    insert_later(&table, "later-2").await;
    let committed = Instant::now();
    assert_eq!(
        next_within(&mut stream, Duration::from_secs(3)).await,
        seq(1)
    );
    assert!(
        committed.elapsed() > Duration::from_millis(1200),
        "the second refusal waits 2 s"
    );
    assert_eq!(next_within(&mut stream, DELIVERY).await, seq(2));
    // That try moved the watermark to 2 and was refused at 3: 1 s again.
    second_hold.commit().await;
    let committed = Instant::now();
    assert_eq!(next_within(&mut stream, AFTER_FIRST_BACK_OFF).await, seq(3));
    assert!(committed.elapsed() < AFTER_FIRST_BACK_OFF);
}
