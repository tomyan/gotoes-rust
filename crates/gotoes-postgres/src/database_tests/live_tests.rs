//! Tests of the store's live half: `start`, `close`, the shared reader and
//! live streams, on a table of their own in the run's cluster. The comment
//! above each names the Go test it was ported from, or says that it has
//! none. Go's contract suites run on the store in `kit_tests.rs`.

mod close_tests;
mod failure_tests;
mod lifecycle_tests;
mod ordering_tests;
mod reader_tests;
mod recovery_tests;
mod settings_tests;
mod start_rule_tests;
mod stream_tests;

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deadpool_postgres::{Manager, Pool, Runtime};
use futures_core::Stream;
use gotoes::{Delivery, EventParams, EventStore, Filter, Payload, QueryOptions, StreamEvent};
use serde::Serialize;
use tokio_postgres::{Client, NoTls};

use super::{applied_table, cluster_config, connect};
use crate::{Error, Store, StoreStream, TableName, Warning};

/// How long a live read that must deliver may take: the reader wakes on
/// the append's notification in milliseconds here, or on its 100 ms poll,
/// so 1 s is ten polls. Go's tests allow 5 s (`channelWait`). A read that
/// never delivers, which a broken reader gives, must fail well within
/// the mutation gate's time for the whole run (`.cargo/mutants.toml`),
/// which every live test waits out at once.
const DELIVERY: Duration = Duration::from_secs(1);

/// How long a test waits to show that a read does not deliver: three of
/// the reader's polls.
const WINDOW: Duration = Duration::from_millis(300);

/// How long a test waits for the reader to ask the store's clock for a
/// back-off: the failure comes within a poll or two here, so 3 s is ample
/// on a slow machine and still fails well inside the 10 s a test has.
const BACK_OFF_ASKED: Duration = Duration::from_secs(3);

/// The back-offs the reader and the listener have asked `clock` for, once
/// there are at least `count`, in the order asked: every sleep whose length
/// is one of the retry delays (1 s doubling to a minute). The store's other
/// sleeps on its clock are the health's waits for a threshold (30 s or
/// 5 min after a condition began), which these tests never bring within a
/// retry delay of its end.
async fn back_offs(clock: &gotoes_testkit::ManualClock, count: usize) -> Vec<Duration> {
    let delays: Vec<Duration> = (1..=7)
        .map(crate::reader_problem::reader_retry_delay)
        .collect();
    let asked = || -> Vec<Duration> {
        clock
            .requested_sleeps()
            .into_iter()
            .filter(|sleep| delays.contains(sleep))
            .collect()
    };
    tokio::time::timeout(BACK_OFF_ASKED, async {
        loop {
            let backs = asked();
            if backs.len() >= count {
                return backs;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{count} back-offs asked for; got {:?}", asked()))
}

/// A carrier's quote, the payload of every event these tests append.
#[derive(Serialize)]
struct Quote {
    carrier: String,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A quote with event id `id`.
fn quote(id: &str) -> EventParams<Quote> {
    let carrier = "parcel_co".to_owned();
    EventParams::new("delivery", "delivery-1", Quote { carrier })
        .with_namespace("quotes")
        .with_id(id)
}

/// Live options from `start`.
fn live(start: gotoes::Start) -> QueryOptions {
    QueryOptions::default()
        .with_delivery(Delivery::Live)
        .with_start(start)
}

/// A pool of at most four connections on the run's cluster.
fn pool() -> Pool {
    Pool::builder(Manager::new(cluster_config(), NoTls))
        .max_size(4)
        .runtime(Runtime::Tokio1)
        .build()
        .expect("build a pool")
}

/// A table, a client on it, and a store on it, not started, whose warnings
/// are kept.
struct LiveTable {
    client: Client,
    table: TableName,
    store: Store,
    warnings: Arc<Mutex<Vec<Warning>>>,
}

impl LiveTable {
    async fn new() -> Self {
        Self::listening_with(cluster_config()).await
    }

    /// A table whose store makes its `LISTEN` connection from `listen`.
    async fn listening_with(listen: tokio_postgres::Config) -> Self {
        let mut client = connect().await;
        let table = applied_table(&mut client, "test_live_").await;
        let warnings = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&warnings);
        let store = Store::from_source(pool(), listen, NoTls, table.clone())
            .with_warning_handler(move |warning| kept.lock().expect("lock").push(warning));
        Self {
            client,
            table,
            store,
            warnings,
        }
    }

    /// A table whose store has been started.
    async fn started() -> Self {
        let table = Self::new().await;
        start(&table.store).await.expect("the store starts");
        table
    }

    async fn append(&self, id: &str) -> gotoes::Seq {
        self.store
            .add_event(quote(id))
            .await
            .expect("append a quote")
    }

    async fn execute(&self, sql: &str) {
        let sql = sql.replace("{table}", self.table.as_str());
        self.client
            .batch_execute(&sql)
            .await
            .expect("run the statement");
    }

    /// Appends `count` quotes of `bytes` bytes of payload each, in one
    /// statement, with no notification.
    async fn append_rows(&self, count: i64, bytes: usize) {
        let payload = format!("{{\"note\": \"{}\"}}", "x".repeat(bytes));
        self.client
            .execute(
                &format!(
                    "INSERT INTO {} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                     SELECT 'row-' || n, 'default', now(), 'quote_received_v1', 'delivery', 'd1', 'quotes', $1::text::jsonb
                     FROM generate_series(1, $2::bigint) AS n",
                    self.table
                ),
                &[&payload, &count],
            )
            .await
            .expect("append the rows");
    }

    /// A live stream of `filters` from `start`.
    async fn stream(&self, filters: Vec<Filter>, start: gotoes::Start) -> StoreStream {
        self.store.query_events(filters, live(start)).await
    }

    /// The warnings handed on so far, as text.
    fn warned(&self) -> Vec<String> {
        let warnings = self.warnings.lock().expect("lock");
        warnings.iter().map(ToString::to_string).collect()
    }
}

/// How long a start may take: it reads a new table and connects twice, in
/// milliseconds here. A start that never ends, which a broken reader
/// gives, fails at 1.5 s, as a read that never delivers does at
/// [`DELIVERY`].
const START: Duration = Duration::from_millis(1500);

/// `store`'s start, which must end within [`START`].
async fn start<S, C>(store: &Store<S, C>) -> Result<(), crate::StartError>
where
    S: crate::ConnectionSource + Clone + 'static,
    C: gotoes::Clock + Clone + 'static,
{
    tokio::time::timeout(START, store.start())
        .await
        .expect("the start ends within its deadline")
}

/// The public `store`'s start, which must succeed within [`START`].
async fn start_public<C>(store: &crate::PostgresStore<C>)
where
    C: gotoes::Clock + Clone + 'static,
{
    tokio::time::timeout(START, store.start())
        .await
        .expect("the start ends within its deadline")
        .expect("the store starts");
}

/// The next item of `stream`, which must come within [`DELIVERY`].
async fn next<T>(stream: &mut T) -> Result<StreamEvent, Error>
where
    T: Stream<Item = Result<StreamEvent, Error>> + Unpin,
{
    let item = tokio::time::timeout(DELIVERY, poll_next(stream)).await;
    item.expect("an item in time")
        .expect("the stream has not ended")
}

/// The next item of `stream`, or `None` when it has ended. The store core's
/// stream and the public one are both read through it.
async fn poll_next<T>(stream: &mut T) -> Option<Result<StreamEvent, Error>>
where
    T: Stream<Item = Result<StreamEvent, Error>> + Unpin,
{
    std::future::poll_fn(|context| Pin::new(&mut *stream).poll_next(context)).await
}

/// Whether `stream` delivers nothing within [`WINDOW`].
async fn quiet<T>(stream: &mut T) -> bool
where
    T: Stream<Item = Result<StreamEvent, Error>> + Unpin,
{
    tokio::time::timeout(WINDOW, poll_next(stream))
        .await
        .is_err()
}

/// The server's backends that are listening on `table`'s channel.
async fn listening_backends(table: &LiveTable) -> i64 {
    table
        .client
        .query_one(
            "SELECT COUNT(*) FROM pg_stat_activity
             WHERE backend_type = 'client backend' AND query = $1",
            &[&format!("LISTEN \"{}\"", table.table)],
        )
        .await
        .expect("count the listening backends")
        .get(0)
}

/// Waits, within [`DELIVERY`], until no backend is listening on `table`'s
/// channel: the store's `LISTEN` connection has closed.
async fn no_listening_backend(table: &LiveTable) {
    let closed = tokio::time::timeout(DELIVERY, async {
        while listening_backends(table).await > 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(closed.is_ok(), "a LISTEN connection is still open");
}
