//! `close` while the reader or a stream waits on the database.

use gotoes::{EventStore, Start};

use super::{
    DELIVERY, LiveTable, WINDOW, listening_backends, live, no_listening_backend, poll_next,
};
use crate::Error;
use crate::database_tests::read_tests::hold;

// Go: the behaviour under TestSharedReader_GivenMoreNotificationsThanLibPQBuffers_WhenClosed_ThenCloseReturns
// (live_stream_close_test.go), less lib/pq's buffered notifications:
// `close` returns while the running reader waits in its fill for the
// transaction holding the sequence above its watermark, having waited for
// the reader's task to end, so no connection is still out; and a stream
// already waiting on the reader ends.
#[tokio::test]
async fn given_the_reader_waiting_on_a_held_sequence_when_closed_then_close_returns_and_streams_end()
 {
    let table = LiveTable::new().await;
    let pool = super::pool();
    let store = crate::PostgresStore::from_source(
        pool.clone(),
        super::cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    );
    super::start(&store).await.expect("the store starts");
    let before = store
        .add_event(super::quote("before"))
        .await
        .expect("append");
    let held = hold(&table.table, "held", "delivery-1").await;
    store
        .add_event(super::quote("later"))
        .await
        .expect("append");
    let mut stream = store
        .query_events(Vec::new(), live(Start::AfterSeq(before)))
        .await;
    let mut waiting = Box::pin(poll_next(&mut stream));
    // Three of the reader's polls: it is waiting in its fill by then, and
    // so is the stream, on the reader.
    assert!(tokio::time::timeout(WINDOW, &mut waiting).await.is_err());
    tokio::time::timeout(DELIVERY, store.close())
        .await
        .expect("close returns while the reader waits");
    let status = pool.status();
    assert_eq!(
        status.size, status.available,
        "a connection is still out: {status:?}"
    );
    let ended = tokio::time::timeout(DELIVERY, waiting)
        .await
        .expect("the waiting stream ends");
    assert!(matches!(ended, Some(Err(Error::StreamClosed))), "{ended:?}");
    held.rollback().await;
}

// Go: the gate's `select` on the store's close beside a stream's table read
// (`live_stream.go`): a poll that is reading the table below the buffer's
// floor ends with `StreamClosed` when the store closes, without waiting
// for the read.
#[tokio::test]
async fn given_a_stream_reading_the_table_below_the_floor_when_closed_then_its_poll_ends_at_once() {
    let table = LiveTable::new().await;
    let bound = std::num::NonZeroUsize::new(16 << 10).expect("not zero");
    let store = crate::PostgresStore::from_source(
        super::pool(),
        super::cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .with_buffer_bytes(bound);
    table.append_rows(48, 1 << 10).await;
    super::start(&store).await.expect("the store starts");
    let floor = store.buffer_stats().and_then(|stats| stats.held);
    assert!(
        floor.as_ref().is_some_and(|held| held.start().get() > 1),
        "{floor:?}"
    );
    // Every read of the table now waits for this lock.
    table
        .execute("BEGIN; LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE")
        .await;
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    let mut reading = Box::pin(poll_next(&mut stream));
    assert!(
        tokio::time::timeout(WINDOW, &mut reading).await.is_err(),
        "the table read waits for the lock"
    );
    tokio::time::timeout(DELIVERY, store.close())
        .await
        .expect("close returns");
    let ended = tokio::time::timeout(DELIVERY, reading)
        .await
        .expect("the poll ends without waiting for the lock");
    assert!(matches!(ended, Some(Err(Error::StreamClosed))), "{ended:?}");
    table.execute("ROLLBACK").await;
}

// Go: Close stops the notification listener and closes its connection
// (`lifecycle.go`, `sharedReader.stop`): once `close` has returned, the
// server soon has no backend listening on the table's channel.
#[tokio::test]
async fn given_a_started_store_when_closed_then_its_listen_connection_closes() {
    let table = LiveTable::started().await;
    assert_eq!(listening_backends(&table).await, 1);
    table.store.close().await;
    no_listening_backend(&table).await;
}

// Go: the gate's `select` on the store's close beside the stream's start
// (`live_stream.go`): a stream's first poll, resolving a `LatestN` start
// against the table, ends with `StreamClosed` when the store closes, even
// while its read waits for a connection. The pool's one connection is
// held by the reader, whose read waits for a lock on the table.
#[tokio::test]
async fn given_a_first_poll_waiting_for_a_connection_when_closed_then_it_ends_at_once() {
    let table = LiveTable::new().await;
    let store = crate::PostgresStore::builder(
        super::cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    )
    .max_connections(std::num::NonZeroUsize::MIN)
    .build();
    super::start(&store).await.expect("the store starts");
    let first = store
        .add_event(super::quote("first"))
        .await
        .expect("append");
    let reached = tokio::time::timeout(DELIVERY, async {
        while store.buffer_stats().and_then(|stats| stats.watermark) < Some(first) {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(reached.is_ok(), "the reader did not reach the first append");
    table
        .execute("BEGIN; LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE")
        .await;
    // Within a poll the reader holds the one connection, waiting on the lock.
    tokio::time::sleep(WINDOW).await;
    let latest = Start::LatestN(std::num::NonZeroU32::MIN);
    let mut stream = store.query_events(Vec::new(), live(latest)).await;
    let mut reading = Box::pin(poll_next(&mut stream));
    assert!(
        tokio::time::timeout(WINDOW, &mut reading).await.is_err(),
        "the start waits for the connection"
    );
    tokio::time::timeout(DELIVERY, store.close())
        .await
        .expect("close returns");
    let ended = tokio::time::timeout(DELIVERY, reading)
        .await
        .expect("the poll ends without waiting for the connection");
    assert!(matches!(ended, Some(Err(Error::StreamClosed))), "{ended:?}");
    table.execute("ROLLBACK").await;
}
