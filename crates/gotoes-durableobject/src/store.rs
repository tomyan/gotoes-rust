//! The store: its handle, its open with the default options, and the
//! erasure alarm's entry point.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use gotoes::Clock;
use time::OffsetDateTime;
use worker::Storage;

use crate::alarm::{self, Alarm, AlarmStorage};
use crate::binding::Sql;
use crate::common::database::Columns;
use crate::common::sql::row;
use crate::common::{Database, Store, erase_expired_at};
use crate::{Error, OpenError, OpenOptions, WorkersClock};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod run_tests;

/// The query of the earliest expiry among the stored events, over the
/// expiry index.
pub(crate) const EARLIEST_EXPIRY: &str = concat!(
    "SELECT expires_seconds, expires_nanos FROM ",
    table!(events),
    " WHERE expires_seconds IS NOT NULL ORDER BY expires_seconds, expires_nanos LIMIT 1"
);

/// An event store in one Durable Object's `SQLite` storage.
///
/// The application opens it in its object's constructor, from the object's
/// storage, and shares it by `Clone`: one store per object, one document's
/// events (founder decision 101). A second `open` on the same storage makes
/// a second store on the same tables, whose appends do not wake the first
/// one's live streams and whose knowledge of the alarm is its own, so the
/// alarm's guarantee ([`run_alarm`](Self::run_alarm)) holds only for one
/// store per object. The store's tables are `gotoes_events`,
/// `gotoes_sequence_counter` and `gotoes_schema_version`, with indexes
/// named from `gotoes_events`; the application must not use these names.
///
/// The store serves live queries from `open` on: there is no `start` and no
/// `close`, as the erasure of expired events runs on the object's alarm.
/// Nothing in it holds a task or a timer between calls, so it does not keep
/// the object awake. When the object hibernates, the store and its streams
/// go with its memory; the application opens the store again in the woken
/// object's constructor, and each stream with `Start::AfterSeq` of the last
/// sequence its client was given.
///
/// # Examples
///
/// ```no_run
/// use gotoes_durableobject::DurableObjectStore;
///
/// fn open(state: &worker::State) -> Result<DurableObjectStore, gotoes_durableobject::OpenError> {
///     DurableObjectStore::open(state.storage())
/// }
/// ```
pub struct DurableObjectStore<C = WorkersClock> {
    pub(crate) inner: Store<Sql, C>,
    pub(crate) alarm: Arc<Alarm>,
}

impl DurableObjectStore {
    /// Opens the store on `storage`, the object's storage, with the Workers
    /// clock and no seed: [`OpenOptions::open`] with [`OpenOptions::new`].
    ///
    /// # Errors
    ///
    /// As [`OpenOptions::open`].
    pub fn open(storage: Storage) -> Result<Self, OpenError> {
        OpenOptions::new().open(storage)
    }
}

impl<C: Clock> DurableObjectStore<C> {
    /// Runs the erasure of expired events and sets the alarm for the next
    /// one: the entry point of the object's `alarm()` handler (founder
    /// decisions 99 and 109). It may be called at any other time too.
    ///
    /// It deletes, in one transaction, the events whose expiry is more than
    /// [`gotoes::expired_erasure::MARGIN`] before the clock's time, then
    /// returns the next time an event becomes erasable (the earliest expiry
    /// among the stored events and the margin, rounded up to the first
    /// whole millisecond after it), or `None` when no stored event has an
    /// expiry. The alarm is set at or before that time; the store only ever
    /// moves the alarm earlier and never deletes it. workerd takes alarm
    /// times from 1970-01-01 00:00:00.001 to 2262-04-11 23:47:16.854 UTC
    /// only, so a later time is set as the latest and an earlier one as the
    /// earliest (founder decision 116): when an alarm set at the latest
    /// time fires, this erases only what is due and sets the alarm by the
    /// same rule again. An application that
    /// uses the alarm for its own work sets its own time only after this
    /// returns, keeping the earlier of the two; if it deletes the alarm, or
    /// sets a later time, at any other moment, it calls this afterwards.
    ///
    /// # Errors
    ///
    /// [`Error::Storage`] when the erasure fails (it is rolled back), or when
    /// the read of the next expiry fails after the erasure has committed
    /// (the events are erased): either way the alarm is set one
    /// [`gotoes::expired_erasure::INTERVAL`] from now, so that it is tried
    /// again. Also [`Error::Storage`] when the storage refuses the alarm.
    pub fn run_alarm(&self) -> impl Future<Output = Result<Option<OffsetDateTime>, Error>> + Send {
        run(&self.inner, &self.alarm)
    }
}

/// One run of the erasure on `store` and the alarm set after it, as
/// [`DurableObjectStore::run_alarm`] documents: the erasure first, then the
/// read of the next expiry, so that an event just erased does not name the
/// next alarm; on a failure of either, the alarm one
/// [`INTERVAL`](gotoes::expired_erasure::INTERVAL) from the run's time,
/// read afresh as after a run.
async fn run<D: Database, C: Clock, S: AlarmStorage>(
    store: &Store<D, C>,
    alarm: &Alarm<S>,
) -> Result<Option<OffsetDateTime>, Error> {
    let now = store.now();
    let next = {
        let mut database = store.database();
        erase_expired_at(&mut *database, now).and_then(|_| earliest_expiry(&*database))
    };
    match next {
        Ok(next) => {
            let next = next.and_then(alarm::alarm_at);
            alarm.rearm(next).await?;
            Ok(next.and_then(alarm::time_of))
        }
        Err(error) => {
            let _retry_reported_as_the_run = alarm.rearm(alarm::retry_at(now)).await;
            Err(error)
        }
    }
}

/// The earliest expiry among the stored events, `None` when none has one.
/// It is decoded as every stored time is (`common::sql::row::at`), at the
/// offset 0: the alarm needs its instant only.
fn earliest_expiry<D: Database + ?Sized>(database: &D) -> Result<Option<OffsetDateTime>, Error> {
    let Some(row) = database.query(EARLIEST_EXPIRY, &[])?.into_iter().next() else {
        return Ok(None);
    };
    let mut columns = Columns::new(row);
    let expires = (columns.integer()?, columns.integer()?, 0);
    row::at(expires).map(Some).map_err(|error| match error {
        Error::Storage { detail } => Error::Storage {
            detail: format!("the earliest expiry is not a time: {detail}"),
        },
        other => other,
    })
}

impl<C> Clone for DurableObjectStore<C> {
    /// Another handle to the same store.
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            alarm: Arc::clone(&self.alarm),
        }
    }
}

impl<C> fmt::Debug for DurableObjectStore<C> {
    /// `DurableObjectStore { .. }`: no lock is taken.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DurableObjectStore")
            .finish_non_exhaustive()
    }
}
