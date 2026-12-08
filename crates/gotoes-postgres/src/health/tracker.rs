//! The tracker: a store's health inputs and the `Health` it last
//! published, evaluated on every change and when a threshold is crossed.
//! Nothing in it waits for application code. Go: `healthTracker`
//! (`health.go`) and `undelivered` (`health_callback.go`) at commit
//! d9c89c7.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use gotoes::{Health, HealthState, Seq};
use tokio::sync::Notify;

use super::evaluate::{evaluate_health, next_threshold_crossing};
use super::inputs::{HealthInputs, Phase, ProblemKind, WriteSource};
use crate::ReaderFailure;
use crate::reader_problem::Timestamp;

/// What the lock guards.
#[derive(Debug)]
struct State {
    inputs: HealthInputs,
    published: Health,
}

/// A reading of the store's clock, both its wall and its monotonic time.
pub(crate) type ClockReading = Arc<dyn Fn() -> Timestamp + Send + Sync>;

/// A store's health. Go: `healthTracker`.
pub(crate) struct HealthTracker {
    state: Mutex<State>,
    /// The store's clock, from `start`, which `close` reads.
    clock: Mutex<Option<ClockReading>>,
    /// Woken after a publish on a started store; the store's delivery task
    /// waits on it. Go: `changed`, whose one slot is `Notify`'s permit.
    pub(crate) changed: Notify,
    /// Woken after every evaluation, so that the task that waits for the
    /// next threshold crossing waits for the new one. Go: the reset of
    /// `crossing`.
    pub(crate) rescheduled: Notify,
}

/// What `start` hands the delivery task: the `Health` the handler is taken
/// to know already, `None` when the first call is to be made.
#[derive(Debug)]
pub(crate) struct Started {
    pub(crate) delivered: Option<Health>,
}

impl fmt::Debug for HealthTracker {
    /// The `Health` last published.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HealthTracker")
            .field("published", &self.current())
            .finish_non_exhaustive()
    }
}

impl State {
    /// Evaluates the inputs at `now`, keeps `since` when the state has not
    /// changed, and publishes the result when it differs from the last.
    /// Says whether it published. Go: `publishLocked`.
    fn publish(&mut self, now: Timestamp) -> bool {
        let next = evaluate_health(&self.inputs, now);
        let since = if next.state == self.published.state {
            self.published.since
        } else {
            now.wall
        };
        let next = Health::new(next.state, next.reasons, since);
        if next == self.published {
            return false;
        }
        self.published = next;
        true
    }
}

impl HealthTracker {
    /// The tracker of a store built at `created_at`, not started. Go:
    /// `newHealthTracker`.
    pub(crate) fn new(created_at: Timestamp) -> Self {
        let inputs = HealthInputs::new(created_at);
        let published = evaluate_health(&inputs, created_at);
        Self {
            state: Mutex::new(State { inputs, published }),
            clock: Mutex::new(None),
            changed: Notify::new(),
            rescheduled: Notify::new(),
        }
    }

    /// The lock; a poisoned one is used as it stands, since each change
    /// under it leaves the inputs whole.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Dates the store's building at `created_at`, read from the clock a
    /// store is given in place of its first; only before `start` and
    /// `close`.
    pub(crate) fn rebuilt_at(&self, created_at: Timestamp) {
        let mut state = self.lock();
        if state.inputs.phase == Phase::NotStarted {
            *state = Self::new(created_at)
                .state
                .into_inner()
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Publishes the `Health` `start` established, with the refusal it
    /// found, keeps `clock` for `close`, and returns what the delivery task
    /// starts from; `None` when the tracker is not unstarted (a `close`
    /// came first). Go: `start`.
    pub(crate) fn start(
        &self,
        refused_at_start: Option<String>,
        clock: ClockReading,
    ) -> Option<Started> {
        let now = clock();
        let mut state = self.lock();
        if state.inputs.phase != Phase::NotStarted {
            return None;
        }
        *self.clock.lock().unwrap_or_else(PoisonError::into_inner) = Some(clock);
        state.inputs.begin(refused_at_start, now);
        state.publish(now);
        let delivered = (state.published.state == HealthState::Ok).then(|| state.published.clone());
        drop(state);
        self.changed.notify_one();
        self.rescheduled.notify_one();
        Some(Started { delivered })
    }

    /// [`close`](Self::close) now: on the store's clock once the store has
    /// started, and on the system's before then, as Go's `time.Now()`, since
    /// a store's clock is kept only by `start`.
    pub(crate) fn close_now(&self) {
        let clock = self
            .clock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        self.close(clock.map_or_else(Timestamp::now, |read| read()));
    }

    /// Publishes `Failed` with `closed`, which the handler is not given. A
    /// second close does nothing. Go: `close`.
    pub(crate) fn close(&self, now: Timestamp) {
        let mut state = self.lock();
        if state.inputs.phase == Phase::Closed {
            return;
        }
        state.inputs.phase = Phase::Closed;
        state.inputs.closed_at = Some(now);
        state.publish(now);
    }

    /// Applies `change` to the inputs of a started store and publishes
    /// when it changed one; reports whether the store is started. Before
    /// `start` and after `close` it changes nothing. Go: `update`.
    fn update(&self, now: Timestamp, change: impl FnOnce(&mut HealthInputs) -> bool) -> bool {
        let mut state = self.lock();
        if state.inputs.phase != Phase::Started {
            return false;
        }
        if change(&mut state.inputs) {
            self.publish_locked(state, now);
        }
        true
    }

    /// Publishes under `state`, then wakes the delivery task when the
    /// `Health` changed, and the crossing task in any case.
    fn publish_locked(&self, mut state: MutexGuard<'_, State>, now: Timestamp) {
        let published = state.publish(now);
        drop(state);
        if published {
            self.changed.notify_one();
        }
        self.rescheduled.notify_one();
    }

    /// Evaluates the inputs again at `now` on a started store: the
    /// crossing of a threshold. Go: the timer's function.
    pub(crate) fn evaluate_again(&self, now: Timestamp) {
        let state = self.lock();
        if state.inputs.phase == Phase::Started {
            self.publish_locked(state, now);
        }
    }

    /// The next threshold crossing after `now`. Go: `nextThresholdCrossing`.
    pub(crate) fn next_crossing(&self, now: Instant) -> Option<Instant> {
        next_threshold_crossing(&self.lock().inputs, now)
    }

    /// The `Health` last published. Go: `current`.
    pub(crate) fn current(&self) -> Health {
        self.lock().published.clone()
    }

    /// The published `Health` when it differs from `delivered` and the
    /// store is started. Go: `undelivered`.
    pub(crate) fn undelivered(&self, delivered: Option<&Health>) -> Option<Health> {
        let state = self.lock();
        (state.inputs.phase == Phase::Started && Some(&state.published) != delivered)
            .then(|| state.published.clone())
    }

    /// A failed attempt of one of the problems. Go: `problemFailed`.
    pub(crate) fn problem_failed(&self, failure: &ReaderFailure, now: Timestamp) {
        self.update(now, |inputs| inputs.record_failure(failure));
    }

    /// The success that ends a problem, or that found none. Go:
    /// `problemEnded`.
    pub(crate) fn problem_ended(&self, kind: ProblemKind, now: Timestamp) {
        self.update(now, |inputs| inputs.end_problem(kind));
    }

    /// A write of the store's own the server accepted. Go: `writeAccepted`.
    pub(crate) fn write_accepted(&self, source: WriteSource, now: Timestamp) {
        self.update(now, |inputs| inputs.write_accepted(source));
    }

    /// A checkpoint a historical read had refused, with its detail; says
    /// whether it was recorded, which it is not before `start` or after
    /// `close`. Go: `checkpointRefused`.
    pub(crate) fn checkpoint_refused(&self, detail: String, now: Timestamp) -> bool {
        self.update(now, |inputs| {
            inputs.record_refusal(WriteSource::Checkpoint, detail, now)
        })
    }

    /// The missing sequence directly above the reader's watermark. Go:
    /// `holeFound`.
    pub(crate) fn hole_found(&self, seq: Seq, now: Timestamp) {
        self.update(now, |inputs| inputs.record_hole(seq, now));
    }

    /// The reader's watermark after an advance. Go: `readerReached`.
    pub(crate) fn reader_reached(&self, watermark: Option<Seq>, now: Timestamp) {
        self.update(now, |inputs| inputs.watermark_reached(watermark));
    }

    /// The reader's watermark against the persisted one. Go:
    /// `checkpointLagAt`.
    pub(crate) fn checkpoint_lag_at(
        &self,
        watermark: Option<Seq>,
        persisted: Option<Seq>,
        now: Timestamp,
    ) {
        self.update(now, |inputs| {
            inputs.observe_checkpoint_lag(watermark, persisted, now)
        });
    }

    /// The unrecoverable failure that ended the reader. Go: `readerStopped`.
    pub(crate) fn reader_stopped(&self, detail: String, now: Timestamp) {
        self.update(now, |inputs| inputs.stop(detail, now));
    }
}
