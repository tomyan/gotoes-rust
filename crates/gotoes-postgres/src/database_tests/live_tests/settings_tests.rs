//! What the store's settings change in its live half: the clock live
//! streams match expiry against, the builder's pool, and the TLS choice
//! for the connections the store makes itself.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gotoes::{EventStore, Start};
use time::macros::datetime;
use tokio_postgres::tls::{MakeTlsConnect, NoTlsStream};
use tokio_postgres::{NoTls, Socket};

use super::{DELIVERY, LiveTable, live, next, quiet, quote, start};
use crate::database_tests::{cluster_config, core_store};
use crate::fixture_tests::HeldClock;

// Go: a live stream matches expiry against `time.Now()` (`live_stream.go`),
// which the store's clock stands for (MAPPING.md, `timeprovider.Provider`):
// on a clock that reads 2100, an event whose
// erasure time is 2050 has expired and is not delivered, though the system
// time is before it.
#[tokio::test]
async fn given_a_clock_past_an_events_erasure_time_then_a_live_stream_does_not_deliver_it() {
    let table = LiveTable::new().await;
    let store = core_store(
        super::pool(super::cluster_config(), 4),
        cluster_config(),
        table.table.clone(),
    )
    .with_clock(HeldClock::wall_at(datetime!(2100-01-01 00:00 UTC)));
    start(&store).await.expect("the store starts");
    let mut stream = store.query_events(Vec::new(), live(Start::Beginning)).await;
    table
        .execute(
            "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data, erasure_expires_at)
             VALUES ('expired', 'default', now(), 'quote_received_v1', 'delivery', 'd1', 'quotes', '{}', '2050-01-01T00:00:00Z'),
                    ('kept', 'default', now(), 'quote_received_v1', 'delivery', 'd1', 'quotes', '{}', NULL)",
        )
        .await;
    let event = next(&mut stream).await.expect("the event kept");
    assert_eq!(event.event.metadata.id, "kept");
}

// No Go test: Go's caller tunes its own `*sql.DB`. A pool of one
// connection whose operations wait 100 ms for a free one: while an append
// holds that connection, waiting on a lock, a second append fails within
// the wait.
#[tokio::test]
async fn given_a_builder_of_one_connection_and_a_short_wait_then_a_second_append_fails_while_the_first_holds_it()
 {
    let table = LiveTable::new().await;
    let store = crate::PostgresStore::builder(cluster_config(), NoTls, table.table.clone())
        .max_connections(NonZeroUsize::MIN)
        .connection_wait(Duration::from_millis(100))
        .build();
    table
        .execute("BEGIN; LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE")
        .await;
    let first = store.add_event(quote("first"));
    tokio::pin!(first);
    let second = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        tokio::time::timeout(DELIVERY, store.add_event(quote("second"))).await
    };
    let refused = tokio::select! {
        appended = &mut first => panic!("the first append waits for the lock: {appended:?}"),
        refused = second => refused.expect("the second append ends within its wait"),
    };
    assert!(refused.is_err(), "{refused:?}");
    table.execute("ROLLBACK").await;
    tokio::time::timeout(DELIVERY, first)
        .await
        .expect("the first append ends once the lock is gone")
        .expect("the first append");
}

/// `NoTls`, counting each connection it is asked to make.
#[derive(Clone, Default)]
struct CountingTls(Arc<AtomicUsize>);

impl MakeTlsConnect<Socket> for CountingTls {
    type Stream = NoTlsStream;
    type TlsConnect = NoTls;
    type Error = <NoTls as MakeTlsConnect<Socket>>::Error;

    fn make_tls_connect(&mut self, domain: &str) -> Result<Self::TlsConnect, Self::Error> {
        self.0.fetch_add(1, Ordering::SeqCst);
        <NoTls as MakeTlsConnect<Socket>>::make_tls_connect(&mut NoTls, domain)
    }
}

// Founder decision 57: the TLS choice given to `new` makes every
// connection, the pool's and the `LISTEN` connection.
#[tokio::test]
async fn given_a_tls_choice_then_the_pool_and_the_listen_connection_use_it() {
    let table = LiveTable::new().await;
    let tls = CountingTls::default();
    let store = crate::PostgresStore::new(cluster_config(), tls.clone(), table.table.clone());
    store.add_event(quote("first")).await.expect("append");
    let pooled = tls.0.load(Ordering::SeqCst);
    assert!(pooled >= 1, "the pool's connection");
    super::start_public(&store).await;
    assert!(
        tls.0.load(Ordering::SeqCst) > pooled,
        "the LISTEN connection"
    );
    let mut stream = store.query_events(Vec::new(), live(Start::Now)).await;
    assert!(quiet(&mut stream).await);
    store.close().await;
}

// No Go test (`TIDY.md` "2026-12-08, slice T17" item 8): the cancel
// request sent when an append is dropped goes with the store's TLS choice,
// as every other connection the store makes does (founder decision 57).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_tls_choice_when_an_append_waiting_on_a_lock_is_dropped_then_the_cancel_request_uses_it()
 {
    let table = LiveTable::new().await;
    let tls = CountingTls::default();
    let store = crate::PostgresStore::new(cluster_config(), tls.clone(), table.table.clone());
    store.add_event(quote("first")).await.expect("append");
    let holder = super::lock_table(&table).await;
    let before = tls.0.load(Ordering::SeqCst);

    let dropped = tokio::time::timeout(Duration::from_millis(300), store.add_event(quote("held")));
    assert!(dropped.await.is_err(), "the append waits on the lock");

    let requested = super::polled(|| (tls.0.load(Ordering::SeqCst) > before).then_some(()));
    assert!(requested.await.is_some(), "the cancel request's connection");
    holder
        .batch_execute("ROLLBACK")
        .await
        .expect("release the lock");
}
