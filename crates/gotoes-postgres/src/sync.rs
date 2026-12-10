//! The crate's one rule for its locks.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The guard of `mutex`. Every lock of the crate is held to change or read
/// values with no `await` and no call out while it is held, so a lock
/// poisoned by a panic elsewhere holds values as they were left, and is
/// used as it stands.
pub(crate) fn locked<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
