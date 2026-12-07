//! The running reader after a failure it can recover from: it backs off,
//! tries again and delivers, and a later failure backs off from the start
//! again.

use std::time::Duration;

use gotoes::{EventStore, Start};
use tokio::time::Instant;

use super::{LiveTable, WINDOW, live, poll_next, start};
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
    let store = crate::PostgresStore::from_source(
        pool,
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    );
    start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    for round in 0..2_i64 {
        let held = hold(&table.table, &format!("held-{round}"), "delivery-1").await;
        // A row above it, through a writable connection of the test's.
        table
            .execute(&format!(
                "INSERT INTO {{table}} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                 VALUES ('later-{round}', 'default', now(), 'quote_received_v1', 'delivery', 'd1', 'quotes', '{{}}')"
            ))
            .await;
        // The reader's fill of the held sequence is refused within a poll.
        tokio::time::sleep(WINDOW).await;
        held.commit().await;
        let committed = Instant::now();
        for expected in [2 * round + 1, 2 * round + 2] {
            let event = tokio::time::timeout(AFTER_FIRST_BACK_OFF, poll_next(&mut stream))
                .await
                .unwrap_or_else(|_| panic!("sequence {expected} in round {round}"))
                .expect("the stream has not ended")
                .expect("an event");
            assert_eq!(event.event.metadata.seq, seq(expected));
        }
        assert!(committed.elapsed() < AFTER_FIRST_BACK_OFF);
    }
}
