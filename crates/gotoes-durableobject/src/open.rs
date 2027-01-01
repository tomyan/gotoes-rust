//! Opening a store on a Durable Object's storage: its options, and the
//! tables, schema version and counter the open makes or checks, as the
//! `SQLite` store's open does on a file.

use std::sync::Arc;

use gotoes::{Clock, Seq, random_seq_ref_marker};
use gotoes_localstore::Lifecycle;
use worker::Storage;
use worker::send::SendWrapper;

use crate::alarm::Alarm;
use crate::binding::{ObjectStorage, Sql};
use crate::common::{Settings, Store, prepare};
use crate::{DurableObjectStore, OpenError, SEQ_LIMIT, WorkersClock, limits};

#[cfg(test)]
mod tests;

/// How a [`DurableObjectStore`] is opened: the clock it reads and the seed
/// of its sequences, as `std::fs::OpenOptions` says how a file is opened.
///
/// # Examples
///
/// A store for a fork of a delivery's quotes taken at sequence 120, whose
/// first quote is sequence 121, opened in the object's constructor:
///
/// ```no_run
/// use gotoes::Seq;
/// use gotoes_durableobject::{DurableObjectStore, OpenOptions};
///
/// fn open(state: &worker::State) -> Result<DurableObjectStore, Box<dyn std::error::Error>> {
///     let store = OpenOptions::new().seeded_after(Seq::try_from(120)?).open(state.storage())?;
///     Ok(store)
/// }
/// ```
#[derive(Debug, Clone)]
pub struct OpenOptions<C = WorkersClock> {
    clock: C,
    seed: Option<Seq>,
}

impl OpenOptions {
    /// The options of [`DurableObjectStore::open`]: the Workers clock, and
    /// sequences from 1.
    #[must_use]
    pub fn new() -> Self {
        Self {
            clock: WorkersClock,
            seed: None,
        }
    }
}

impl Default for OpenOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Clock> OpenOptions<C> {
    /// The store reads the time from `clock` (the creation times of events,
    /// their expiry, and the erasure's time).
    #[must_use]
    pub fn clock<D: Clock>(self, clock: D) -> OpenOptions<D> {
        OpenOptions {
            clock,
            seed: self.seed,
        }
    }

    /// The store's sequences start after `seq`, for a fork of a document
    /// taken at `seq` (founder decision 97): its first event is `seq + 1`,
    /// and reads at or below `seq` find nothing, as for erased sequences.
    /// On a database created before, the seed is checked, not applied.
    #[must_use]
    pub fn seeded_after(self, seq: Seq) -> Self {
        Self {
            seed: Some(seq),
            ..self
        }
    }

    /// Opens the store on `storage`, the object's storage: its tables are
    /// created there, or those a store made before are checked, in one
    /// transaction, so that a refusal writes nothing. The store serves live
    /// queries from here on. The object's storage must be `SQLite`-backed
    /// (its class is listed under `new_sqlite_classes` in the Wrangler
    /// file): `worker::Storage::sql` throws otherwise, and the exception
    /// passes out of this call (`TIDY.md`, "2026-12-31, slice DO2").
    ///
    /// # Errors
    ///
    /// [`OpenError::SeedOutOfRange`] for a seed above [`SEQ_LIMIT`];
    /// [`OpenError::SeedMismatch`] for a seed other than the database's;
    /// [`OpenError::Storage`] when the storage refuses a statement;
    /// [`OpenError::Unusable`] when its tables are not ones this store
    /// wrote (among them, tables whose schema version is not 1, the one
    /// version this store reads and writes).
    pub fn open(self, storage: Storage) -> Result<DurableObjectStore<C>, OpenError> {
        limits::check_seed(self.seed)?;
        let storage: ObjectStorage = Arc::new(SendWrapper::new(storage));
        let mut database = Sql::new(Arc::clone(&storage));
        prepare(&mut database, self.seed)?;
        let settings = Settings {
            clock: self.clock,
            markers: Arc::new(random_seq_ref_marker),
            lifecycle: Lifecycle::live_only(),
            last_seq: SEQ_LIMIT,
        };
        Ok(DurableObjectStore {
            inner: Store::new(database, settings),
            alarm: Arc::new(Alarm::new(storage)),
        })
    }
}
