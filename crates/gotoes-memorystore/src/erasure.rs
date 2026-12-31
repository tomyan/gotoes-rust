//! Erasure: of one aggregate's events, and of the events whose expiry has
//! passed. Go: `memorystore/erase_aggregate.go` and `eraseExpired` of
//! `memorystore/erase_expired.go`. The rule of which events are due,
//! Go's `erasable` and `internal/store`'s `ErasableBefore`, is
//! `gotoes::EventMetadata::is_erasable` (founder decision 109).

use gotoes::{EraseScope, Event};
use time::OffsetDateTime;

use crate::MemoryStore;
use crate::store::{State, key_of};

#[cfg(test)]
mod aggregate_tests;
#[cfg(test)]
mod expired_tests;
#[cfg(test)]
mod tests;

// The margin's tests in `tests.rs`, which `gotoes-sqlite` also compiles,
// call `super::erasable_before`.
#[cfg(test)]
use gotoes::expired_erasure::erasable_before;

impl<C> MemoryStore<C> {
    /// Removes every event of exactly the aggregate `scope` names, with
    /// its idempotency key, and returns the number removed. Go:
    /// `Store.EraseAggregateEvents`, after `store.ValidateEraseScope`,
    /// which [`EraseScope::new`] applies.
    pub(crate) fn erase_aggregate(&self, scope: &EraseScope) -> u64 {
        remove(&mut self.write(), |event| {
            let metadata = &event.metadata;
            metadata.owner == scope.owner()
                && metadata.namespace == scope.namespace()
                && metadata.aggregate_type == scope.aggregate_type()
                && metadata.aggregate_id == scope.aggregate_id()
        })
    }
}

/// Removes the events that are erasable at `now`
/// ([`EventMetadata::is_erasable`](gotoes::EventMetadata::is_erasable)),
/// with their keys, and returns how many. The erasure loop between `start`
/// and `close` runs it. Go: `eraseExpired`.
pub(crate) fn erase_expired_at(state: &mut State, now: OffsetDateTime) -> u64 {
    remove(state, |event| event.metadata.is_erasable(now))
}

/// Removes the events `erased` accepts, with their keys, and returns how
/// many.
fn remove(state: &mut State, erased: impl Fn(&Event) -> bool) -> u64 {
    let State { events, keys, .. } = state;
    let before = events.len();
    events.retain(|event| {
        let keep = !erased(event);
        if !keep {
            keys.remove(&key_of(&event.metadata));
        }
        keep
    });
    u64::try_from(before - events.len()).unwrap_or(u64::MAX)
}
