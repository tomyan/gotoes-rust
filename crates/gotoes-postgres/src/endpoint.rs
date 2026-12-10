//! Whether the store's one endpoint, `primary`, is up: reachable and
//! checked. An endpoint that cannot be reached at `start` is marked down,
//! `start` succeeds, and the store tries it again until its checks pass.
//! Go: `reachability` and the `endpoint` methods
//! (`endpoint_reachability.go`), `isUnreachable`'s use on a check's error,
//! and `primaryDownError` (`endpoint.go`) at commit d9c89c7.

mod reach;

#[cfg(test)]
mod tests;

use std::sync::{Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;
use tokio::task::AbortHandle;

use crate::error::primary::{PrimaryUnavailable, Purpose};
use crate::reader_problem::Timestamp;
use crate::{StartError, TableName};

pub(crate) use reach::is_unreachable_start;

/// The name of the store's one endpoint, as Go names a store's primary.
pub(crate) const PRIMARY: &str = "primary";

/// Why the endpoint is down, after its latest attempt. Go: the fields of
/// `reachability` that `recordDown` sets.
#[derive(Debug, Clone)]
pub(crate) struct Down {
    /// When the endpoint went down; later attempts keep it.
    pub(crate) since: Timestamp,
    /// The latest attempt's failure.
    pub(crate) cause: StartError,
    /// The latest attempt reached the endpoint and a check failed, rather
    /// than not reaching it. Go: `checkFailed`.
    pub(crate) check_failed: bool,
}

/// The endpoint's state, shared by the store, its streams and its tasks.
/// Up from construction, so that a store whose endpoint answers at
/// `start` behaves as before. Go: `reachability`.
#[derive(Debug)]
pub(crate) struct Endpoint {
    down: Mutex<Option<Down>>,
    /// True while the endpoint is up; a wait for it watches this. Go:
    /// `ready`, closed while up and replaced when it goes down.
    up: watch::Sender<bool>,
    /// The check in flight, including one abandoned at its deadline, which
    /// `close` aborts; `Closed` once it has, after which no check starts.
    /// Go: `checking`.
    check: Mutex<Check>,
}

/// The endpoint's one check. Go: `checking`.
#[derive(Debug, Default)]
enum Check {
    #[default]
    None,
    Running(AbortHandle),
    /// The store has closed: a reconnect still running starts none.
    Closed,
}

impl Default for Endpoint {
    fn default() -> Self {
        Self {
            down: Mutex::default(),
            up: watch::Sender::new(true),
            check: Mutex::default(),
        }
    }
}

/// A lock whose holder changes one value with no `await`; a poisoned one
/// is used as it stands.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Endpoint {
    /// Records that an attempt could not reach the endpoint, because of
    /// `cause`, at `at`. Go: `markDown`.
    pub(crate) fn mark_down(&self, cause: StartError, at: Timestamp) {
        self.record_down(cause, at, false);
    }

    /// Records that an attempt reached the endpoint and a check failed,
    /// because of `cause`, at `at`. Go: `markCheckFailed`.
    pub(crate) fn mark_check_failed(&self, cause: StartError, at: Timestamp) {
        self.record_down(cause, at, true);
    }

    /// Go: `recordDown`: the outage's start stays, the cause and its case
    /// follow the latest attempt.
    fn record_down(&self, cause: StartError, at: Timestamp, check_failed: bool) {
        let mut down = locked(&self.down);
        let since = down.as_ref().map_or(at, |down| down.since);
        *down = Some(Down {
            since,
            cause,
            check_failed,
        });
        self.up.send_replace(false);
    }

    /// Records that the endpoint connected and passed its checks, and
    /// wakes every wait for it. Go: `markUp`.
    pub(crate) fn mark_up(&self) {
        *locked(&self.down) = None;
        self.up.send_replace(true);
    }

    /// Whether the endpoint is up. Go: `isUp`.
    pub(crate) fn is_up(&self) -> bool {
        locked(&self.down).is_none()
    }

    /// Why the endpoint is down, or `None` while it is up. Go: `downSince`.
    pub(crate) fn down(&self) -> Option<Down> {
        locked(&self.down).clone()
    }

    /// The refusal of `purpose` on `table_name` while the endpoint is
    /// down; `Ok` while it is up. Go: `primaryDownError` and its callers,
    /// which refuse before any query.
    pub(crate) fn refusal(
        &self,
        purpose: Purpose,
        table_name: &TableName,
    ) -> Result<(), PrimaryUnavailable> {
        match self.down() {
            None => Ok(()),
            Some(down) => Err(PrimaryUnavailable::new(
                purpose,
                table_name.clone(),
                down.since.wall,
                down.cause,
                down.check_failed,
            )),
        }
    }

    /// Returns once the endpoint is up. Go: `awaitUp`, whose context is
    /// the caller's future, ended by dropping it.
    pub(crate) async fn await_up(&self) {
        let mut up = self.up.subscribe();
        // The sender lives as long as `self`, which this borrows.
        let _ = up.wait_for(|up| *up).await;
    }

    /// Claims the endpoint's one check and starts it with `running`:
    /// `false` while an earlier one, perhaps abandoned at its deadline, has
    /// not ended, or once the store has closed, and then nothing is sent.
    /// Go: `claimCheck`.
    pub(crate) fn claim_check(&self, running: impl FnOnce() -> AbortHandle) -> bool {
        let mut check = locked(&self.check);
        match &*check {
            Check::Closed => false,
            Check::Running(task) if !task.is_finished() => false,
            Check::None | Check::Running(_) => {
                *check = Check::Running(running());
                true
            }
        }
    }

    /// Stops the check in flight, if any, and every later one: the store
    /// is closing.
    pub(crate) fn close_checks(&self) {
        if let Check::Running(task) = std::mem::replace(&mut *locked(&self.check), Check::Closed) {
            task.abort();
        }
    }
}
