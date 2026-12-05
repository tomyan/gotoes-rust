//! Erasure: of one aggregate's events, and of the events whose expiry has
//! passed. Go: `memorystore/erase_aggregate.go`, `eraseExpired` and
//! `erasable` of `memorystore/erase_expired.go`, and `ErasableBefore` and
//! `ExpiredErasureMargin` of `internal/store`.
//!
//! The rules of `internal/store` are private copies of `gotoes-postgres`'s
//! (`erasure::expiry`); both belong in `gotoes` (`TIDY.md`, "2026-12-05,
//! slice M1", item 2).

use gotoes::{EraseScope, Event};
use time::{Duration, OffsetDateTime, PrimitiveDateTime};

use crate::MemoryStore;
use crate::append::key_of;
use crate::store::State;

#[cfg(test)]
mod aggregate_tests;
#[cfg(test)]
mod expired_tests;
#[cfg(test)]
mod tests;

/// How long past its expiry an event is kept before it is erased, so that
/// an event that has only just expired is not removed under a reader that
/// judged it live a moment before. Go: `store.ExpiredErasureMargin`, which
/// says it was chosen, not measured.
const EXPIRED_ERASURE_MARGIN: Duration = Duration::minutes(5);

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

/// Removes the events whose expiry is more than the margin before `now`,
/// with their keys, and returns how many. The erasure loop between
/// `start` and `close` runs it. Go: `eraseExpired`.
pub(crate) fn erase_expired_at(state: &mut State, now: OffsetDateTime) -> u64 {
    let before = erasable_before(now);
    remove(state, |event| erasable(event, before))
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

/// The expiry before which an event may be erased at `now`: the margin
/// before it. Go: `store.ErasableBefore`. A result before the earliest time
/// `OffsetDateTime` holds is that time, and one after the latest is the
/// latest.
fn erasable_before(now: OffsetDateTime) -> OffsetDateTime {
    let instant = now.unix_timestamp_nanos() - EXPIRED_ERASURE_MARGIN.whole_nanoseconds();
    OffsetDateTime::from_unix_timestamp_nanos(instant).unwrap_or(if instant.is_negative() {
        PrimitiveDateTime::MIN.assume_utc()
    } else {
        PrimitiveDateTime::MAX.assume_utc()
    })
}

/// Whether `event`'s expiry is before `before`. Go: `erasable`.
fn erasable(event: &Event, before: OffsetDateTime) -> bool {
    event
        .metadata
        .erasure
        .as_ref()
        .and_then(|erasure| erasure.expires_at)
        .is_some_and(|expires_at| expires_at < before)
}
