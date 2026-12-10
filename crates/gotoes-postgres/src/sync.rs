//! The crate's one rule for its locks.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The guard of `mutex`; a poisoned lock is used as it stands. The store's
/// own locks are held to read or change values, with no `await` and no
/// call out, so a panic cannot leave them half changed. The one exception
/// is a handler's callback (`handler.rs`), held while the application's
/// handler runs: a panic there is caught and the store goes on (founder
/// decision 72), and the callback is called again as it stands.
pub(crate) fn locked<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
