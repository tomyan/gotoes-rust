//! What the store's settings change in its live half: the clock live
//! streams match expiry against, the builder's pool, and the TLS choice
//! for the connections the store makes itself.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use gotoes::{Clock, EventStore, Start};
use time::OffsetDateTime;
use time::macros::datetime;
use tokio_postgres::tls::{MakeTlsConnect, NoTlsStream};
use tokio_postgres::{NoTls, Socket};

use super::{DELIVERY, LiveTable, live, next, quiet, quote, start};
use crate::PostgresStore;
use crate::database_tests::cluster_config;

/// A clock whose wall time is fixed, with the system's monotonic time and
/// waits.
#[derive(Clone)]
struct FixedClock(OffsetDateTime);

impl Clock for FixedClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        self.0
    }

    fn instant(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        tokio::time::sleep(duration)
    }
}

// Go: a live stream matches expiry against `time.Now()` (`live_stream.go`),
// which the store's clock stands for (MAPPING.md, `timeprovider.Provider`):
// on a clock that reads 2100, an event whose
// erasure time is 2050 has expired and is not delivered, though the system
// time is before it.
#[tokio::test]
async fn given_a_clock_past_an_events_erasure_time_then_a_live_stream_does_not_deliver_it() {
    let table = LiveTable::new().await;
    let store =
        PostgresStore::from_source(super::pool(), cluster_config(), NoTls, table.table.clone())
            .with_clock(FixedClock(datetime!(2100-01-01 00:00 UTC)));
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
    let store = PostgresStore::builder(cluster_config(), NoTls, table.table.clone())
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
    let store = PostgresStore::new(cluster_config(), tls.clone(), table.table.clone());
    store.add_event(quote("first")).await.expect("append");
    let pooled = tls.0.load(Ordering::SeqCst);
    assert!(pooled >= 1, "the pool's connection");
    start(&store).await.expect("the store starts");
    assert!(
        tls.0.load(Ordering::SeqCst) > pooled,
        "the LISTEN connection"
    );
    let mut stream = store.query_events(Vec::new(), live(Start::Now)).await;
    assert!(quiet(&mut stream).await);
    store.close().await;
}
