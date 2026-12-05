//! GoToES for Rust: projections. A [`Fold`] reduces an already-authorised
//! event stream into application state with a [`Reducer`]. A [`Writer`]
//! appends the state of one projection scope as a [`Rollup`] event,
//! through a store's snapshot append, and a [`Loader`] resumes a live fold
//! of the scope from its latest rollup. This crate is a port of the Go
//! package `github.com/gotoesdev/gotoes/projection`; `MAPPING.md` at the
//! repository root lists each Go item and its form here.
//!
//! # Erasure
//!
//! A rollup is not exempt from physical erasure. A rebuilt rollup
//! supersedes an invalid rollup as the fast-load boundary, but the invalid
//! rollup must also be erased if its state contains personal data.
//! Applications must keep personal data out of rollup state, or rebuild
//! and erase the affected rollups when an input is erased. The crate does
//! not apply an automatic erasure cascade.
//!
//! # Examples
//!
//! The lowest price carriers quoted for a delivery, written as a rollup
//! and loaded again:
//!
//! ```
//! use std::num::NonZeroU32;
//!
//! use gotoes::{Event, EventParams, EventStore, Filter, Origin, Owners, Payload};
//! use gotoes_memorystore::MemoryStore;
//! use gotoes_projection::{Loader, ProjectionScope, Reducer, RollupState, Writer, WriterConfig};
//!
//! #[derive(serde::Serialize, serde::Deserialize)]
//! struct QuoteReceived {
//!     price_pence: u64,
//! }
//!
//! impl Payload for QuoteReceived {
//!     const SCHEMA_TYPE: &'static str = "quote_received_v1";
//! }
//!
//! #[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
//! struct Lowest(Option<u64>);
//!
//! impl RollupState for Lowest {
//!     const ROLLUP_SCHEMA_TYPE: &'static str = "lowest_quote_rollup_v1";
//! }
//!
//! struct LowestQuote;
//!
//! impl Reducer for LowestQuote {
//!     type State = Lowest;
//!     type Error = serde_json::Error;
//!
//!     fn initial(&self) -> Lowest {
//!         Lowest(None)
//!     }
//!
//!     fn reduce(&self, lowest: &Lowest, event: &Event) -> Result<Lowest, Self::Error> {
//!         let quote: QuoteReceived = serde_json::from_str(event.data.get())?;
//!         Ok(Lowest(Some(lowest.0.map_or(quote.price_pence, |pence| pence.min(quote.price_pence)))))
//!     }
//! }
//!
//! # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
//! let store = MemoryStore::new();
//! store.start()?;
//! for price_pence in [1250, 1175] {
//!     let quote = EventParams::new("delivery", "delivery-1", QuoteReceived { price_pence })
//!         .with_owner("team:demo")
//!         .with_namespace("quotes");
//!     store.add_event(quote).await?;
//! }
//!
//! let quotes = Filter::default()
//!     .with_owners(Owners::Only(vec!["team:demo".to_owned()]))
//!     .with_namespace("quotes")
//!     .with_aggregate_type("delivery")
//!     .with_aggregate_ids(["delivery-1"])
//!     .with_schema_types([QuoteReceived::SCHEMA_TYPE]);
//! let scope = ProjectionScope::try_from(quotes)?;
//! let origin = Origin::new("server:projection-runner");
//! let config = WriterConfig::new("lowest_quote", NonZeroU32::MIN, scope.clone(), origin)?;
//! let written = Writer::new(store.clone(), LowestQuote, config).write().await?;
//! assert_eq!(written.rollup.state, Lowest(Some(1175)));
//!
//! let mut loader = Loader::fast_load(&store, LowestQuote, &scope).await?;
//! loader.next().await.expect("the rollup")?;
//! assert_eq!(loader.state(), &Lowest(Some(1175)));
//! assert_eq!(loader.position().map(|seq| seq.get()), Some(2));
//! store.close();
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! # })?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod error;
mod fold;
mod go_json;
mod loader;
mod object_only;
mod reducer;
mod rollup;
mod rollup_id;
mod scope;
mod sha256;
mod writer;

pub use error::Error;
pub use fold::{Fold, FoldError, ReduceError};
pub use loader::{FastLoadError, Loader};
pub use reducer::Reducer;
pub use rollup::{Rollup, RollupState};
pub use rollup_id::rollup_id;
pub use scope::{ProjectionScope, ScopeError};
pub use writer::{WriteError, WriteResult, Writer, WriterConfig, WriterConfigError};
