//! The running reader after a failure it can recover from: it backs off on
//! the store's clock, tries again and delivers, and a later failure backs
//! off from the start again. The store runs on a manual clock, which each
//! test advances past the back-off once the reader has asked for it.

use std::time::Duration;

use gotoes::{EventStore, Start};
use gotoes_testkit::ManualClock;

use super::{DELIVERY, LiveTable, back_offs, live, poll_next, quiet, start};
use crate::database_tests::cluster_config;
use crate::database_tests::read_tests::hold;
use crate::fixture_tests::seq;

const ONE_S: Duration = Duration::from_secs(1);
const TWO_S: Duration = Duration::from_secs(2);

// Go: handleReadFailure and readerProblem (shared_reader_failure.go): a
// fill refused as a write (25006) while the reader runs is recoverable;
// the reader tries again after 1 s and delivers. A success ends the
// problem, so a second refusal is also tried again after 1 s, not 2 s.
#[tokio::test]
async fn given_a_refused_fill_while_running_then_the_reader_tries_again_after_1_s_each_time() {
    let table = LiveTable::new().await;
    let clock = ManualClock::default();
    let store = read_only_store(&table, &clock);
    start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    for round in 0..2_usize {
        let held = hold(&table.table, &format!("held-{round}"), "delivery-1").await;
        insert_later(&table, &format!("later-{round}")).await;
        assert_eq!(back_offs(&clock, round + 1).await, vec![ONE_S; round + 1]);
        held.commit().await;
        assert!(
            quiet(&mut stream).await,
            "the reader waits out its back-off"
        );
        clock.advance(ONE_S);
        let first = i64::try_from(2 * round).expect("small");
        for expected in [first + 1, first + 2] {
            assert_eq!(next_seq(&mut stream).await, seq(expected));
        }
    }
}

/// A store on `table` whose connections are read-only, so that every fill
/// it tries is refused (25006), and whose `LISTEN` connection is not.
fn read_only_store(
    table: &LiveTable,
    clock: &ManualClock,
) -> crate::Store<deadpool_postgres::Pool, ManualClock> {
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
    crate::Store::from_source(
        pool,
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_clock(clock.clone())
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

/// The sequence of `stream`'s next event, which must come within
/// [`DELIVERY`].
async fn next_seq<T>(stream: &mut T) -> gotoes::Seq
where
    T: futures_core::Stream<Item = Result<gotoes::StreamEvent, crate::Error>> + Unpin,
{
    tokio::time::timeout(DELIVERY, poll_next(stream))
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
    let clock = ManualClock::default();
    let store = read_only_store(&table, &clock);
    start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    let first_hold = hold(&table.table, "held-1", "delivery-1").await;
    insert_later(&table, "later-1").await;
    assert_eq!(back_offs(&clock, 1).await, [ONE_S]);
    clock.advance(ONE_S);
    assert_eq!(
        back_offs(&clock, 2).await,
        [ONE_S, TWO_S],
        "no progress: 2 s"
    );
    first_hold.commit().await;
    let second_hold = hold(&table.table, "held-2", "delivery-1").await;
    insert_later(&table, "later-2").await;
    clock.advance(ONE_S);
    assert!(quiet(&mut stream).await, "the second back-off is 2 s");
    clock.advance(ONE_S);
    assert_eq!(next_seq(&mut stream).await, seq(1));
    assert_eq!(next_seq(&mut stream).await, seq(2));
    // That try moved the watermark to 2 and was refused at 3: 1 s again.
    assert_eq!(back_offs(&clock, 3).await, [ONE_S, TWO_S, ONE_S]);
    second_hold.commit().await;
    clock.advance(ONE_S);
    assert_eq!(next_seq(&mut stream).await, seq(3));
    assert_eq!(next_seq(&mut stream).await, seq(4));
}
