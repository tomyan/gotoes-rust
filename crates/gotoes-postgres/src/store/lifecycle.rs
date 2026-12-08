//! The store's live half: `start`, `close` and what they guard. Go:
//! `Start`, `installSharedReader`, `liveRefusal` and `Close`
//! (`lifecycle.go`), `store.Lifecycle` (`internal/store/lifecycle.go`) and
//! `Store.BufferStats` (`shared_reader.go`) at commit d9c89c7.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use gotoes::Clock;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::{Shared, Store};
use crate::health::ClockReading;
use crate::reader_problem::Timestamp;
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
}

impl Default for Live {
    fn default() -> Self {
        Self {
            stage: Mutex::default(),
            closed: watch::Sender::new(false),
            tasks: Mutex::default(),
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

    /// The shared reader's buffer and watermark, read as one state; `None`
    /// before [`start`](Self::start). After [`close`](Self::close), the
    /// last state the reader reached. Go: `BufferStats`, which returns the
    /// zero value before `Start`.
    #[must_use]
    pub(crate) fn buffer_stats(&self) -> Option<BufferStats> {
        self.parts.shared.live.stats()
    }

    /// Ends every open live stream, which yields
    /// [`Error::StreamClosed`](crate::Error::StreamClosed) on every poll
    /// from then on; makes the store's health `Failed` with `closed`;
    /// stops the shared reader and closes its `LISTEN` connection; and
    /// makes later live queries
    /// [`Error::StoreClosed`](crate::Error::StoreClosed). Returns once the
    /// store's tasks have ended. A statement a task had sent is not
    /// cancelled, and runs to its end on the server. A second `close` does
    /// nothing; `close` before `start` closes the store all the same.
    /// Appends and historical reads still work. Go: `Close`.
    pub(crate) async fn close(&self) {
        let tasks = self.parts.shared.live.close();
        self.health().close_now();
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
    /// Makes the store serve live queries. Checks that the table is what
    /// [`apply_schema`](crate::apply_schema) makes, and asks whether the
    /// server is in recovery or the connection read-only, within 10 s;
    /// loads the
    /// persisted watermark; proves that every sequence above it has a row,
    /// filling those that do not; fills the buffer with the newest rows;
    /// opens the `LISTEN` connection; and starts the shared reader on the
    /// current Tokio runtime. A `LISTEN` connection that cannot be opened
    /// does not fail it: a [`Warning::ListenFailed`](crate::Warning) is
    /// given, the reader looks at the table every 100 ms, and the
    /// connection is tried again. On an error the store is not started,
    /// and nothing the start began is left running; a second `start`, or a
    /// `start` after `close`, is refused. The proof can wait on a
    /// transaction that holds a sequence; dropping the future stops the
    /// start. Appends and historical reads do not need it. Go: `Start`.
    ///
    /// # Errors
    ///
    /// [`StartError`] says which step refused or failed.
    pub(crate) async fn start(&self) -> Result<(), StartError> {
        let live = &self.parts.shared.live;
        live.startable()?;
        let runtime = tokio::runtime::Handle::try_current().map_err(|_| StartError::NoRuntime)?;
        let refused_at_start = self.check_at_start().await?;
        let reader = Arc::new(SharedReader::new(self.parts.buffer_bytes.get()));
        let start_failure = self.start_reader(&reader).await?;
        let waking = self.open_listener_at_start().await;
        live.install(Arc::clone(&reader), || {
            // The health is started before the reader runs, so that its
            // first report finds it started. Go: `installSharedReader`.
            let clock = self.parts.clock.clone();
            let reading: ClockReading = Arc::new(move || Timestamp {
                wall: clock.now(),
                monotonic: clock.instant(),
            });
            let started = self.health().start(refused_at_start, reading);
            let mut tasks = started
                .map(|started| self.spawn_health(&runtime, started))
                .unwrap_or_default();
            tasks.extend(self.spawn_reader(&runtime, reader, waking, start_failure));
            tasks
        })
    }
}
