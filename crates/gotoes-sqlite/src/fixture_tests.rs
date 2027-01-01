//! Payloads and helpers the crate's tests share: quotes from carriers for
//! a delivery, as the Go repository's examples use. The memory store's
//! unit tests run on this store, compiled from its files with `#[path]`;
//! they reach the store through the fixture interface the memory store's
//! `fixture_tests.rs` names, so this file gives the same names, and gives
//! the store the constructors the tests call. The half that does not
//! depend on the store is the memory store's `fixture_tests/shared_tests.rs`,
//! compiled here with `#[path]`.

use std::sync::Arc;

use gotoes::{Clock, SystemClock};

use crate::store::MarkerSource;
use crate::{OpenOptions, SqliteStore};

#[path = "../../gotoes-memorystore/src/fixture_tests/shared_tests.rs"]
mod shared_tests;
pub(crate) use shared_tests::{
    Blocking, DEADLINE, DeliveryStep, QuoteReceived, QuoteRevised, accepting, all_events, ids,
    live_from, next, next_ids, next_seqs, ordering, quote, quote_received, ready, scope, seq, seqs,
    started, step,
};

/// The store the shared test files run on.
pub(crate) type Store<C = SystemClock> = SqliteStore<C>;

/// The name of the store at the start of its `StartError` texts.
pub(crate) const STORE_PREFIX: &str = "sqlite";

/// What `Debug` writes for a store.
pub(crate) const STORE_DEBUG: &str = "SqliteStore { .. }";

/// An empty store in memory on the system clock.
pub(crate) fn empty_store() -> Store {
    SqliteStore::open_in_memory().expect("an empty store in memory")
}

/// The number of live streams registered with the store.
pub(crate) fn subscriber_count<C>(store: &Store<C>) -> usize {
    store.shared().subscribers().len()
}

/// Holds the database's lock until the guard is dropped, so that an
/// append or a read waits.
pub(crate) fn hold_store_lock<C>(
    store: &Store<C>,
) -> std::sync::MutexGuard<'_, crate::connection::StoreConnection> {
    store.database()
}

/// One run of the erasure of expired events at `now`: how many it erased.
pub(crate) fn erase_expired<C>(store: &Store<C>, now: time::OffsetDateTime) -> u64 {
    crate::erasure::erase_expired_at(&mut store.database(), now).expect("a run")
}

impl SqliteStore {
    /// An empty store in memory on the system clock: the memory store's
    /// `MemoryStore::new`, which the shared tests call.
    pub(crate) fn new() -> Self {
        Self::open_in_memory().expect("an empty store in memory")
    }
}

impl<C: Clock> SqliteStore<C> {
    /// An empty store in memory on `clock`: `MemoryStore::with_clock`.
    pub(crate) fn with_clock(clock: C) -> Self {
        OpenOptions::new()
            .clock(clock)
            .open_in_memory()
            .expect("an empty store in memory")
    }
}

/// Sets the store's counter, the highest sequence given, to `highest`.
pub(crate) fn set_highest<C>(store: &SqliteStore<C>, highest: i64) {
    store
        .database()
        .execute(
            "UPDATE sequence_counter SET last_seq = ?1 WHERE only = 1",
            [highest],
        )
        .expect("the counter set");
}

/// The answer to `sql`, a query of one integer.
pub(crate) fn integer<C>(store: &SqliteStore<C>, sql: &str) -> i64 {
    store
        .database()
        .query_row(sql, [], |row| row.get(0))
        .expect("an integer")
}

/// The IDs of every event the store holds, expired or not, in sequence
/// order. Go: `StoredIDs` (`export_test.go`).
pub(crate) fn stored_ids<C>(store: &Store<C>) -> Vec<String> {
    let database = store.database();
    let mut statement = database
        .prepare("SELECT id FROM events ORDER BY seq")
        .expect("a statement");
    statement
        .query_map([], |row| row.get(0))
        .expect("the rows")
        .collect::<Result<_, _>>()
        .expect("the IDs")
}

/// The number of keys the store holds: one for each row, as the table's
/// keys are unique.
pub(crate) fn stored_keys<C>(store: &Store<C>) -> usize {
    usize::try_from(integer(store, "SELECT COUNT(*) FROM events")).expect("a count")
}

/// A store whose every marker is `marker`. Go: `NewWithSeqRefMarkers`
/// with a fixed source.
pub(crate) fn store_with_marker(marker: i64) -> Store {
    store_with_markers(move || Ok(marker))
}

/// An empty store in memory on the system clock that draws its markers
/// from `markers`. Go: `NewWithSeqRefMarkers`.
pub(crate) fn store_with_markers(
    markers: impl Fn() -> Result<i64, gotoes::DrawMarkerError> + Send + Sync + 'static,
) -> Store {
    let markers: Arc<MarkerSource> = Arc::new(markers);
    OpenOptions::new()
        .open_in_memory_with(markers)
        .expect("an empty store in memory")
}
