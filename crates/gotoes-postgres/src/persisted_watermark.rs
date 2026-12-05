//! The persisted contiguous watermark: every sequence at or below it has a
//! committed row, so no read examines anything below it again. Go stores it
//! as checkpoint rows in the log itself (`checkpoint`), and each store
//! keeps the highest it has loaded or recorded in a cache. Ported from Go's
//! `postgresstore/persisted_watermark.go` and the cadence of
//! `watermark_checkpoint.go` at commit d9c89c7; the store's calls that use
//! them are in `store::watermark`.
//!
//! Go keeps one cache per endpoint. The store has one primary and no
//! replicas until phase G, so it holds one.

mod error;
#[cfg(test)]
mod tests;

use std::future::Future;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use gotoes::Seq;

pub(crate) use error::{CheckpointError, ClassifyFailure, WatermarkLoadError};

/// How far a reader's proven watermark must pass the persisted one before
/// the reader records a new checkpoint. Go's `checkpointInterval`, which Go
/// says is chosen, not measured: a read proves again at most this many
/// sequences plus what was appended since, and the log gains one
/// checkpoint row per this many sequences (0.1%).
pub(crate) const CHECKPOINT_INTERVAL: i64 = 1000;

// An interval of 1 or less would keep live readers recording for ever:
// each checkpoint row takes a sequence, which moves the tip past the
// interval again. Go's `const _ uint = checkpointInterval - 2`.
const _: () = assert!(CHECKPOINT_INTERVAL >= 2);

/// How long after the store last saw the persisted watermark rise (or
/// first checked for one) a reader records a checkpoint however little its
/// watermark has moved, so that a quiet table's persisted watermark keeps
/// up and time-based erasure, which it bounds, reaches the table's expired
/// rows. Go's `checkpointMaxAge`: one minute, matching
/// `store.ExpiredErasureInterval`, chosen, not measured (Go's lead
/// decision of 2026-10-14).
pub(crate) const CHECKPOINT_MAX_AGE: Duration = Duration::from_mins(1);

/// How long the store uses the persisted watermark it last loaded before
/// loading it again. Go's `watermarkRefresh`, chosen, not measured: other
/// processes' checkpoints are seen within a second, and a busy store loads
/// it at most once a second.
pub(crate) const WATERMARK_REFRESH: Duration = Duration::from_secs(1);

/// The highest persisted watermark the store has loaded or recorded. It
/// only moves up. Go: `persistedWatermark`.
///
/// One caller loads at a time, holding `load` for the length of the load;
/// the others wait for it, each until its future is dropped, which is its
/// deadline, as a Go caller's is its context. `state` is never held across
/// an `.await`.
#[derive(Debug, Default)]
pub(crate) struct PersistedWatermark {
    state: Mutex<Cached>,
    load: tokio::sync::Mutex<()>,
}

/// A cached value loaded recently enough to use without a load.
struct Fresh(Option<Seq>);

/// What the cache holds. Go's zero value and zero time are `None`.
#[derive(Debug, Default)]
struct Cached {
    /// The highest persisted watermark loaded or recorded.
    value: Option<Seq>,
    /// When the value was last loaded through the cache.
    loaded_at: Option<Instant>,
    /// When the store last saw the value rise, by its own checkpoint or
    /// another store's, or, before that, when it first checked whether a
    /// checkpoint was due.
    checked_at: Option<Instant>,
}

impl PersistedWatermark {
    /// The cached value, with no query: `None` when the store has never
    /// loaded or recorded one. Go: `cachedPersistedWatermark`.
    pub(crate) fn cached(&self) -> Option<Seq> {
        self.state().value
    }

    /// Raises the cached value to `persisted`. A rise is a checkpoint
    /// recorded, by this store or another, so the minute of
    /// [`checkpoint_due`](Self::checkpoint_due) starts again from `now`:
    /// stores that see each other's checkpoints do not each record one a
    /// minute. Go: `raiseLocked`.
    pub(crate) fn raise(&self, persisted: Option<Seq>, now: Instant) {
        self.state().raise(persisted, now);
    }

    /// The persisted watermark: the cached value while it was loaded less
    /// than [`WATERMARK_REFRESH`] ago by `now`, and otherwise the value
    /// after a load by `load`, run by one caller at a time. A caller that
    /// waited for another's load looks again when that load ends, and
    /// loads itself if it failed or was dropped. Go:
    /// `persistedWatermarkValue` and `loadAndCache`.
    pub(crate) async fn value<F, Fut, E>(
        &self,
        now: &(dyn Fn() -> Instant + Sync),
        load: F,
    ) -> Result<Option<Seq>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Option<Seq>, E>>,
    {
        if let Some(Fresh(value)) = self.fresh(now()) {
            return Ok(value);
        }
        let _loading = self.load.lock().await;
        if let Some(Fresh(value)) = self.fresh(now()) {
            return Ok(value);
        }
        let loaded = load().await?;
        let at = now();
        let mut state = self.state();
        state.raise(loaded, at);
        state.loaded_at = Some(at);
        Ok(state.value)
    }

    /// Whether a checkpoint of `proven` is due over `current` at `now`:
    /// `proven` is at least [`CHECKPOINT_INTERVAL`] past `current`, or it is
    /// more than one past `current` and [`CHECKPOINT_MAX_AGE`] has passed
    /// since the store last saw the persisted watermark rise. The first
    /// check that is not due by the interval sets the time the minute
    /// counts from and is not due. The checkpoint row itself takes the
    /// sequence above the value it records, so a watermark only one past
    /// the persisted one has moved by that row alone; requiring two keeps
    /// an idle table from gaining a checkpoint row every minute for ever.
    /// The sums wrap on overflow, as Go's `int64` sums do. Go: `checkpointDue`.
    pub(crate) fn checkpoint_due(&self, proven: Seq, current: Option<Seq>, now: Instant) -> bool {
        let proven = proven.get();
        let current = current.map_or(0, Seq::get);
        if proven >= current.wrapping_add(CHECKPOINT_INTERVAL) {
            return true;
        }
        let mut state = self.state();
        let Some(checked_at) = state.checked_at else {
            state.checked_at = Some(now);
            return false;
        };
        proven > current.wrapping_add(1)
            && now.saturating_duration_since(checked_at) >= CHECKPOINT_MAX_AGE
    }

    /// The value, if it was loaded less than [`WATERMARK_REFRESH`] before
    /// `now`; otherwise a load is due.
    fn fresh(&self, now: Instant) -> Option<Fresh> {
        let state = self.state();
        let loaded_at = state.loaded_at?;
        (now.saturating_duration_since(loaded_at) < WATERMARK_REFRESH).then_some(Fresh(state.value))
    }

    /// The cache, locked. Nothing under the lock can leave it half
    /// written, so a lock poisoned by a panic elsewhere is used as it is.
    fn state(&self) -> MutexGuard<'_, Cached> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Cached {
    /// Go's `raiseLocked`.
    fn raise(&mut self, persisted: Option<Seq>, now: Instant) {
        if persisted > self.value {
            self.value = persisted;
            self.checked_at = Some(now);
        }
    }
}
