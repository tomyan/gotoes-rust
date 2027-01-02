//! GoToES for Rust: an event store in one `SQLite` database, in a file or
//! held in memory.
//!
//! The store, [`SqliteStore`], implements the store traits of `gotoes` with
//! the behaviour of the memory store (`gotoes-memorystore`): appends of one
//! event and of a batch, with idempotency and sequence references;
//! historical and live queries with filters and start positions, as a
//! [`QueryStream`]; reads by sequence; the snapshot append; and erasure of
//! one aggregate. The selection of a query's events and where it starts
//! are the rules of `gotoes::query_rules`, which the memory store shares:
//! each read's statements select its rows with the same rules written in
//! SQL, over indexes, and the rules are applied again to the rows read.
//! Sequences come from a one-row counter moved in each append's
//! transaction, so they are given in order with no gap and never again;
//! [`OpenOptions::seeded_after`] starts them above 0, for a fork of a
//! document (founder decision 97). Live queries are served between
//! [`SqliteStore::start`] and [`SqliteStore::close`], which also run the
//! erasure of expired events. Every SQL statement is in one private
//! module, which the Durable Object store, `gotoes-durableobject`, also
//! compiles and runs.
//!
//! # Runtimes
//!
//! The store runs `SQLite` on the thread that polls its futures and
//! streams, and each of its futures completes the first time it is
//! polled. A statement on a file that meets another connection's lock
//! waits for it up to 1 s ([`OpenOptions::open`]), and a call waits for
//! the store's own lock while another call holds it. On a Tokio runtime
//! with worker threads, those waits run through
//! `tokio::task::block_in_place`, which hands the worker's other tasks,
//! timers and sockets to another thread meanwhile. On a current-thread
//! runtime they cannot be handed on: the wait holds the runtime's only
//! thread, and every other task and timer on it waits as long. An
//! application that shares a file with another writer, such as an
//! operator's `sqlite3` shell, serves the store from a runtime with worker
//! threads.
//!
//! Because of `block_in_place`, a call panics where Tokio forbids it: on a
//! runtime with worker threads, in a `tokio::task::LocalSet` driven by the
//! runtime's `block_on` (or `LocalSet::block_on`), and in a current-thread
//! runtime's `block_on` while a multi-thread runtime's handle is entered.
//! Calls on a thread of the blocking pool (`spawn_blocking`) are not
//! affected.
//!
//! # Examples
//!
//! Two carriers' quotes for one delivery, the read of the latest one, and
//! a live read that sees a third:
//!
//! ```
//! use std::num::NonZeroU32;
//!
//! use futures_util::StreamExt;
//! use gotoes::{Delivery, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Start};
//! use gotoes_sqlite::SqliteStore;
//!
//! #[derive(serde::Serialize)]
//! struct QuoteReceived {
//!     carrier: String,
//!     price: String,
//! }
//!
//! impl Payload for QuoteReceived {
//!     const SCHEMA_TYPE: &'static str = "quote_received_v1";
//! }
//!
//! let quote = |carrier: &str, price: &str| {
//!     let payload = QuoteReceived { carrier: carrier.into(), price: price.into() };
//!     EventParams::new("delivery", "delivery-1", payload).with_namespace("quotes")
//! };
//!
//! # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
//! let store = SqliteStore::open_in_memory()?;
//! store.start()?;
//! let batch: EventBatch = [quote("acme", "12.50"), quote("swift", "11.75")].into_iter().collect();
//! store.add_event_batch(batch).await?;
//!
//! let delivery = Filter::default().with_aggregate_ids(["delivery-1"]);
//! let latest = QueryOptions::default()
//!     .with_start(Start::LatestN(NonZeroU32::MIN))
//!     .with_delivery(Delivery::Live);
//! let mut quotes = store.query_events(vec![delivery], latest).await;
//! let swift = quotes.next().await.expect("an event")?;
//! assert_eq!(swift.event.data.get(), r#"{"carrier":"swift","price":"11.75"}"#);
//!
//! store.add_event(quote("rapid", "10.90")).await?;
//! let rapid = quotes.next().await.expect("an event")?;
//! assert!(rapid.state.online);
//! store.close();
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! # })?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

/// The name of one of the store's tables or indexes, as a string literal:
/// the shared statements (`common`) name them through this macro, and the
/// Durable Object store's names them with a prefix (`MAPPING.md`, Area O,
/// "Table names").
macro_rules! table {
    (events) => {
        "events"
    };
    (sequence_counter) => {
        "sequence_counter"
    };
    (schema_version) => {
        "schema_version"
    };
    (events_by_aggregate_id) => {
        "events_by_aggregate_id"
    };
    (events_by_schema_type) => {
        "events_by_schema_type"
    };
    (events_by_expiry) => {
        "events_by_expiry"
    };
}

mod append;
mod common;
mod connection;
#[cfg(test)]
mod counter_tests;
mod erasure;
// Go's `erasure_overdue` rule and its detail's text, kept in the
// PostgreSQL store and shared with this store's health (factoring
// finding 192).
#[path = "../../gotoes-postgres/src/erasure_overdue.rs"]
mod erasure_overdue;
mod error;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/filter_contract_tests.rs"]
mod filter_contract_tests;
#[cfg(test)]
mod fixture_tests;
mod health;
mod lifecycle;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/limit_tests.rs"]
mod limit_tests;
mod live;
mod open;
mod query;
#[cfg(test)]
mod reads_tests;
#[cfg(test)]
mod row_tests;
mod runtime;
#[cfg(test)]
mod select_tests;
#[cfg(test)]
mod storage_tests;
mod store;
mod stream;
mod traits;
mod unusable;

pub use error::Error;
pub use lifecycle::StartError;
pub use open::{OpenError, OpenOptions};
pub use store::SqliteStore;
pub use stream::QueryStream;
pub use unusable::UnusableDatabase;
