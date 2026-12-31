//! Erasure: of one aggregate's events, and of the events whose expiry has
//! passed, as the memory store erases (Go: `memorystore/erase_aggregate.go`
//! and `eraseExpired` of `memorystore/erase_expired.go`). The rule of which
//! events are due, Go's `erasable` and `internal/store`'s `ErasableBefore`,
//! is `gotoes::EventMetadata::is_erasable` (founder decision 109).

use gotoes::expired_erasure::erasable_before;
use gotoes::{EraseScope, Seq};
use time::OffsetDateTime;

use super::database::Database;
use super::sql;
use super::store::Store;
use crate::Error;

impl<D: Database, C> Store<D, C> {
    /// Deletes every event of exactly the aggregate `scope` names and
    /// returns the number deleted. Go: `Store.EraseAggregateEvents`.
    pub(crate) fn erase_aggregate(&self, scope: &EraseScope) -> Result<u64, Error> {
        sql::delete_aggregate(&*self.database(), scope)
    }
}

/// Deletes the events that are erasable at `now`
/// ([`EventMetadata::is_erasable`](gotoes::EventMetadata::is_erasable)), in
/// one transaction, and returns how many. Go: `eraseExpired`.
pub(crate) fn erase_expired_at<D: Database>(
    database: &mut D,
    now: OffsetDateTime,
) -> Result<u64, Error> {
    let before = erasable_before(now);
    database.transaction(|database| {
        let erased: Vec<Seq> = sql::due(database, before, |events| {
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
            sql::delete(database, *seq)?;
        }
        Ok(u64::try_from(erased.len()).unwrap_or(u64::MAX))
    })
}
