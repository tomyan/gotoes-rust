//! GoToES for Rust: an event store in a Cloudflare Durable Object's `SQLite`
//! storage, for an application's own Durable Object (founder decision
//! 101).
//!
//! The store, [`DurableObjectStore`], implements the store traits of
//! `gotoes` with the behaviour of the `SQLite` store (`gotoes-sqlite`), whose
//! statements, append, reads and live reads it runs: one copy of that code,
//! compiled into both crates. It adds what a Durable Object asks for: an
//! event's row is at most [`EVENT_SIZE_LIMIT`] bytes (founder decision 100),
//! sequences and seeds are at most [`SEQ_LIMIT`], the largest integer a
//! JavaScript number holds exactly, and the erasure of expired events runs
//! on the object's alarm, through [`DurableObjectStore::run_alarm`] (founder
//! decision 99), not on a loop. Its clock, [`WorkersClock`], sleeps on
//! JavaScript's `setTimeout`.
//!
//! The crate is built for wasm32-unknown-unknown. It also builds natively,
//! for the workspace's checks, but no Durable Object storage exists there.
//!
//! # Examples
//!
//! The store opened in an object's constructor, an append of a carrier's
//! quote, and the alarm handler:
//!
//! ```no_run
//! use gotoes::{EventParams, EventStore, Payload, Seq};
//! use gotoes_durableobject::DurableObjectStore;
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
//! async fn quote(store: &DurableObjectStore) -> Result<Seq, gotoes_durableobject::Error> {
//!     let quote = QuoteReceived { carrier: "acme".into(), price: "12.50".into() };
//!     store.add_event(EventParams::new("delivery", "delivery-1", quote)).await
//! }
//!
//! async fn alarm(store: &DurableObjectStore) -> Result<(), gotoes_durableobject::Error> {
//!     store.run_alarm().await?;
//!     Ok(())
//! }
//! ```

/// The name of one of the store's tables or indexes, as a string literal:
/// the shared statements (`common`) name them through this macro. In a
/// Durable Object the tables are beside the application's own, so each
/// name has the prefix `gotoes_` (`MAPPING.md`, Area O, "Table names").
macro_rules! table {
    (events) => {
        "gotoes_events"
    };
    (sequence_counter) => {
        "gotoes_sequence_counter"
    };
    (schema_version) => {
        "gotoes_schema_version"
    };
    (events_by_aggregate_id) => {
        "gotoes_events_by_aggregate_id"
    };
    (events_by_schema_type) => {
        "gotoes_events_by_schema_type"
    };
    (events_by_expiry) => {
        "gotoes_events_by_expiry"
    };
}

mod alarm;
mod binding;
mod clock;
#[path = "../../gotoes-sqlite/src/common/mod.rs"]
mod common;
mod error;
mod limits;
mod open;
mod open_error;
mod store;
mod stream;
#[cfg(test)]
mod table_names_tests;
mod traits;
mod unusable;

pub use clock::{WorkersClock, WorkersSleep};
pub use error::Error;
pub use limits::{EVENT_SIZE_LIMIT, SEQ_LIMIT};
pub use open::OpenOptions;
pub use open_error::OpenError;
pub use store::DurableObjectStore;
pub use stream::QueryStream;
pub use unusable::UnusableDatabase;
