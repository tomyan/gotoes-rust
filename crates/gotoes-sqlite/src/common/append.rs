//! Appending one event or a batch: the memory store's rules (Go:
//! `memorystore/append.go`), `gotoes-localstore`'s [`accept_batch`], in one
//! transaction of the database.

use std::borrow::Cow;

use gotoes::{Clock, Event, EventBatch, EventKey, Seq};
use gotoes_localstore::{StoredEvent, StoredKeys, accept_batch};

use super::database::Database;
use super::sql;
use super::store::Store;
use crate::Error;

#[cfg(test)]
mod tests;

/// The stored keys of a database, read in the append's transaction.
struct Keys<'d, D: ?Sized>(&'d D);

impl<D: Database, C: Clock> Store<D, C> {
    /// Appends `batch`, whole or not at all, and returns the sequences of
    /// its events in batch order, as the memory store's append does. Go:
    /// `Store.AddEventBatch`.
    ///
    /// One transaction, which holds the database's write lock before it
    /// reads the counter: each event is prepared and refused or accepted as
    /// the memory store's are, then the events are refused as a whole by
    /// `refuse` (the Durable Object store's size check; the `SQLite` store
    /// has none) or past the store's last sequence, the rows are inserted,
    /// the counter moves to the last sequence given, and the transaction
    /// commits. A refusal or a failure rolls the transaction back. Once
    /// committed, the events wake every live stream that would deliver one.
    pub(crate) fn append(
        &self,
        batch: EventBatch,
        refuse: impl FnOnce(&[Event]) -> Result<(), Error>,
    ) -> Result<Vec<Seq>, Error> {
        let shared = self.shared();
        let (accepted, now) = shared.database().transaction(|database| {
            let now = shared.clock.now();
            let highest = sql::highest(database)?;
            let keys = Keys(database);
            let markers = shared.markers.as_ref();
            let accepted =
                accept_batch(batch, &keys, highest, now, markers).map_err(Error::from_local)?;
            refuse(&accepted)?;
            within(&accepted, shared.last_seq)?;
            sql::insert(database, &accepted)?;
            Ok((accepted, now))
        })?;
        shared.subscribers().wake(&accepted, now);
        Ok(accepted.iter().map(|event| event.metadata.seq).collect())
    }
}

/// [`Error::SequencesExhausted`] when an event of `accepted` has a sequence
/// above `last_seq`, the highest the store may give.
pub(crate) fn within(accepted: &[Event], last_seq: i64) -> Result<(), Error> {
    match accepted.last() {
        Some(last) if last.metadata.seq.get() > last_seq => Err(Error::SequencesExhausted),
        _ => Ok(()),
    }
}

impl<D: Database + ?Sized> StoredKeys for Keys<'_, D> {
    type Error = Error;

    /// The stored event with `key`, the row read handed over; a stored
    /// sequence that is not a [`Seq`] is reported as none.
    fn stored(&self, key: &EventKey) -> Result<Option<StoredEvent<'_>>, Error> {
        let stored = sql::stored_by_key(self.0, key)?;
        Ok(stored.map(|(schema_type, data, seq)| StoredEvent {
            schema_type: Cow::Owned(schema_type),
            data: Cow::Owned(data.into_bytes()),
            seq: Seq::try_from(seq).ok(),
        }))
    }
}
