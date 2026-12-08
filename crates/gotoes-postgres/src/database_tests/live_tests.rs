//! Tests of the store's live half: `start`, `close`, the shared reader and
//! live streams, on a table of their own in the run's cluster. The comment
//! above each names the Go test it was ported from, or says that it has
//! none. Go's contract suites run on the store in `kit_tests.rs`.

mod checkpoint_report_tests;
mod close_tests;
mod failure_tests;
mod health_change_tests;
mod health_tests;
mod lifecycle_tests;
mod ordering_tests;
mod reader_tests;
mod recovery_tests;
mod reports_tests;
mod retry_tests;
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
/// back-off, or for a report or a health it expects: the failure comes
/// within a poll or two here. 3 s was too short on a 4-core machine that
/// also ran the mutation gate (two retry tests failed in about a third of
/// the runs, `reviews/E6/adversary.md`); 5 s still fails well inside the
/// 10 s a test has.
const BACK_OFF_ASKED: Duration = Duration::from_secs(5);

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

/// What a store hands one of its handlers, kept in order.
struct Kept<T>(Arc<Mutex<Vec<T>>>);

impl<T: Clone + Send + 'static> Kept<T> {
    fn new() -> Self {
        Self(Arc::default())
    }

    /// A handler that keeps each value.
    fn handler(&self) -> impl FnMut(T) + Send + 'static {
        let kept = Arc::clone(&self.0);
        move |value| kept.lock().expect("lock").push(value)
    }

    fn all(&self) -> Vec<T> {
        self.0.lock().expect("lock").clone()
    }

    /// Every value kept, once there are at least `count`, which must come
    /// within [`BACK_OFF_ASKED`].
    async fn at_least(&self, count: usize) -> Vec<T> {
        let enough = || Some(self.all()).filter(|all| all.len() >= count);
        polled(enough)
            .await
            .unwrap_or_else(|| panic!("{count} values within {BACK_OFF_ASKED:?}"))
    }
}

/// The first `Some` that `look` gives, looking every 5 ms for at most
/// [`BACK_OFF_ASKED`].
async fn polled<T>(mut look: impl FnMut() -> Option<T>) -> Option<T> {
    tokio::time::timeout(BACK_OFF_ASKED, async {
        loop {
            if let Some(found) = look() {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .ok()
}

/// A store on a manual clock, and what it hands its two handlers.
struct Reporting {
    store: Store<Pool, gotoes_testkit::ManualClock>,
    clock: gotoes_testkit::ManualClock,
    failures: Kept<crate::ReaderFailure>,
    changes: Kept<gotoes::Health>,
}

/// A store on `table` and a manual clock, whose connections set `options`
/// and log in as `user`, with no handler; not started.
fn clocked_store(
    table: &LiveTable,
    options: Option<&str>,
    user: Option<&str>,
) -> (
    Store<Pool, gotoes_testkit::ManualClock>,
    gotoes_testkit::ManualClock,
) {
    let mut config = cluster_config();
    if let Some(options) = options {
        config.options(options);
    }
    if let Some(user) = user {
        config.user(user);
    }
    let pool = Pool::builder(Manager::new(config, NoTls))
        .max_size(4)
        .runtime(Runtime::Tokio1)
        .build()
        .expect("build a pool");
    let clock = gotoes_testkit::ManualClock::default();
    let store = Store::from_source(pool, cluster_config(), NoTls, table.table.clone())
        .with_clock(clock.clone());
    (store, clock)
}

/// [`clocked_store`] with both handlers kept.
fn reporting(table: &LiveTable, options: Option<&str>, user: Option<&str>) -> Reporting {
    let (store, clock) = clocked_store(table, options, user);
    let (failures, changes) = (Kept::new(), Kept::new());
    let store = store
        .with_reader_failure_handler(failures.handler())
        .with_health_change_handler(changes.handler());
    Reporting {
        store,
        clock,
        failures,
        changes,
    }
}

/// A connection holding `table` locked in a transaction, until it runs
/// `ROLLBACK` or `COMMIT`. Go: `lockTable`.
async fn lock_table(table: &LiveTable) -> Client {
    let client = connect().await;
    client
        .batch_execute(&format!(
            "BEGIN; LOCK TABLE {} IN ACCESS EXCLUSIVE MODE",
            table.table
        ))
        .await
        .expect("lock the table");
    client
}

/// A new role that may log in and read `table` and nothing more. Go:
/// `selectOnlyRole`.
async fn select_only_role(table: &LiveTable) -> TableName {
    let role = super::fresh_table_name("role_");
    table
        .execute(&format!(
            "CREATE ROLE {role} LOGIN; GRANT SELECT ON {{table}} TO {role}"
        ))
        .await;
    role
}

/// The conditions of `health`'s reasons, in order.
fn conditions_of(health: &gotoes::Health) -> Vec<gotoes::HealthCondition> {
    health
        .reasons
        .iter()
        .map(|reason| reason.condition)
        .collect()
}

/// `store`'s health, once its conditions are `conditions`, which must come
/// within [`BACK_OFF_ASKED`]. Go: `awaitConditions`, without its check of
/// the last handler call, which the tests make themselves.
async fn await_conditions<S, C>(
    store: &Store<S, C>,
    conditions: &[gotoes::HealthCondition],
) -> gotoes::Health {
    let health =
        || Some(store.current_health()).filter(|health| conditions_of(health) == conditions);
    polled(health).await.unwrap_or_else(|| {
        panic!(
            "conditions {conditions:?}; got {:?}",
            store.current_health()
        )
    })
}

/// More rows than a checkpoint interval, so that the checkpoint is due.
const PAST_THE_INTERVAL: i64 = 1001;

/// Lets `role` insert into `table`, its identity sequence included.
async fn grant_insert(table: &LiveTable, role: &crate::TableName) {
    table
        .execute(&format!(
            "GRANT INSERT ON {{table}} TO {role};
             DO $$ BEGIN EXECUTE format('GRANT USAGE ON SEQUENCE %s TO {role}', pg_get_serial_sequence('{{table}}', 'seq')); END $$"
        ))
        .await;
}

/// The checkpoint rows in `table`.
async fn checkpoint_rows(table: &LiveTable) -> i64 {
    let sql = format!(
        "SELECT COUNT(*) FROM {} WHERE aggregate_type = 'watermark'",
        table.table
    );
    table
        .client
        .query_one(&sql, &[])
        .await
        .expect("count")
        .get(0)
}

/// The events of a historical query of `store` read to its end.
async fn read_all<S, C>(store: &crate::Store<S, C>) -> usize
where
    S: crate::ConnectionSource + Clone + 'static,
    C: gotoes::Clock + Clone + 'static,
{
    let mut stream = store
        .query_events(Vec::new(), QueryOptions::default())
        .await;
    let mut read = 0;
    while let Some(item) = poll_next(&mut stream).await {
        item.expect("an event");
        read += 1;
    }
    read
}

/// Waits until the health change handler's last call equals the store's
/// `Health`, or, when it has had no call, the store is `Ok`. Go:
/// `requireOneAnswer`.
async fn one_answer(reporting: &Reporting) {
    let agree = || {
        let health = reporting.store.current_health();
        let agreed = reporting
            .changes
            .all()
            .last()
            .map_or(health.state == gotoes::HealthState::Ok, |last| {
                *last == health
            });
        agreed.then_some(())
    };
    let agreed = polled(agree).await;
    assert!(
        agreed.is_some(),
        "health {:?} disagrees with the last call of {:?}",
        reporting.store.current_health(),
        reporting.changes.all()
    );
}
