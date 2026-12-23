//! GoToES for Rust: an event store held in memory, for tests and
//! development.
//! This crate is a port of the Go package
//! `github.com/gotoesdev/gotoes/memorystore`; `MAPPING.md` at the
//! repository root lists each Go item and its form here.
//!
//! The store, [`MemoryStore`], implements the store traits of `gotoes`:
//! appends of one event and of a batch, with idempotency and sequence
//! references; historical and live queries with filters and start
//! positions, as a [`QueryStream`]; reads by sequence; the snapshot
//! append; and erasure of one aggregate. Live queries are served between
//! [`MemoryStore::start`] and [`MemoryStore::close`], which also run the
//! erasure of expired events.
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
//! # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
//! let store = MemoryStore::new();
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

mod append;
mod erasure;
mod error;
#[cfg(test)]
mod filter_contract_tests;
#[cfg(test)]
mod fixture_tests;
mod latest_schema;
mod lifecycle;
#[cfg(test)]
mod limit_tests;
mod live;
mod query;
mod selection;
mod start;
mod store;
mod stream;
mod traits;
mod visibility;
mod window;

pub use error::Error;
pub use lifecycle::StartError;
pub use store::MemoryStore;
pub use stream::QueryStream;
