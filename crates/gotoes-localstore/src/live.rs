//! Live streams: their registration with a store, how an append wakes
//! them, and how each reads on from its position. Go:
//! `memorystore/live_stream.go`, `subscription.go`, and `notifySubscribers`
//! and `removeSubscription` (`memorystore/store.go`).
//!
//! A live stream holds no copy of the events: it is a position, and each
//! poll asks its store's [`LiveSource`] for the next event after it that
//! the query selects. An append wakes each stream whose selection accepts
//! an appended event; a stream keeps its waker before it reads, so an
//! append either lands before the read or wakes the stream after it.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Waker;

use gotoes::query_rules::Selection;
use gotoes::{Event, Seq};
use time::OffsetDateTime;

mod read;
#[cfg(test)]
mod tests;

pub(crate) use read::LiveRead;

/// What a live stream reads from its store at each poll.
pub trait LiveSource {
    /// The store's failure of a read.
    type Error;

    /// The first stored event after `after` (`None`: from the first stored
    /// event) that `selection` accepts at the store clock's time read now,
    /// the caller's own copy; `None` when there is none yet.
    ///
    /// # Errors
    ///
    /// The store's failure of the read. The stream yields it as
    /// [`Error::Store`](crate::Error::Store), and its next poll reads again
    /// from the same position.
    fn next_event(
        &self,
        after: Option<Seq>,
        selection: &Selection,
    ) -> Result<Option<Event>, Self::Error>;
}

/// The live streams registered with a store: a handle, whose clones reach
/// the same registrations. Go: `Store.subscriptions` and `nextSubID`,
/// guarded by `subMu`.
///
/// Its lock is held only inside its methods, with no code under it that
/// can panic part way, so a poisoned lock is used as it is.
#[derive(Default, Clone)]
pub struct Subscribers {
    registry: Arc<Mutex<Registry>>,
}

#[derive(Default)]
struct Registry {
    next_id: u64,
    registered: HashMap<u64, Arc<Registration>>,
}

/// What a registration holds: the selection, the waker of the stream's
/// last poll, and whether the store has closed it. Go: `subscription`.
struct Registration {
    selection: Selection,
    waker: Mutex<Option<Waker>>,
    closed: AtomicBool,
}

/// One live stream's registration, made by [`Subscribers::register`]. It
/// removes the registration when dropped. Go: `subscription`, and
/// `liveEventStream.Close`.
#[must_use = "dropping a registration removes it"]
pub struct Subscription {
    registry: Arc<Mutex<Registry>>,
    id: u64,
    registration: Arc<Registration>,
}

impl Subscribers {
    /// Registers a live stream of `selection`.
    pub fn register(&self, selection: Selection) -> Subscription {
        let registration = Arc::new(Registration {
            selection,
            waker: Mutex::new(None),
            closed: AtomicBool::new(false),
        });
        let mut registry = self.registry();
        let id = registry.next_id;
        registry.next_id += 1;
        registry.registered.insert(id, Arc::clone(&registration));
        Subscription {
            registry: Arc::clone(&self.registry),
            id,
            registration,
        }
    }

    /// Wakes every registered stream whose selection accepts one of
    /// `appended` at `now`. Go: `notifySubscribers`.
    pub fn wake(&self, appended: &[Event], now: OffsetDateTime) {
        for registration in self.registry().registered.values() {
            if appended
                .iter()
                .any(|event| registration.selection.accepts(&event.metadata, now))
            {
                registration.wake();
            }
        }
    }

    /// Marks every registered stream closed, wakes it, and forgets it. Go:
    /// the streams `Lifecycle.Close` closes.
    pub fn close_all(&self) {
        for (_, registration) in self.registry().registered.drain() {
            registration.closed.store(true, Ordering::SeqCst);
            registration.wake();
        }
    }

    /// How many streams are registered.
    #[must_use]
    pub fn len(&self) -> usize {
        self.registry().registered.len()
    }

    /// Whether no stream is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.registry().registered.is_empty()
    }

    fn registry(&self) -> MutexGuard<'_, Registry> {
        lock(&self.registry)
    }
}

impl fmt::Debug for Subscribers {
    /// Writes how many streams are registered.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Subscribers")
            .field("registered", &self.len())
            .finish_non_exhaustive()
    }
}

impl Subscription {
    /// Whether the store has closed the stream.
    pub(crate) fn is_closed(&self) -> bool {
        self.registration.closed.load(Ordering::SeqCst)
    }
}

impl Drop for Subscription {
    /// Removes the registration, so that appends no longer test it.
    fn drop(&mut self) {
        lock(&self.registry).registered.remove(&self.id);
    }
}

impl fmt::Debug for Subscription {
    /// Writes whether the store has closed the stream.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Subscription")
            .field("closed", &self.is_closed())
            .finish_non_exhaustive()
    }
}

impl Registration {
    /// Wakes the stream's last poll, if one is waiting. Go: `signal`.
    fn wake(&self) {
        let waker = lock(&self.waker).take();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Keeps `waker` for the next wake.
    fn wait_with(&self, waker: &Waker) {
        let mut held = lock(&self.waker);
        match held.as_mut() {
            Some(held) => held.clone_from(waker),
            None => *held = Some(waker.clone()),
        }
    }
}

/// `mutex`, locked; a poisoned lock is used as it is, since no code under
/// these locks can panic part way.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
