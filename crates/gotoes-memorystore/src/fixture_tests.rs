//! Payloads and helpers the crate's tests share: quotes from carriers for
//! a delivery, as the Go repository's examples use.
//!
//! `gotoes-sqlite` compiles most of this crate's test files with `#[path]`
//! and gives them a `fixture_tests.rs` of its own with the same names. The
//! test files reach the store only through the crate's public items and
//! the fixture interface below (`Store`, `empty_store`, `STORE_PREFIX`,
//! `STORE_DEBUG`, `subscriber_count`, `hold_store_lock`, `set_highest`,
//! `erase_expired`, `stored_ids`, `stored_keys`, `store_with_marker`,
//! `store_with_markers`), never through a private name, so that each
//! crate's private items are its own. `Store::new` and `Store::with_clock`
//! are the memory store's public constructors; `gotoes-sqlite`'s fixture
//! gives its store the same two. The half that does not depend on the
//! store is `fixture_tests/shared_tests.rs`, which both fixtures compile
//! and re-export.

use std::sync::Arc;

use gotoes::SystemClock;

use crate::MemoryStore;

mod shared_tests;
pub(crate) use shared_tests::{
    Blocking, DEADLINE, DeliveryStep, Now, QuoteReceived, QuoteRevised, accepting, all_events, ids,
    live_from, next, next_ids, next_seqs, ordering, quote, quote_received, ready, scope, seq, seqs,
    started, step,
};

/// The store the shared test files run on.
pub(crate) type Store<C = SystemClock> = MemoryStore<C>;

/// The name of the store at the start of its `StartError` texts.
pub(crate) const STORE_PREFIX: &str = "memorystore";

/// What `Debug` writes for a store.
pub(crate) const STORE_DEBUG: &str = "MemoryStore { .. }";

/// An empty store on the system clock, made by `Default`.
pub(crate) fn empty_store() -> Store {
    MemoryStore::default()
}

/// The number of live streams registered with the store.
pub(crate) fn subscriber_count<C>(store: &Store<C>) -> usize {
    store.shared().subscribers().len()
}

/// Holds the store's lock until the guard is dropped, so that an append
/// or a read waits.
pub(crate) fn hold_store_lock<C>(
    store: &Store<C>,
) -> std::sync::RwLockWriteGuard<'_, crate::store::State> {
    store.write()
}

/// Sets the highest sequence the store has assigned to `highest`.
pub(crate) fn set_highest<C>(store: &Store<C>, highest: i64) {
    store.write().highest = Some(seq(highest));
}

/// One run of the erasure of expired events at `now`: how many it erased.
pub(crate) fn erase_expired<C>(store: &Store<C>, now: time::OffsetDateTime) -> u64 {
    crate::erasure::erase_expired_at(&mut store.write(), now)
}

/// The IDs of every event the store holds, expired or not, in sequence
/// order. Go: `StoredIDs` (`export_test.go`).
pub(crate) fn stored_ids<C>(store: &MemoryStore<C>) -> Vec<String> {
    ids(&store.read().events)
}

/// The number of keys in the store's idempotency index.
pub(crate) fn stored_keys<C>(store: &MemoryStore<C>) -> usize {
    store.read().keys.len()
}

/// A store whose every marker is `marker`. Go: `NewWithSeqRefMarkers`
/// with a fixed source.
pub(crate) fn store_with_marker(marker: i64) -> MemoryStore {
    store_with_markers(move || Ok(marker))
}

/// A store on the system clock that draws its markers from `markers`. Go:
/// `NewWithSeqRefMarkers`.
pub(crate) fn store_with_markers(
    markers: impl Fn() -> Result<i64, gotoes::DrawMarkerError> + Send + Sync + 'static,
) -> MemoryStore {
    MemoryStore::with_parts(SystemClock, Arc::new(markers))
}
