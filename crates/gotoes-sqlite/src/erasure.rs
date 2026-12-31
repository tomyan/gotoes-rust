//! Erasure: of one aggregate's events, and of the events whose expiry has
//! passed, as the memory store erases (Go: `memorystore/erase_aggregate.go`,
//! `eraseExpired` and `erasable` of `memorystore/erase_expired.go`, and
//! `ErasableBefore` and `ExpiredErasureMargin` of `internal/store`).
//!
//! The margin and `erasable_before` are copies of
//! `gotoes::expired_erasure::MARGIN` and `erasable_before`, which the
//! memory store and `gotoes-postgres` use; this crate keeps its own until
//! they move with the shared store crate (`TIDY.md`, "2026-12-31, slice
//! T24", items 7 and 9).

use gotoes::{EraseScope, Event, Seq};
use rusqlite::{Connection, TransactionBehavior};
use time::{Duration, OffsetDateTime, PrimitiveDateTime};

use crate::sql::{self, storage};
use crate::{Error, SqliteStore};

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/erasure/aggregate_tests.rs"]
mod aggregate_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/erasure/expired_tests.rs"]
mod expired_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/erasure/tests.rs"]
mod tests;

/// How long past its expiry an event is kept before it is erased, so that
/// an event that has only just expired is not removed under a reader that
/// judged it live a moment before. Go: `store.ExpiredErasureMargin`, which
/// says it was chosen, not measured.
const EXPIRED_ERASURE_MARGIN: Duration = Duration::minutes(5);

impl<C> SqliteStore<C> {
    /// Deletes every event of exactly the aggregate `scope` names and
    /// returns the number deleted. Go: `Store.EraseAggregateEvents`.
    pub(crate) fn erase_aggregate(&self, scope: &EraseScope) -> Result<u64, Error> {
        sql::delete_aggregate(&self.database(), scope)
    }
}

/// Deletes the events whose expiry is more than the margin before `now`,
/// in one transaction, and returns how many. The erasure loop between
/// `start` and `close` runs it. Go: `eraseExpired`.
pub(crate) fn erase_expired_at(
    connection: &mut Connection,
    now: OffsetDateTime,
) -> Result<u64, Error> {
    let before = erasable_before(now);
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage)?;
    let erased: Vec<Seq> = sql::due(&transaction, before, |events| {
        events
            .filter_map(|event| match event {
                Ok(event) => erasable(&event, before).then_some(Ok(event.metadata.seq)),
                Err(error) => Some(Err(error)),
            })
            .collect::<Result<_, _>>()
    })??;
    for seq in &erased {
        sql::delete(&transaction, *seq)?;
    }
    transaction.commit().map_err(storage)?;
    Ok(u64::try_from(erased.len()).unwrap_or(u64::MAX))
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
