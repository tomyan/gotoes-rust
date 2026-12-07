//! Tests of the store's public append, `add_event` and `add_event_batch`
//! (slice E2c), which Go's tests run through `Store.AddEvent` and
//! `Store.AddEventBatch`. The store's reads are later slices, so the table
//! is read with SQL ([`AppendTable::rows`]). Each test names the Go test it
//! was ported from, or says that it has none.

mod cancel_tests;
mod duplicate_tests;
mod notify_tests;
mod owner_and_clock_tests;

use std::sync::{Arc, Mutex};

use deadpool_postgres::{Manager, Pool, Runtime};
use gotoes::{EventParams, Origin, Payload, Seq};
use serde::Serialize;
use tokio_postgres::NoTls;

use super::{AppendTable, StoredRow, TestEvent, WAIT};
use crate::database_tests::cluster_config;
use crate::{PostgresStore, Warning};

/// Go's `AlternativeTestEvent`, registered as
/// `alternative_test_event_v1`.
#[derive(Serialize)]
struct AlternativeTestEvent {
    message: String,
}

impl Payload for AlternativeTestEvent {
    const SCHEMA_TYPE: &'static str = "alternative_test_event_v1";
}

/// A pool of `size` connections made from `config`, whose wait for a
/// connection has the tests' deadline.
fn pool_from(config: tokio_postgres::Config, size: usize) -> Pool {
    Pool::builder(Manager::new(config, NoTls))
        .max_size(size)
        .wait_timeout(Some(WAIT))
        .runtime(Runtime::Tokio1)
        .build()
        .expect("build a pool")
}

/// A store on `table`'s table on a pool of one connection, and the pool.
fn store_on(table: &AppendTable) -> (PostgresStore, Pool) {
    let pool = pool_from(cluster_config(), 1);
    let store = PostgresStore::from_source(
        pool.clone(),
        cluster_config(),
        tokio_postgres::NoTls,
        table.table.clone(),
    );
    (store, pool)
}

/// Go's `postgresBatchParams(id, message)` (`append_get_by_seq_test.go`).
fn batch_params(id: &str, message: &str) -> EventParams<TestEvent> {
    let payload = TestEvent {
        message: message.to_owned(),
    };
    EventParams::new("order", "order-1", payload)
        .with_namespace("batch-tests")
        .with_id(id)
}

/// Go's `postgresIdempotencyParams(payload, origin)`
/// (`idempotency_conflict_test.go`).
fn idempotency_params<P: Payload>(payload: P, origin: Origin) -> EventParams<P> {
    EventParams::new("case", "case-1", payload)
        .with_namespace("idempotency-tests")
        .with_id("stable-event-id")
        .with_origin(origin)
}

fn test_payload(message: &str) -> TestEvent {
    TestEvent {
        message: message.to_owned(),
    }
}

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence from 1")
}

/// The warnings a store's handler has been given, in order.
#[derive(Clone, Default)]
struct Warnings(Arc<Mutex<Vec<Warning>>>);

impl Warnings {
    fn handler(&self) -> impl Fn(Warning) + Send + Sync + 'static {
        let received = Arc::clone(&self.0);
        move |warning| received.lock().expect("not poisoned").push(warning)
    }

    fn taken(&self) -> Vec<Warning> {
        std::mem::take(&mut *self.0.lock().expect("not poisoned"))
    }
}

/// The rows' data, in sequence order, as stored.
fn data_of(rows: &[StoredRow]) -> Vec<&str> {
    rows.iter().map(|row| row.data.as_str()).collect()
}
