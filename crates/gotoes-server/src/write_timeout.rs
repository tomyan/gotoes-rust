//! The write timeout of a connection: Go's per-frame write deadline
//! (`sse/writer.go`), set where the writes are made, because an `axum`
//! body is polled only when the server can write and so cannot see a
//! write that does not complete (`MAPPING.md`, area S, "Authorisation,
//! the observer and the write timeout (slice C3)").

use std::fmt;
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::serve::Listener;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::task::{Id, try_id};
use tokio::time::Sleep;

use crate::NonZeroDuration;
use crate::longest_wait::LONGEST_WAIT;

#[cfg(test)]
pub(crate) mod tests;

/// The tasks whose connection a write timeout ended, with when. `hyper`'s
/// HTTP/1 connection drops its response in the task and the poll in which
/// its write failed, so the stream route's response, dropped there, finds
/// its task here and reports the write timeout as Go does
/// (`CloseReason::WriteTimeout`). Two limits (`TIDY.md`, "2026-12-07,
/// slice C3", item 14): Tokio may give a finished task's id to a later
/// task (today it counts them up), so a record is taken only within
/// [`KEPT_FOR`] of being made; and under HTTP/2, whose responses are
/// written by tasks of their own, the record is not found and the close
/// is reported as `RequestCancelled`.
static TIMED_OUT: Mutex<Vec<(Id, Instant)>> = Mutex::new(Vec::new());

/// How long a record of [`TIMED_OUT`] is kept: the response is dropped in
/// the same poll as the failed write, microseconds later, so an older
/// record is a connection whose response was not a stream's.
const KEPT_FOR: Duration = Duration::from_secs(1);

/// Records that the current task's connection timed out.
fn record_timed_out() {
    let Some(task) = try_id() else { return };
    let mut timed_out = TIMED_OUT.lock().unwrap_or_else(PoisonError::into_inner);
    record(&mut timed_out, task, Instant::now());
}

/// Whether the current task's connection timed out, forgetting it.
pub(crate) fn take_timed_out() -> bool {
    let Some(task) = try_id() else { return false };
    let mut timed_out = TIMED_OUT.lock().unwrap_or_else(PoisonError::into_inner);
    take(&mut timed_out, &task, Instant::now())
}

/// Adds `task`'s record made at `now` to `records`, removing those older
/// than [`KEPT_FOR`].
fn record<K>(records: &mut Vec<(K, Instant)>, task: K, now: Instant) {
    records.retain(|(_, at)| now.saturating_duration_since(*at) < KEPT_FOR);
    records.push((task, now));
}

/// Removes `task`'s record from `records`, and whether it had one made
/// less than [`KEPT_FOR`] before `now`.
fn take<K: PartialEq>(records: &mut Vec<(K, Instant)>, task: &K, now: Instant) -> bool {
    let found = records
        .iter()
        .position(|(id, at)| id == task && now.saturating_duration_since(*at) < KEPT_FOR);
    match found {
        Some(found) => {
            records.swap_remove(found);
            true
        }
        None => false,
    }
}

/// A listener whose connections fail a write or flush that has not
/// completed within the timeout; made by
/// [`Server::write_timeout_listener`](crate::Server::write_timeout_listener).
#[derive(Debug)]
pub struct WriteTimeoutListener<L> {
    listener: L,
    timeout: NonZeroDuration,
}

impl<L> WriteTimeoutListener<L> {
    /// `listener`, whose connections' writes time out after `timeout`.
    pub(crate) const fn new(listener: L, timeout: NonZeroDuration) -> Self {
        Self { listener, timeout }
    }
}

impl<L: Listener> Listener for WriteTimeoutListener<L> {
    type Io = WriteTimeoutIo<L::Io>;
    type Addr = L::Addr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (io, address) = self.listener.accept().await;
        (WriteTimeoutIo::new(io, self.timeout), address)
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        self.listener.local_addr()
    }
}

/// A connection whose writes time out: the deadline starts at the first
/// write, flush or shutdown that cannot complete at once, is kept while bytes are
/// written, and is cleared when a flush completes. When it passes, the
/// pending write, flush or shutdown fails with [`io::ErrorKind::TimedOut`]. Reads
/// are passed through.
pub struct WriteTimeoutIo<T> {
    io: T,
    timeout: NonZeroDuration,
    /// The deadline of the writes not yet flushed, once one could not
    /// complete at once.
    deadline: Option<Pin<Box<Sleep>>>,
}

impl<T> WriteTimeoutIo<T> {
    /// `io`, whose writes time out after `timeout`.
    pub(crate) const fn new(io: T, timeout: NonZeroDuration) -> Self {
        Self {
            io,
            timeout,
            deadline: None,
        }
    }

    /// The connection it wraps.
    #[must_use]
    pub const fn get_ref(&self) -> &T {
        &self.io
    }

    /// `pending` when the deadline has not passed, starting it if it has
    /// not started; the timeout's error when it has.
    fn wait<R>(
        &mut self,
        context: &mut Context<'_>,
        pending: Poll<io::Result<R>>,
    ) -> Poll<io::Result<R>> {
        let timeout = self.timeout.get().min(LONGEST_WAIT);
        let deadline = self
            .deadline
            .get_or_insert_with(|| Box::pin(tokio::time::sleep(timeout)));
        match deadline.as_mut().poll(context) {
            Poll::Ready(()) => {
                record_timed_out();
                Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("a write did not complete within {timeout:?}"),
                )))
            }
            Poll::Pending => pending,
        }
    }
}

impl<T> fmt::Debug for WriteTimeoutIo<T> {
    /// Writes the timeout and whether a deadline is running; the
    /// connection is not written.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WriteTimeoutIo")
            .field("timeout", &self.timeout)
            .field("waiting", &self.deadline.is_some())
            .finish_non_exhaustive()
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for WriteTimeoutIo<T> {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().io).poll_read(context, buffer)
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for WriteTimeoutIo<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        match Pin::new(&mut this.io).poll_write(context, buffer) {
            Poll::Pending => this.wait(context, Poll::Pending),
            Poll::Ready(result) => Poll::Ready(result),
        }
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffers: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        match Pin::new(&mut this.io).poll_write_vectored(context, buffers) {
            Poll::Pending => this.wait(context, Poll::Pending),
            Poll::Ready(result) => Poll::Ready(result),
        }
    }

    fn is_write_vectored(&self) -> bool {
        self.io.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        match Pin::new(&mut this.io).poll_flush(context) {
            Poll::Pending => this.wait(context, Poll::Pending),
            Poll::Ready(result) => {
                this.deadline = None;
                Poll::Ready(result)
            }
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        match Pin::new(&mut this.io).poll_shutdown(context) {
            Poll::Pending => this.wait(context, Poll::Pending),
            Poll::Ready(result) => Poll::Ready(result),
        }
    }
}
