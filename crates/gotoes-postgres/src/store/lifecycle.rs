//! The store's live half: `start`, `close` and what they guard. Go:
//! `Start`, `installSharedReader`, `liveRefusal` and `Close`
//! (`lifecycle.go`), `store.Lifecycle` (`internal/store/lifecycle.go`) and
//! `Store.BufferStats` (`shared_reader.go`) at commit d9c89c7.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use gotoes::{Clock, Seq};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::{Shared, Store};
use crate::shared_reader::SharedReader;
use crate::{BufferStats, ConnectionSource, StartError};

/// Where the live half is. Go: `store.Lifecycle`'s state and `reader`.
#[derive(Debug, Default)]
enum Stage {
    /// Live queries are refused with `StoreNotStarted`.
    #[default]
    NotStarted,
    /// Live queries read this reader.
    Started(Arc<SharedReader>),
    /// Live queries are refused with `StoreClosed`; the reader, if the
    /// store was started, is kept for its stats, as Go keeps it.
    Closed(Option<Arc<SharedReader>>),
}

/// What a live query is served from, read once when it is made.
#[derive(Debug)]
pub(crate) enum Serving {
    /// The store has not been started.
    NotStarted,
    /// The store has been closed.
    Closed,
    /// The store's reader, and what tells a stream that the store closed.
    Reader(Arc<SharedReader>, watch::Receiver<bool>),
}

/// The live half's state, shared with every stream.
#[derive(Debug)]
pub(super) struct Live {
    stage: Mutex<Stage>,
    /// Turns true when the store closes; every live stream watches it.
    closed: watch::Sender<bool>,
    /// The reader's tasks, stopped by `close`.
    tasks: Mutex<Vec<JoinHandle<()>>>,
    /// Every reader `start` made, from before its proof and prefill, whose
    /// buffer an erasure removes its deleted sequences from. Go:
    /// `buffers`.
    tracked: Mutex<Vec<Arc<SharedReader>>>,
}

/// A reader tracked by a `start` that has not finished: untracked when
/// dropped, unless the start kept it. Go: `untrackBuffer` on a failed
/// start.
pub(super) struct Tracking<'a> {
    live: &'a Live,
    reader: Option<Arc<SharedReader>>,
}

impl Tracking<'_> {
    /// Keeps the reader tracked: the start installed it.
    pub(super) fn keep(mut self) {
        self.reader = None;
    }
}

impl Drop for Tracking<'_> {
    fn drop(&mut self) {
        if let Some(reader) = self.reader.take() {
            locked(&self.live.tracked).retain(|tracked| !Arc::ptr_eq(tracked, &reader));
        }
    }
}

impl Default for Live {
    fn default() -> Self {
        Self {
            stage: Mutex::default(),
            closed: watch::Sender::new(false),
            tasks: Mutex::default(),
            tracked: Mutex::default(),
        }
    }
}

/// The refusal of a start in `stage`. Go: `Lifecycle.startRefusal`.
fn startable_in(stage: &Stage) -> Result<(), StartError> {
    match stage {
        Stage::NotStarted => Ok(()),
        Stage::Started(_) => Err(StartError::AlreadyStarted),
        Stage::Closed(_) => Err(StartError::Closed),
    }
}

/// A lock whose holder changes one value with no `await`; a poisoned one
/// is used as it stands.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Live {
    /// The refusal of a start before any of its steps. Go:
    /// `Lifecycle.Startable`.
    pub(super) fn startable(&self) -> Result<(), StartError> {
        startable_in(&locked(&self.stage))
    }

    /// Makes `reader` the store's and keeps the tasks `spawn` starts, under
    /// the lock, unless a start finished first or a close came during the
    /// steps; then nothing is spawned. Go: `installSharedReader`.
    pub(super) fn install(
        &self,
        reader: Arc<SharedReader>,
        spawn: impl FnOnce() -> Vec<JoinHandle<()>>,
    ) -> Result<(), StartError> {
        let mut stage = locked(&self.stage);
        startable_in(&stage)?;
        locked(&self.tasks).extend(spawn());
        *stage = Stage::Started(reader);
        Ok(())
    }

    /// Tracks `reader`, so that an erasure from now on removes what it
    /// deleted from its buffer, until the returned guard drops without
    /// [`Tracking::keep`]. Go: `trackBuffer`.
    pub(super) fn track(&self, reader: &Arc<SharedReader>) -> Tracking<'_> {
        locked(&self.tracked).push(Arc::clone(reader));
        Tracking {
            live: self,
            reader: Some(Arc::clone(reader)),
        }
    }

    /// Removes `seqs` from the buffer of every tracked reader. Go:
    /// `Store.dropErased`.
    pub(super) fn drop_erased(&self, seqs: &[Seq]) {
        if seqs.is_empty() {
            return;
        }
        let erased: HashSet<Seq> = seqs.iter().copied().collect();
        for reader in locked(&self.tracked).iter() {
            reader.drop_erased(&erased);
        }
    }

    /// What a live query made now is served from. Go: `liveRefusal` and
    /// `sharedReader`.
    pub(crate) fn serving(&self) -> Serving {
        match &*locked(&self.stage) {
            Stage::NotStarted => Serving::NotStarted,
            Stage::Closed(_) => Serving::Closed,
            Stage::Started(reader) => Serving::Reader(Arc::clone(reader), self.closed.subscribe()),
        }
    }

    /// The reader's stats, if the store has been started.
    fn stats(&self) -> Option<BufferStats> {
        match &*locked(&self.stage) {
            Stage::Started(reader) | Stage::Closed(Some(reader)) => Some(reader.stats()),
            Stage::NotStarted | Stage::Closed(None) => None,
        }
    }

    /// Closes the live half and returns the reader's tasks, each stopped:
    /// later live queries are refused, every stream is woken and ends, and
    /// each task is dropped at its next `await`. Go: `Lifecycle.Close` and
    /// `sharedReader.stop`.
    fn close(&self) -> Vec<JoinHandle<()>> {
        {
            let mut stage = locked(&self.stage);
            let reader = match std::mem::take(&mut *stage) {
                Stage::Started(reader) => Some(reader),
                Stage::Closed(reader) => reader,
                Stage::NotStarted => None,
            };
            *stage = Stage::Closed(reader);
        }
        self.closed.send_replace(true);
        let tasks = std::mem::take(&mut *locked(&self.tasks));
        for task in &tasks {
            task.abort();
        }
        tasks
    }
}

/// Closes the live half when the store that holds it is dropped, so that
/// its reader's tasks do not outlive every handle on the store. A stream's
/// handle holds an empty one.
#[derive(Debug, Default)]
pub(super) struct CloseOnDrop(Option<Weak<Shared>>);

impl CloseOnDrop {
    /// The closer of the store whose state is `shared`.
    pub(super) fn of(shared: &Arc<Shared>) -> Self {
        Self(Some(Arc::downgrade(shared)))
    }
}

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        if let Some(shared) = self.0.take().and_then(|shared| shared.upgrade()) {
            drop(shared.live.close());
        }
    }
}

impl<S, C> Store<S, C> {
    /// What a live query made now is served from.
    pub(crate) fn serving(&self) -> Serving {
        self.parts.shared.live.serving()
    }

    /// As [`PostgresStore::buffer_stats`](crate::PostgresStore::buffer_stats).
    #[must_use]
    pub(crate) fn buffer_stats(&self) -> Option<BufferStats> {
        self.parts.shared.live.stats()
    }

    /// As [`PostgresStore::close`](crate::PostgresStore::close).
    pub(crate) async fn close(&self) {
        let tasks = self.parts.shared.live.close();
        self.health()
            .close((self.parts.read_clock)(&self.parts.clock));
        for task in tasks {
            // An aborted task ends with `JoinError::Cancelled`, which says
            // nothing more; one that panicked has nobody to report it to.
            let _ = task.await;
        }
    }
}

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// As [`PostgresStore::start`](crate::PostgresStore::start).
    pub(crate) async fn start(&self) -> Result<(), StartError> {
        let live = &self.parts.shared.live;
        live.startable()?;
        let runtime = tokio::runtime::Handle::try_current().map_err(|_| StartError::NoRuntime)?;
        let refused_at_start = self.check_at_start().await?;
        let reader = Arc::new(SharedReader::new(self.parts.buffer_bytes.get()));
        let tracking = live.track(&reader);
        let start_failure = self.start_reader(&reader).await?;
        let waking = self.open_listener_at_start().await;
        live.install(Arc::clone(&reader), || {
            // The health is started before the reader runs, so that its
            // first report finds it started. Go: `installSharedReader`.
            let started = self.health().start(refused_at_start, self.timestamp());
            let mut tasks = started
                .map(|started| self.spawn_health(&runtime, started))
                .unwrap_or_default();
            tasks.extend(self.spawn_reader(&runtime, reader, waking, start_failure));
            tasks.push(self.spawn_erasure(&runtime));
            tasks
        })?;
        tracking.keep();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
