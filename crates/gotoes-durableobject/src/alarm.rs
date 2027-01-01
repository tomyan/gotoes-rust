//! The object's alarm, on which the erasure of expired events runs
//! (founder decisions 99 and 109; `MAPPING.md`, Area O, the `run_alarm`
//! row): the times the store asks for, in whole milliseconds as alarms
//! are, and the storage calls that read and set the alarm.
//!
//! The store only ever moves the alarm earlier and never deletes it, as
//! the application may use the alarm too. What it knows of the alarm is
//! [`State`], held under a lock: each step takes the lock, decides, and
//! makes the one storage call it needs with no `await` between, so that
//! the calls are made, and carried out, in the order decided. The calls
//! are the platform's, and the waits for them are its own: the store adds
//! no deadline.

use std::future::Future;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gotoes::expired_erasure::{INTERVAL, MARGIN};
use time::OffsetDateTime;

use crate::Error;
use crate::binding::ObjectStorage;

mod state;
mod storage;

use state::{Call, State};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod calls_tests;

/// The two storage calls the alarm makes. The object's storage
/// ([`ObjectStorage`]) is the one implementation in the library.
pub(crate) trait AlarmStorage: Send + Sync {
    /// The alarm set, in milliseconds since 1970, or `None` when none is.
    fn get(&self) -> impl Future<Output = Result<Option<i64>, Error>> + Send;

    /// Sets the alarm to `at`, in milliseconds since 1970.
    fn set(&self, at: i64) -> impl Future<Output = Result<(), Error>> + Send;
}

/// The nanoseconds in a millisecond.
const NANOS_PER_MILLI: i128 = 1_000_000;

/// The latest alarm time workerd's `setAlarm` takes, in milliseconds since
/// 1970: 2262-04-11 23:47:16.854 UTC, `i64::MAX` nanoseconds rounded down
/// to a whole millisecond. workerd converts the JavaScript `Date` to
/// nanoseconds in a signed 64-bit integer and refuses a time that does not
/// fit, with the text "This API doesn't support dates after 2189."
/// (`toKjDate` in `src/workerd/jsg/value.h`, workerd v1.20261217.1, the
/// version wrangler 4.177.0 carries). The workers check `alarm-limits`
/// sets this time and the millisecond after it in workerd.
pub(crate) const LATEST: i64 = 9_223_372_036_854;

/// The earliest alarm time workerd's `setAlarm` takes, in milliseconds
/// since 1970: it refuses a time at or before 1970-01-01 00:00 UTC
/// (`setAlarm() cannot be called with an alarm time <= 0`,
/// `DurableObjectStorageOperations::setAlarm` in
/// `src/workerd/api/actor-state.c++`, the same version), and sets a time
/// in the past to its own time, so an alarm at this time fires at once.
pub(crate) const EARLIEST: i64 = 1;

/// `at` as the alarm can be set (founder decision 116): [`LATEST`] in
/// place of a later time, [`EARLIEST`] in place of an earlier one. Every
/// time the store gives the alarm passes through here, so no append is
/// refused because of its expiry's time; an alarm set at [`LATEST`] that
/// fires finds nothing due that is not, and is set by the same rule again.
pub(crate) fn settable(at: i64) -> i64 {
    at.clamp(EARLIEST, LATEST)
}

/// The alarm time for an event that expires at `expires`: the first whole
/// millisecond after `expires` and [`MARGIN`], since the event is erasable
/// only once that instant has passed
/// ([`gotoes::EventMetadata::is_erasable`]). `None` when that instant is
/// past the latest time `OffsetDateTime` holds: such an event is never
/// erasable.
pub(crate) fn alarm_at(expires: OffsetDateTime) -> Option<i64> {
    let due = after(expires, MARGIN)?;
    i64::try_from(due.div_euclid(NANOS_PER_MILLI) + 1).ok()
}

/// The alarm time one [`INTERVAL`] after `now`, rounded up to a whole
/// millisecond: when a failed erasure is tried again, as the native
/// stores' loop tries again at its next interval. `None` past the latest
/// time `OffsetDateTime` holds.
pub(crate) fn retry_at(now: OffsetDateTime) -> Option<i64> {
    let due = after(now, INTERVAL)?;
    let millis = due.div_euclid(NANOS_PER_MILLI) + i128::from(due.rem_euclid(NANOS_PER_MILLI) != 0);
    i64::try_from(millis).ok()
}

/// The nanoseconds since 1970 of `wait` after `time`; `None` past the
/// latest time `OffsetDateTime` holds. Each caller rounds them to a
/// millisecond its own way.
fn after(time: OffsetDateTime, wait: Duration) -> Option<i128> {
    let wait = i128::try_from(wait.as_nanos()).ok()?;
    let due = time.unix_timestamp_nanos().checked_add(wait)?;
    OffsetDateTime::from_unix_timestamp_nanos(due).ok()?;
    Some(due)
}

/// The time an alarm of `millis` names; `None` outside the times
/// `OffsetDateTime` holds.
pub(crate) fn time_of(millis: i64) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(millis) * NANOS_PER_MILLI).ok()
}

/// The object's alarm and what the store knows of it.
pub(crate) struct Alarm<S = ObjectStorage> {
    /// The object's storage, whose alarm this is.
    storage: S,
    /// What the store knows of the alarm.
    state: Mutex<State>,
}

/// A storage call in progress: when it is dropped before
/// [`done`](Self::done), because the call failed or the caller dropped its
/// future, the store reads and sets the alarm again at its next call.
struct InProgress<'a, S: AlarmStorage>(Option<&'a Alarm<S>>);

impl<S: AlarmStorage> Alarm<S> {
    /// The alarm of `storage`, not yet read.
    pub(crate) fn new(storage: S) -> Self {
        Self {
            storage,
            state: Mutex::new(State::new()),
        }
    }

    /// Makes sure the alarm is set at or before `at`, clamped as
    /// [`settable`] says, before an append whose batch holds an event
    /// erasable from `at` runs its transaction.
    pub(crate) async fn ask(&self, at: i64) -> Result<(), Error> {
        let at = settable(at);
        let call = self.state().ask(at);
        self.carry_out(call, Some(at)).await
    }

    /// After a run of the erasure: forgets the times asked for, reads the
    /// alarm again, and sets it at or before `next`, clamped as
    /// [`settable`] says, when that is earlier.
    pub(crate) async fn rearm(&self, next: Option<i64>) -> Result<(), Error> {
        let next = next.map(settable);
        let call = self.state().rearm(next);
        self.carry_out(call, next).await
    }

    /// Makes `call`, for a step that asked for `own`, and the set a read's
    /// answer then needs.
    async fn carry_out(&self, call: Call, own: Option<i64>) -> Result<(), Error> {
        let in_progress = InProgress(Some(self));
        let call = match call {
            Call::Read(read) => {
                let alarm = self.storage.get().await?;
                self.state().read(read, own, alarm)
            }
            other => other,
        };
        if let Call::Set { at, reads } = call {
            self.storage.set(at).await?;
            self.state().set(at, reads);
        }
        in_progress.done();
        Ok(())
    }

    /// The state, locked. No code that can panic part way runs under the
    /// lock, so a poisoned one is used as it is.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<S: AlarmStorage> InProgress<'_, S> {
    /// The call finished.
    fn done(mut self) {
        self.0 = None;
    }
}

impl<S: AlarmStorage> Drop for InProgress<'_, S> {
    fn drop(&mut self) {
        if let Some(alarm) = self.0 {
            alarm.state().fail();
        }
    }
}
