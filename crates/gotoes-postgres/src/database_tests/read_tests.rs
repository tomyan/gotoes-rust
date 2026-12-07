//! Tests of the store's historical reads, its gap fill and its store
//! traits (slice E3), on a table of their own in the run's cluster. The
//! comment above each test names the Go test it was ported from, or says
//! that it has none.

mod basic_tests;
mod contract_tests;
mod drop_tests;
mod extended_tests;
mod fill_tests;
mod filter_contract_tests;
mod query_match_tests;
mod refusal_tests;
pub(crate) mod seam_tests;
mod selection_tests;
mod snapshot_tests;
mod stream_error_tests;
mod watermark_read_tests;

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deadpool_postgres::{Manager, Pool, Runtime};
use futures_core::Stream;
use gotoes::{Clock, EventParams, EventStore, Filter, Payload, QueryOptions, Seq, StreamEvent};
use serde::Serialize;
use tokio_postgres::{Client, NoTls};

use super::{applied_table, cluster_config, connect};
use crate::{Error, PostgresStore, TableName, Warning};

/// How long a read that must finish may take. Go's contract:
/// `deliveryDeadline`, chosen, not measured.
const WAIT: Duration = Duration::from_secs(5);

/// How long a read to its end may take. Each read of these tables takes
/// well under a second here; Go's contract allows 5 s (`deliveryDeadline`),
/// and 3 s leaves CI room while a read that never ends, which a wrong
/// implementation can give, fails sooner.
const READ_DEADLINE: Duration = Duration::from_secs(3);

/// How long a test waits to show that a read does not finish. Go's
/// contract: `orderingWindow`; the reader looks again every 100 ms.
const WINDOW: Duration = Duration::from_millis(300);

/// A carrier's quote, the payload of every event these tests append.
#[derive(Serialize)]
struct Quote {
    carrier: String,
}

impl Payload for Quote {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// A quote withdrawn, a second schema type.
#[derive(Serialize)]
struct Withdrawn {
    carrier: String,
}

impl Payload for Withdrawn {
    const SCHEMA_TYPE: &'static str = "quote_withdrawn_v1";
}

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence from 1")
}

/// A quote of `carrier` with event id `id` on the delivery `delivery`.
fn quote(id: &str, delivery: &str) -> EventParams<Quote> {
    let payload = Quote {
        carrier: "parcel_co".to_owned(),
    };
    EventParams::new("delivery", delivery, payload)
        .with_namespace("quotes")
        .with_owner("ordering")
        .with_id(id)
}

fn pool_of(config: tokio_postgres::Config, size: usize) -> Pool {
    Pool::builder(Manager::new(config, NoTls))
        .max_size(size)
        .wait_timeout(Some(WAIT))
        .runtime(Runtime::Tokio1)
        .build()
        .expect("build a pool")
}

/// A table, a client on it and a store on it.
struct ReadTable {
    client: Client,
    table: TableName,
    store: PostgresStore,
    warnings: Arc<Mutex<Vec<Warning>>>,
}

impl ReadTable {
    async fn new() -> Self {
        let mut client = connect().await;
        let table = applied_table(&mut client, "test_read_").await;
        let warnings = Arc::new(Mutex::new(Vec::new()));
        let store = Self::store_on(&table, &warnings);
        Self {
            client,
            table,
            store,
            warnings,
        }
    }

    fn store_on(table: &TableName, warnings: &Arc<Mutex<Vec<Warning>>>) -> PostgresStore {
        Self::store_over(cluster_config(), table, warnings)
    }

    fn store_over(
        config: tokio_postgres::Config,
        table: &TableName,
        warnings: &Arc<Mutex<Vec<Warning>>>,
    ) -> PostgresStore {
        let warnings = Arc::clone(warnings);
        PostgresStore::from_source(
            pool_of(config.clone(), 4),
            config,
            tokio_postgres::NoTls,
            table.clone(),
        )
        .with_warning_handler(move |warning| warnings.lock().expect("lock").push(warning))
    }

    /// A store on the table over connections made from `config`, handing
    /// its warnings to the table's list.
    fn store_with(&self, config: tokio_postgres::Config) -> PostgresStore {
        Self::store_over(config, &self.table, &self.warnings)
    }

    /// A store on the table over connections whose transactions are read
    /// only (SQLSTATE 25006 for a write).
    fn read_only_store(&self) -> PostgresStore {
        let mut config = cluster_config();
        config.options("-c default_transaction_read_only=on");
        self.store_with(config)
    }

    /// A store on the table as a new role with SELECT only (SQLSTATE
    /// 42501 for a write), and the statement that grants it INSERT.
    async fn select_only_store(&self) -> (PostgresStore, String) {
        let role = super::fresh_table_name("role_");
        self.execute(&format!(
            "CREATE ROLE {role} LOGIN; GRANT SELECT ON {{table}} TO {role}"
        ))
        .await;
        let mut config = cluster_config();
        config.user(role.as_str());
        let grant = format!("GRANT INSERT ON {} TO {role}", self.table);
        (self.store_with(config), grant)
    }

    /// Appends `count` quotes in one batch, ids `<prefix>-<n>`.
    async fn append_batch(&self, prefix: &str, count: usize) -> Vec<String> {
        let ids: Vec<String> = (0..count)
            .map(|index| format!("{prefix}-{index}"))
            .collect();
        let batch: gotoes::EventBatch = ids.iter().map(|id| quote(id, "delivery-1")).collect();
        self.store
            .add_event_batch(batch)
            .await
            .expect("append a batch");
        ids
    }

    /// A second store on the table, with caches of its own.
    fn other_store(&self) -> PostgresStore {
        Self::store_on(&self.table, &self.warnings)
    }

    async fn append(&self, id: &str) -> Seq {
        self.store
            .add_event(quote(id, "delivery-1"))
            .await
            .expect("append a quote")
    }

    async fn append_many(&self, prefix: &str, count: usize) -> Vec<String> {
        let mut ids = Vec::with_capacity(count);
        for index in 0..count {
            let id = format!("{prefix}-{index}");
            self.append(&id).await;
            ids.push(id);
        }
        ids
    }

    async fn execute(&self, sql: &str) {
        let sql = sql.replace("{table}", self.table.as_str());
        self.client
            .batch_execute(&sql)
            .await
            .expect("run the statement");
    }

    async fn count(&self, condition: &str) -> i64 {
        let sql = format!("SELECT COUNT(*) FROM {} WHERE {condition}", self.table);
        self.client
            .query_one(&sql, &[])
            .await
            .expect("count rows")
            .get(0)
    }

    /// Inserts an event in a transaction left open, as an append between
    /// its insert and its commit. Go's contract: `HoldAppend`.
    async fn hold(&self, id: &str) -> Held {
        hold(&self.table, id, "delivery-1").await
    }

    /// Writes a gap marker at `seq`, as a reader's fill does. Go's
    /// contract: `InsertGapMarker`.
    async fn insert_gap_marker(&self, seq: i64) {
        self.execute(&format!(
            "INSERT INTO {{table}} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
             OVERRIDING SYSTEM VALUE VALUES ({seq}, 'gap-{seq}', 'system', NOW(), 'gap_marker_v1', 'system', 'gap-{seq}', 'system', '{{\"missing_sequence\": {seq}}}')
             ON CONFLICT (seq) DO NOTHING"
        ))
        .await;
    }

    async fn ids(&self, filters: Vec<Filter>, options: QueryOptions) -> Vec<String> {
        ids_of(&self.store, filters, options).await
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.lock().expect("lock").clone()
    }
}

/// Inserts an event with id `id` on the delivery `delivery` into `table` in
/// a transaction left open, as an append between its insert and its
/// commit. Go's contract: `HoldAppend`.
pub(super) async fn hold(table: &TableName, id: &str, delivery: &str) -> Held {
    let client = connect().await;
    client.batch_execute("BEGIN").await.expect("begin");
    let sql = format!(
        "INSERT INTO {table} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
         VALUES ($1, 'ordering', NOW(), 'quote_received_v1', 'delivery', $2, 'quotes', '{{}}') RETURNING seq"
    );
    let seq = client
        .query_one(&sql, &[&id, &delivery])
        .await
        .expect("hold an append")
        .get(0);
    Held { client, seq }
}

/// An append held open in its own transaction.
pub(super) struct Held {
    client: Client,
    pub(super) seq: i64,
}

impl Held {
    pub(super) async fn commit(self) {
        self.client.batch_execute("COMMIT").await.expect("commit");
    }

    pub(super) async fn rollback(self) {
        self.client
            .batch_execute("ROLLBACK")
            .await
            .expect("roll back");
    }
}

/// The next item of `stream`, or `None` at its end.
async fn next<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    std::future::poll_fn(|context| Pin::new(&mut *stream).poll_next(context)).await
}

/// The events of a stream already read, as the snapshot builder drains
/// it.
async fn drain(mut events: crate::QueryStream) -> Vec<gotoes::Event> {
    let mut drained = Vec::new();
    while let Some(item) = next(&mut events).await {
        drained.push(item.expect("an event").event);
    }
    drained
}

/// `call`'s output, which must come within [`WAIT`].
async fn in_time<F: Future>(call: F) -> F::Output {
    tokio::time::timeout(WAIT, call).await.expect("in time")
}

/// The ids of the snapshot a snapshot append hands its builder, which
/// builds a quote.
async fn snapshot_ids(store: &PostgresStore) -> Vec<String> {
    use gotoes::ConsistentSnapshotStore as _;
    let snapshot = Arc::new(Mutex::new(Vec::new()));
    let snapshot_append = store.append_event_from_snapshot(Vec::new(), |events| {
        let snapshot = Arc::clone(&snapshot);
        async move {
            let ids = drain(events)
                .await
                .into_iter()
                .map(|event| event.metadata.id);
            snapshot.lock().expect("lock").extend(ids);
            Ok::<_, std::convert::Infallible>(quote("from-snapshot", "delivery-1"))
        }
    });
    in_time(snapshot_append).await.expect("the snapshot append");
    snapshot.lock().expect("lock").clone()
}

/// The ids a query returns, or its error's text.
async fn ids_or_error(store: PostgresStore, options: QueryOptions) -> Result<Vec<String>, String> {
    let read = read_all(&store, Vec::new(), options)
        .await
        .map_err(|error| error.to_string())?;
    Ok(read
        .into_iter()
        .map(|read| read.event.metadata.id)
        .collect())
}

/// Every item of a query, read to its end within [`READ_DEADLINE`].
async fn read_all<C: Clock + Clone + 'static>(
    store: &PostgresStore<Pool, C>,
    filters: Vec<Filter>,
    options: QueryOptions,
) -> Result<Vec<StreamEvent>, Error> {
    let read = async {
        let mut stream = store.query_events(filters, options).await;
        let mut events = Vec::new();
        while let Some(item) = next(&mut stream).await {
            events.push(item?);
        }
        Ok(events)
    };
    tokio::time::timeout(READ_DEADLINE, read)
        .await
        .expect("the read finishes in time")
}

/// The ids a query returns, read to its end.
async fn ids_of<C: Clock + Clone + 'static>(
    store: &PostgresStore<Pool, C>,
    filters: Vec<Filter>,
    options: QueryOptions,
) -> Vec<String> {
    read_all(store, filters, options)
        .await
        .expect("the read succeeds")
        .into_iter()
        .map(|read| read.event.metadata.id)
        .collect()
}
