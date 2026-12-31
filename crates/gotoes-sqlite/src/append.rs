//! Appending one event or a batch: the memory store's rules (Go:
//! `memorystore/append.go`), `gotoes-localstore`'s [`accept_batch`], in one
//! transaction of the database.

use std::borrow::Cow;

use gotoes::{Clock, EventBatch, EventKey, Seq};
use gotoes_localstore::{StoredEvent, StoredKeys, accept_batch};
use rusqlite::{Connection, TransactionBehavior};

use crate::sql::{self, storage};
use crate::{Error, SqliteStore};

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/batch_tests.rs"]
mod batch_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/idempotency_tests.rs"]
mod idempotency_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/random_seq_ref_tests.rs"]
mod random_seq_ref_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/seq_ref_tests.rs"]
mod seq_ref_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/tests.rs"]
mod tests;

/// The stored keys of a database, read on `Connection`, a foreign type.
struct Keys<'c>(&'c Connection);

impl<C: Clock> SqliteStore<C> {
    /// Appends `batch`, whole or not at all, and returns the sequences of
    /// its events in batch order, as the memory store's append does. Go:
    /// `Store.AddEventBatch`.
    ///
    /// One transaction, which takes `SQLite`'s write lock before it reads
    /// the counter: each event is prepared and refused or accepted as the
    /// memory store's are, the rows are inserted, the counter moves to the
    /// last sequence given, and the transaction commits. A refusal or a
    /// failure drops the transaction, which rolls back. Once committed, the
    /// events wake every live stream that would deliver one.
    pub(crate) fn append(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        let shared = self.shared();
        let mut connection = shared.database();
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage)?;
        let now = shared.clock.now();
        let highest = sql::highest(&transaction)?;
        let keys = Keys(&transaction);
        let markers = shared.markers.as_ref();
        let accepted =
            accept_batch(batch, &keys, highest, now, markers).map_err(Error::from_local)?;
        sql::insert(&transaction, &accepted)?;
        transaction.commit().map_err(storage)?;
        shared.subscribers().wake(&accepted, now);
        Ok(accepted.iter().map(|event| event.metadata.seq).collect())
    }
}

impl StoredKeys for Keys<'_> {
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
