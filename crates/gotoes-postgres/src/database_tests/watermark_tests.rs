//! Tests of the persisted watermark against PostgreSQL (slice E4), and what
//! they share. Go's tests read through `QueryEvents`, whose readers prove
//! contiguity and record checkpoints; those readers are slices E3 and E5,
//! so these tests call the store's load, reload and checkpoint directly
//! with the watermark a reader would have proven, and read the table with
//! SQL. Each test names the Go test it was ported from, or says that it has
//! none.

mod cadence_tests;
mod load_tests;
mod record_tests;
mod refusal_tests;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use deadpool_postgres::{Manager, Pool, Runtime};
use time::OffsetDateTime;
use time::macros::datetime;
use tokio_postgres::{Client, Config, NoTls};

use super::{applied_table, cluster_config, connect};
use crate::reader_problem::Timestamp;
use crate::{PostgresStore, TableName};

/// The bound on every wait in these tests for something the server does: a
/// load, an insert, a backend reaching a lock wait. Chosen as the append
/// tests' `WAIT`: these take milliseconds locally, and 5 s is below the
/// 10 s after which nextest kills a test.
const WAIT: Duration = Duration::from_secs(5);

/// The wall-clock time the test clocks start at.
const START: OffsetDateTime = datetime!(2026-12-05 09:00:00.25 UTC);

/// A table made by `apply_schema`, and a client of the run's cluster for
/// setting it up and reading it.
struct WatermarkTable {
    client: Client,
    table: TableName,
}

impl WatermarkTable {
    async fn new() -> Self {
        let mut client = connect().await;
        let table = applied_table(&mut client, "test_watermark_").await;
        Self { client, table }
    }

    /// A store on the table, as a process starting would make one, on a
    /// pool of connections made from `config`.
    fn store_with(&self, config: Config) -> PostgresStore {
        PostgresStore::from_source(
            pool_of(config.clone()),
            config,
            tokio_postgres::NoTls,
            self.table.clone(),
        )
    }

    /// A store on the table, on the run's cluster.
    fn store(&self) -> PostgresStore {
        self.store_with(cluster_config())
    }

    /// The watermark each stored checkpoint claims, in sequence order. Go:
    /// `checkpointWatermarks`.
    async fn checkpoint_watermarks(&self) -> Vec<i64> {
        self.client
            .query(
                &format!(
                    "SELECT (data->>'checkpoint_seq')::bigint FROM {}
                     WHERE owner = 'system' AND schema_type = 'gap_filled_checkpoint_v1' ORDER BY seq",
                    self.table
                ),
                &[],
            )
            .await
            .expect("read the checkpoints")
            .iter()
            .map(|row| row.get(0))
            .collect()
    }

    /// The identity sequence's next value, without taking it. Go:
    /// `postgresSequenceControl.NextIdentityValue`.
    async fn next_identity_value(&self) -> i64 {
        let row = self
            .client
            .query_one(
                &format!(
                    "SELECT CASE WHEN is_called THEN last_value + 1 ELSE last_value END
                     FROM {}",
                    self.sequence_name().await
                ),
                &[],
            )
            .await
            .expect("read the identity sequence");
        row.get(0)
    }

    async fn sequence_name(&self) -> String {
        self.client
            .query_one(
                "SELECT pg_get_serial_sequence($1, 'seq')",
                &[&self.table.as_str()],
            )
            .await
            .expect("read the identity sequence's name")
            .get(0)
    }

    /// A gap marker row at `seq`, as a reader's gap fill writes one. Go:
    /// `postgresSequenceControl.InsertGapMarker`.
    async fn insert_gap_marker(&self, seq: i64) {
        self.client
            .execute(
                &format!(
                    "INSERT INTO {} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                     OVERRIDING SYSTEM VALUE
                     VALUES ($1, $2, 'system', NOW(), 'gap_marker_v1', 'system', $2, 'system', $3::text::jsonb)",
                    self.table
                ),
                &[&seq, &format!("gap-{seq}"), &format!(r#"{{"missing_sequence": {seq}}}"#)],
            )
            .await
            .expect("insert a gap marker");
    }

    /// A row under the checkpoint's key, written by direct SQL, as only
    /// direct SQL can write one that is not the store's.
    async fn insert_under_checkpoint_key(&self, id: &str, schema_type: &str, data: &str) {
        self.client
            .execute(
                &format!(
                    "INSERT INTO {} (id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                     VALUES ($1, 'system', NOW(), $2, 'watermark', 'contiguous', 'system', $3::text::jsonb)",
                    self.table
                ),
                &[&id, &schema_type, &data],
            )
            .await
            .expect("insert under the checkpoint key");
    }
}

/// A pool of connections made from `config`, whose wait for a connection
/// has the tests' deadline.
fn pool_of(config: Config) -> Pool {
    Pool::builder(Manager::new(config, NoTls))
        .max_size(2)
        .wait_timeout(Some(WAIT))
        .runtime(Runtime::Tokio1)
        .build()
        .expect("build a pool")
}

/// A clock the test moves, read as the store reads its time: both
/// readings move together.
struct TestClock {
    start: Instant,
    past: Mutex<Duration>,
}

impl TestClock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            past: Mutex::new(Duration::ZERO),
        }
    }

    fn now(&self) -> Timestamp {
        let past = *self.past.lock().expect("the clock's lock");
        Timestamp {
            wall: START + past,
            monotonic: self.start + past,
        }
    }

    fn advance(&self, by: Duration) {
        *self.past.lock().expect("the clock's lock") += by;
    }
}

/// The time as the store reads it with no test clock.
fn real_now() -> Timestamp {
    Timestamp::now()
}

/// Waits until a backend other than `client`'s waits on a lock in a
/// statement that mentions `table`, and returns.
async fn await_lock_wait(client: &Client, table: &TableName) {
    let deadline = Instant::now() + WAIT;
    loop {
        let waiting = client
            .query_opt(
                "SELECT 1 FROM pg_stat_activity
                 WHERE wait_event_type = 'Lock' AND pid <> pg_backend_pid()
                 AND position($1 IN query) > 0",
                &[&table.as_str()],
            )
            .await
            .expect("read pg_stat_activity");
        if waiting.is_some() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "nothing waited on a lock within {WAIT:?}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
