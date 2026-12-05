//! GoToES for Rust: an event store held in memory, for tests, development,
//! and an application that keeps its events for the life of its process.
//! This crate is a port of the Go package
//! `github.com/gotoesdev/gotoes/memorystore`; `MAPPING.md` at the
//! repository root lists each Go item and its form here.
//!
//! So far it holds the store's core: appends of one event and of a batch,
//! with idempotency and sequence references; historical reads with filters
//! and start positions; reads by sequence; and erasure, of one aggregate
//! and of expired events. Live streams, starting and closing the store,
//! and the store traits of `gotoes` come in later slices.
//!
//! # Examples
//!
//! Two carriers' quotes for one delivery, and the read of the latest one:
//!
//! ```
//! use std::num::NonZeroU32;
//!
//! use gotoes::{EventParams, Filter, Payload, QueryOptions, Start};
//! use gotoes_memorystore::MemoryStore;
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
//! let store = MemoryStore::new();
//! store.add_event_batch([quote("acme", "12.50"), quote("swift", "11.75")])?;
//!
//! let delivery = Filter::default().with_aggregate_ids(["delivery-1"]);
//! let latest = QueryOptions::default().with_start(Start::LatestN(NonZeroU32::MIN));
//! let events = store.query_events(&[delivery], &latest)?;
//! assert_eq!(events.len(), 1);
//! assert_eq!(events[0].data.get(), r#"{"carrier":"swift","price":"11.75"}"#);
//! # Ok::<(), gotoes_memorystore::Error>(())
//! ```

mod append;
mod erasure;
mod error;
#[cfg(test)]
mod fixture_tests;
mod latest_schema;
mod query;
mod store;

pub use erasure::{AggregateScope, EraseScopeError};
pub use error::Error;
pub use store::MemoryStore;
