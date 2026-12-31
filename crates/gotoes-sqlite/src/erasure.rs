//! Erasure: of one aggregate's events, and of the events whose expiry has
//! passed, as the memory store erases (Go: `memorystore/erase_aggregate.go`
//! and `eraseExpired` of `memorystore/erase_expired.go`). The rule of which
//! events are due, Go's `erasable` and `internal/store`'s `ErasableBefore`,
//! is `gotoes::EventMetadata::is_erasable` (founder decision 109).

use gotoes::expired_erasure::erasable_before;
use gotoes::{EraseScope, Seq};
use rusqlite::{Connection, TransactionBehavior};
use time::OffsetDateTime;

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

impl<C> SqliteStore<C> {
    /// Deletes every event of exactly the aggregate `scope` names and
    /// returns the number deleted. Go: `Store.EraseAggregateEvents`.
    pub(crate) fn erase_aggregate(&self, scope: &EraseScope) -> Result<u64, Error> {
        sql::delete_aggregate(&self.database(), scope)
    }
}

/// Deletes the events that are erasable at `now`
/// ([`EventMetadata::is_erasable`](gotoes::EventMetadata::is_erasable)), in
/// one transaction, and returns how many. The erasure loop between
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
                Ok(event) => event
                    .metadata
                    .is_erasable(now)
                    .then_some(Ok(event.metadata.seq)),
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
