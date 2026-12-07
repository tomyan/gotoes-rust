//! The public store and stream, on the pool `new` builds: what each passes
//! through from the store core that no other test reads through them.

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use futures_core::{FusedStream, Stream};
use gotoes::{Clock, EventStore, QueryOptions, Seq};
use time::OffsetDateTime;
use tokio_postgres::NoTls;

use super::{applied_table, cluster_config, connect};
use crate::PostgresStore;

/// The longest either test may take; each ends in milliseconds here.
const DEADLINE: Duration = Duration::from_secs(2);

/// The system's wall time and waits, and a monotonic time that moves 5 s
/// at each reading, so that a wait's 5 s deadline passes after one look.
#[derive(Clone, Default)]
struct LeapingClock(Arc<AtomicU32>);

impl Clock for LeapingClock {
    type Sleep = tokio::time::Sleep;

    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn instant(&self) -> Instant {
        let readings = self.0.fetch_add(1, Ordering::SeqCst);
        Instant::now() + Duration::from_secs(5) * readings
    }

    fn sleep(&self, duration: Duration) -> Self::Sleep {
        tokio::time::sleep(duration)
    }
}

/// A public store on a new table of the run's cluster, on the clock.
async fn store_with<C: Clock>(clock: C) -> PostgresStore<C> {
    let mut client = connect().await;
    let table = applied_table(&mut client, "test_public_").await;
    PostgresStore::new(cluster_config(), NoTls, table).with_clock(clock)
}

// Go: WaitForSequence's deadline (wait_for_sequence.go), through the
// public store: a sequence never appended is an error once the deadline
// has passed.
#[tokio::test]
async fn given_a_sequence_never_appended_when_waited_for_through_the_public_store_then_it_fails() {
    let store = store_with(LeapingClock::default()).await;
    let waited = tokio::time::timeout(
        DEADLINE,
        store.wait_for_sequence(Seq::try_from(99).expect("99")),
    )
    .await
    .expect("the wait ends");
    assert_eq!(
        waited.expect_err("never appended").to_string(),
        "timeout waiting for sequence 99 to become visible on primary"
    );
}

// No Go test: the public stream is terminated once a historical read has
// ended, as the stream core is (`FusedStream`).
#[tokio::test]
async fn given_a_historical_read_of_an_empty_table_through_the_public_store_then_its_stream_ends_terminated()
 {
    let store = store_with(gotoes::SystemClock).await;
    let mut events = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    assert!(!events.is_terminated());
    let item = tokio::time::timeout(
        DEADLINE,
        std::future::poll_fn(|context| Pin::new(&mut events).poll_next(context)),
    )
    .await
    .expect("the read ends");
    assert!(item.is_none(), "an empty table has no events");
    assert!(events.is_terminated());
}
