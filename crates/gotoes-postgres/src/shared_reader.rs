//! The state of the store's one shared reader: its buffer and watermark
//! under one lock, the signal that wakes the streams waiting for the
//! watermark to move, and the failure
//! that ended it. Go: `sharedReader`'s fields and the methods that only
//! change them (`shared_reader.go`, `shared_reader_buffer.go`) at commit
//! d9c89c7. The reader's steps, which query the database, are the store's
//! (`store/reader.rs`).

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use gotoes::{EventMetadata, Seq};
use tokio::sync::watch;

use crate::buffer::event_buffer::BufferEntry;
use crate::buffer::reader_buffer::{BufferRead, ReaderBuffer};
use crate::buffer::stats::BufferStats;
use crate::error::read::ReadFailure;
use crate::{ReadError, TableName};

#[cfg(test)]
mod tests;

/// How often the reader looks at the table when no notification arrives:
/// the fallback when one is missed or the listener is reconnecting; and
/// how long a historical read waits at a sequence whose fill was refused
/// before it looks again. Go: `livePollInterval`, chosen, not measured.
/// The reader waits on Tokio's timer, not on the store's clock: it is the
/// reader's cadence, not a time the application reads. A historical read
/// waits on the store's clock, as Go's reads wait on `time`.
pub(crate) const LIVE_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

/// The most recent rows the prefill reads at start. Go: `prefillEvents`,
/// chosen, not measured (a small initial load, for startup speed).
pub(crate) const PREFILL_EVENTS: usize = 1000;

/// The most stored payload the prefill reads at start. Go:
/// `prefillBytes`, 4 MiB, chosen, not measured.
pub(crate) const PREFILL_BYTES: usize = 4 << 20;

/// What the reader's lock guards. Go: the fields `sharedReader.mu` guards.
#[derive(Debug)]
struct Guarded {
    buffer: ReaderBuffer,
    /// The failure that ended the reader. Go: `failure`.
    failure: Option<ReadError>,
}

/// The shared reader's state, shared by the reader's task and every live
/// stream.
#[derive(Debug)]
pub(crate) struct SharedReader {
    guarded: Mutex<Guarded>,
    /// Sent each time the watermark moves or the reader ends. Go: `moved`,
    /// closed and replaced on each move.
    moved: watch::Sender<()>,
    /// True once the reader's start has run: at `start`, or, when the
    /// endpoint was down then, once it is up and the reader has started.
    /// Go: `ready`.
    ready: watch::Sender<bool>,
}

impl SharedReader {
    /// A reader whose buffer is bounded by `bound` bytes of stored
    /// payload, with no watermark.
    pub(crate) fn new(bound: usize) -> Self {
        Self {
            guarded: Mutex::new(Guarded {
                buffer: ReaderBuffer::new(bound),
                failure: None,
            }),
            moved: watch::Sender::new(()),
            ready: watch::Sender::new(false),
        }
    }

    /// Marks the reader's start as run. Go: `close(r.ready)`.
    pub(crate) fn mark_ready(&self) {
        self.ready.send_replace(true);
    }

    /// Whether the reader's start has run. Go: `isReady`.
    pub(crate) fn is_ready(&self) -> bool {
        *self.ready.borrow()
    }

    /// Returns once the reader's start has run, or the reader has ended.
    /// Go: `awaitReady`, whose context is the caller's future.
    pub(crate) async fn await_ready(&self) {
        let mut ready = self.ready.subscribe();
        let mut moved = self.subscribe();
        while !*ready.borrow_and_update() && self.failed().is_none() {
            // Both senders live as long as `self`, which this borrows.
            tokio::select! {
                _ = ready.changed() => {}
                _ = moved.changed() => {}
            }
        }
    }

    /// The lock. A poisoned lock is used as it stands: each change under it
    /// is one call of the buffer's, which leaves it whole.
    fn lock(&self) -> MutexGuard<'_, Guarded> {
        self.guarded.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The watermark. Go: `current`.
    pub(crate) fn current(&self) -> Option<Seq> {
        self.lock().buffer.stats().watermark
    }

    /// Marks a read of rows into the buffer as in progress. Go:
    /// `beginRead`.
    pub(crate) fn begin_read(&self) {
        self.lock().buffer.begin_read();
    }

    /// Ends the read. Go: `endRead`.
    pub(crate) fn end_read(&self) {
        self.lock().buffer.end_read();
    }

    /// Adds one row and raises the watermark to it. Go: `take`.
    pub(crate) fn take(&self, entry: BufferEntry) {
        self.lock().buffer.take(entry);
    }

    /// Removes the erased sequences from the buffer and, while a read is in
    /// progress, keeps them so that the read does not take them. Go:
    /// `sharedReader.dropErased`.
    pub(crate) fn drop_erased(&self, erased: &HashSet<Seq>) {
        self.lock().buffer.drop_erased(erased);
    }

    /// Sets the watermark. Go: `cover`.
    pub(crate) fn cover(&self, watermark: Option<Seq>) {
        self.lock().buffer.cover(watermark);
    }

    /// Fills the buffer at start. Go: the statements of `prefill` after
    /// its query.
    pub(crate) fn prefill(&self, newest_first: Vec<BufferEntry>, stopped_early: bool) {
        self.lock().buffer.prefill(newest_first, stopped_early);
    }

    /// Sets the watermark and wakes the waiting streams. Go: `publish`.
    pub(crate) fn publish(&self, watermark: Option<Seq>) {
        self.cover(watermark);
        self.wake_streams();
    }

    /// Wakes every stream waiting for the watermark to move. Go: `wake`.
    pub(crate) fn wake_streams(&self) {
        self.moved.send_replace(());
    }

    /// A receiver that sees each move from now on. A stream marks the
    /// current state seen before it reads, so that a move after the read
    /// is not missed. Go: the `moved` channel `read` returns.
    pub(crate) fn subscribe(&self) -> watch::Receiver<()> {
        self.moved.subscribe()
    }

    /// The first matching entry above `position`, read under the lock.
    /// Go: `read`.
    pub(crate) fn read(
        &self,
        position: Option<Seq>,
        matches: impl Fn(&EventMetadata) -> bool,
    ) -> BufferRead {
        self.lock().buffer.read(position, matches)
    }

    /// The buffer and the watermark, as one state. Go: `stats`.
    pub(crate) fn stats(&self) -> BufferStats {
        self.lock().buffer.stats()
    }

    /// Ends the reader of `table_name` on `failure`, naming the watermark
    /// it stopped at; hands the reader's failure to `stopped`; then wakes
    /// every stream, which yields it. Go: `fail`, whose `readerStopped`
    /// comes between the two.
    pub(crate) fn fail(
        &self,
        table_name: &TableName,
        failure: ReadError,
        stopped: impl FnOnce(&ReadError),
    ) {
        let failure = {
            let mut guarded = self.lock();
            let watermark = guarded.buffer.stats().watermark.map_or(0, Seq::get);
            let failure = ReadError::new(ReadFailure::ReaderStopped {
                table_name: table_name.clone(),
                watermark,
                source: failure,
            });
            guarded.failure = Some(failure.clone());
            failure
        };
        stopped(&failure);
        self.wake_streams();
    }

    /// The failure that ended the reader, if one has. Go: `failed`.
    pub(crate) fn failed(&self) -> Option<ReadError> {
        self.lock().failure.clone()
    }
}
