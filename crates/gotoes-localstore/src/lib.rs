//! GoToES for Rust: the machinery the stores that hold their own events
//! share, in memory or in a local database.
//!
//! This crate is for the stores' implementations, not for code that uses a
//! store: `gotoes-memorystore`, `gotoes-sqlite` and the Durable Object
//! store, `gotoes-durableobject`, use it; no other crate is to depend on
//! it. In Go these are private parts of `memorystore` and of
//! `internal/store`; `MAPPING.md` at the repository root, Area L, lists
//! each Go item and its form here.
//!
//! It holds the live streams' registrations and their wake-up
//! ([`Subscribers`], [`Subscription`]), the stream a query gives and its
//! [`QueryStart`](gotoes::QueryStart) answers ([`QueryStream`],
//! [`Started`]), the lifecycle and its erasure of expired events
//! ([`Lifecycle`]), and the rules of an append's batch
//! ([`accept_batch`]). Three traits say what the machinery asks of a store:
//! [`LiveSource`], [`StoredKeys`] and [`EraseExpired`]. A store's own
//! failure of a read comes back as [`Error::Store`].
//!
//! # Examples
//!
//! The registration of a live stream for quotes from carriers, and its
//! removal when it is dropped:
//!
//! ```
//! use gotoes::query_rules::Selection;
//! use gotoes::{Filter, QueryOptions};
//! use gotoes_localstore::Subscribers;
//! use time::OffsetDateTime;
//!
//! let quotes = vec![Filter::default().with_namespace("quotes")];
//! let options = QueryOptions::default();
//! let now = OffsetDateTime::now_utc();
//! let selection = Selection::new(
//!     quotes,
//!     &options,
//!     now,
//!     std::iter::empty::<Result<&gotoes::Event, gotoes::NotSupported>>(),
//! )
//! .expect("a selection");
//!
//! let subscribers = Subscribers::default();
//! let subscription = subscribers.register(selection);
//! assert_eq!(subscribers.len(), 1);
//! drop(subscription);
//! assert!(subscribers.is_empty());
//! ```

mod append;
mod error;
#[cfg(test)]
mod fixture_tests;
mod lifecycle;
mod live;
mod stream;

pub use append::{StoredEvent, StoredKeys, accept_batch};
pub use error::{Error, StartError};
pub use lifecycle::{EraseExpired, Lifecycle};
pub use live::{LiveSource, Subscribers, Subscription};
pub use stream::{QueryStream, Started};
