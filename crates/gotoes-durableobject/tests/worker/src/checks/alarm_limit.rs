//! The limits workerd puts on an alarm's time, and the store's alarm at
//! them (founder decision 116; `MAPPING.md`, Area O, the `run_alarm` row):
//! workerd takes 1 to [`LATEST`] milliseconds since 1970; an append whose
//! expiry is after the latest is stored, with the alarm at the latest, and
//! one whose alarm is before the earliest is stored too; a
//! run at the latest time erases only what is due and sets the alarm there
//! again, or at the next due time when that is earlier.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gotoes::{Clock, ErasureConfig, Instant, QueryOptions};
use gotoes_durableobject::{DurableObjectStore, OpenOptions, WorkersClock, WorkersSleep};
use time::OffsetDateTime;
use time::macros::datetime;
use worker::State;

use super::Call;
use super::alarm::{alarm_for, millis, set_alarm};
use super::support::{Outcome, add, alarm, ensure, quote, read, same};

/// The latest alarm time workerd takes, in milliseconds since 1970:
/// 2262-04-11 23:47:16.854 UTC, the largest signed 64-bit number of
/// nanoseconds in whole milliseconds (`toKjDate` in
/// `src/workerd/jsg/value.h`, workerd v1.20261217.1). The store's own
/// copy is crate-private; [`limits`] checks this one in workerd, and
/// [`late`] checks that the store sets it.
const LATEST: i64 = 9_223_372_036_854;

/// An expiry at the end of 9999, whose alarm is after [`LATEST`].
const FOREVER: OffsetDateTime = datetime!(9999-12-31 23:50 UTC);

/// workerd takes an alarm at [`LATEST`] and refuses the millisecond after
/// it, with its text naming 2189; it refuses 0 ("cannot be called with an
/// alarm time <= 0"). The alarm is deleted afterwards.
pub(crate) async fn limits(call: &Call<'_>) -> Outcome {
    let state = call.state;
    set_alarm(state, LATEST).await?;
    same(
        alarm(state).await?,
        Some(LATEST),
        "the alarm set at the latest time",
    )?;
    let after = refused(state, LATEST + 1, "dates after 2189").await?;
    let zero = refused(state, 0, "alarm time <= 0").await?;
    same(
        alarm(state).await?,
        Some(LATEST),
        "the alarm after the refusals",
    )?;
    delete_alarm(state).await?;
    Ok(format!(
        "setAlarm took {LATEST} and refused the next millisecond ({after}) and 0 ({zero})"
    ))
}

/// The refusal of an alarm at `at`, whose text must hold `text`.
async fn refused(state: &State, at: i64, text: &str) -> Result<String, String> {
    match set_alarm(state, at).await {
        Err(refusal) if refusal.contains(text) => Ok(refusal),
        other => Err(format!("the alarm at {at} gave {other:?}")),
    }
}

/// An append of a quote expiring at [`FOREVER`] is stored, and sets the
/// alarm at [`LATEST`]; a second one leaves it there; `run_alarm` erases
/// neither, returns the first's erasable time and leaves the alarm at the
/// latest.
pub(crate) async fn late(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    for (id, want) in [("quote-1", 1), ("quote-2", 2)] {
        let params = quote("delivery-1", id, "acme", "12.50");
        let seq = add(store, params.with_erasure(ErasureConfig::at(FOREVER))).await?;
        same(seq, want, &format!("the sequence of {id}"))?;
        same(
            alarm(state).await?,
            Some(LATEST),
            &format!("the alarm after {id}"),
        )?;
    }
    let next = store
        .run_alarm()
        .await
        .map_err(|error| format!("run_alarm: {error:?}"))?;
    same(
        next.map(millis),
        Some(alarm_for(FOREVER)),
        "run_alarm's next time",
    )?;
    same(
        alarm(state).await?,
        Some(LATEST),
        "the alarm after run_alarm",
    )?;
    same(
        read(store, Vec::new(), QueryOptions::default()).await?,
        vec![1, 2],
        "the events after run_alarm",
    )?;
    Ok(format!(
        "two quotes expiring at {FOREVER} stored, the alarm at {LATEST}"
    ))
}

/// An append of a quote that expired in 1900, whose alarm is before 1970,
/// is stored: its alarm is set at 1 ms, which workerd sets to its own time,
/// so the alarm fires at once, and may already have fired (its handler
/// erasing the quote) when the alarm is read.
pub(crate) async fn early(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    let params = quote("delivery-1", "quote-1", "acme", "12.50");
    let expired = datetime!(1900-01-01 00:00 UTC);
    let seq = add(store, params.with_erasure(ErasureConfig::at(expired))).await?;
    same(seq, 1, "the sequence of the quote that expired in 1900")?;
    let appended = millis(WorkersClock.now());
    let alarm_after = alarm(state).await?;
    ensure(alarm_after.is_none_or(|at| at <= appended), || {
        format!("the alarm after the append at {appended} was {alarm_after:?}")
    })?;
    Ok(format!(
        "the quote stored; the alarm {alarm_after:?}, at or before {appended}"
    ))
}

/// A clock whose time the check sets; its instant and sleep are
/// [`WorkersClock`]'s.
#[derive(Debug, Clone)]
struct SetClock(Arc<Mutex<OffsetDateTime>>);

impl SetClock {
    /// Sets the clock's time to `millis` since 1970.
    fn set(&self, millis: i64) -> Result<(), String> {
        let time = OffsetDateTime::from_unix_timestamp_nanos(i128::from(millis) * 1_000_000)
            .map_err(|error| format!("the time {millis}: {error}"))?;
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = time;
        Ok(())
    }
}

impl Clock for SetClock {
    type Sleep = WorkersSleep;

    fn now(&self) -> OffsetDateTime {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn instant(&self) -> Instant {
        WorkersClock.instant()
    }

    fn sleep(&self, duration: Duration) -> WorkersSleep {
        WorkersClock.sleep(duration)
    }
}

/// The store with the clock the check sets, on the same storage as the
/// object's own store, which reads the events it leaves.
struct Clocked<'a> {
    call: &'a Call<'a>,
    store: DurableObjectStore<SetClock>,
    clock: SetClock,
}

impl Clocked<'_> {
    /// Runs `run_alarm` at `at`, as the alarm firing then: the alarm is
    /// deleted first, as workerd deletes an alarm that fires. Then checks
    /// that the alarm is `alarm` and the events left are `left`, read
    /// through the object's own store.
    async fn fire(&self, at: i64, alarm_after: Option<i64>, left: &[i64]) -> Result<(), String> {
        let state = self.call.state;
        delete_alarm(state).await?;
        self.clock.set(at)?;
        self.store
            .run_alarm()
            .await
            .map_err(|error| format!("run_alarm at {at}: {error:?}"))?;
        same(
            alarm(state).await?,
            alarm_after,
            &format!("the alarm after the run at {at}"),
        )?;
        same(
            read(self.call.store, Vec::new(), QueryOptions::default()).await?,
            left.to_vec(),
            &format!("the events after the run at {at}"),
        )
    }
}

/// A quote due 40 minutes before [`LATEST`] and one expiring at
/// [`FOREVER`], run on a store whose clock the check sets: an hour before
/// the latest time nothing is erased and the alarm is the first's; at that
/// alarm the first is erased and the alarm moves forward to the latest;
/// at the latest time nothing more is erased and the alarm is set at the
/// latest again.
pub(crate) async fn stepped(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    let latest = OffsetDateTime::from_unix_timestamp_nanos(i128::from(LATEST) * 1_000_000)
        .map_err(|error| format!("the latest time: {error}"))?;
    let soon = latest - Duration::from_mins(40);
    for (id, expires) in [("quote-1", soon), ("quote-2", FOREVER)] {
        let params = quote("delivery-1", id, "acme", "12.50");
        add(store, params.with_erasure(ErasureConfig::at(expires))).await?;
    }
    let clock = SetClock(Arc::new(Mutex::new(latest)));
    let clocked = Clocked {
        call,
        store: OpenOptions::new()
            .clock(clock.clone())
            .open(state.storage())
            .map_err(|error| format!("the store with a set clock: {error:?}"))?,
        clock,
    };
    let soon_at = alarm_for(soon);
    clocked
        .fire(LATEST - 3_600_000, Some(soon_at), &[1, 2])
        .await?;
    clocked.fire(soon_at, Some(LATEST), &[2]).await?;
    clocked.fire(LATEST, Some(LATEST), &[2]).await?;
    Ok(format!("the alarm at {soon_at}, then at {LATEST} twice"))
}

/// Deletes the object's alarm.
async fn delete_alarm(state: &State) -> Result<(), String> {
    state
        .storage()
        .delete_alarm()
        .await
        .map_err(|error| format!("deleteAlarm: {error}"))
}
