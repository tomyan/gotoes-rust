//! The store's work on its database, run so that it does not hold up the
//! other tasks of the Tokio runtime it is called on (slice SQ5).
//!
//! The store runs `SQLite` on the caller's thread, under its lock: a call
//! holds its thread while a statement waits for another connection's lock,
//! up to the busy timeout of 1 s (founder decision 115), and while another
//! call holds the store's lock so waiting. On a Tokio runtime with worker
//! threads, a worker held so long also holds up the runtime's timers and
//! sockets, which no other worker may be polling then: slice SQ5 saw a
//! test's sleep of 100 ms end only once such an append's wait of 1 s had
//! ended (`TIDY.md`, "2027-01-02, slice SQ5").

use std::pin::pin;

use tokio::runtime::{Handle, RuntimeFlavor};

#[cfg(test)]
mod tests;

/// `work` run through [`tokio::task::block_in_place`] when called on a
/// Tokio runtime with worker threads: the worker's other tasks, its timers
/// and its sockets are handed to another thread while `work` runs. Run as
/// it is otherwise: on a current-thread runtime, where `block_in_place`
/// panics and no other thread could take the tasks, and outside a Tokio
/// runtime. On a thread of the runtime's blocking pool, and in the future
/// given to the runtime's `block_on`, `block_in_place` runs `work` as it
/// is.
///
/// # Panics
///
/// As `block_in_place` does, on a runtime with worker threads, off its
/// workers, where Tokio forbids it: in a `LocalSet` driven by the
/// runtime's `block_on` (or `LocalSet::block_on`), and in a current-thread
/// runtime's `block_on` with the multi-thread runtime's handle entered.
/// Tokio gives no public way to tell those places from the ones where it
/// is allowed (slice SQ5's cold review, finding 1; `TIDY.md`, "2027-01-02,
/// slice SQ5").
pub(crate) fn blocking<T>(work: impl FnOnce() -> T) -> T {
    match Handle::try_current() {
        Ok(runtime) if runtime.runtime_flavor() == RuntimeFlavor::MultiThread => {
            tokio::task::block_in_place(work)
        }
        _ => work(),
    }
}

/// `future`, each poll of which runs through [`blocking`].
pub(crate) async fn each_poll_blocking<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    std::future::poll_fn(|context| blocking(|| future.as_mut().poll(context))).await
}
