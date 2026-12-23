//! A store for tests that forwards to another and changes one answer
//! (founder decision 85; factoring finding 147), so that a bound added to
//! [`EventStore`] or to its stream is implemented once, here.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gotoes::{EventStore, Health, HealthReporter};
use tokio::sync::watch;

mod call;
#[cfg(test)]
mod start_time_tests;
mod store;
mod stream;
#[cfg(test)]
mod tests;

pub use call::{Call, Method};
pub use stream::ForwardedStream;

/// What a held call waits for.
type Hold = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

/// Makes the error a refused call answers with, as often as it is given.
type MakeError<E> = Arc<dyn Fn() -> E + Send + Sync>;

/// A store that forwards every method of [`EventStore`] to `store`, and
/// every method of the stream it gives to the store's stream,
/// [`QueryStart::start_after`](gotoes::QueryStart::start_after) among them;
/// records each call; and, where a test asks, holds a method's calls,
/// refuses its next call or reports a health of the test's.
///
/// Each call is recorded when its method is called, before its future is
/// first polled. The store's stream must be [`Unpin`], as the memory
/// store's, PostgreSQL's and the client's are, so that the stream can
/// report its start after it has been polled.
///
/// # Examples
///
/// A store whose waits never end, over the memory store:
///
/// ```
/// use std::time::Duration;
///
/// use gotoes::EventStore;
/// use gotoes_memorystore::MemoryStore;
/// use gotoes_testkit::{Call, ForwardingStore, Method, seq};
///
/// # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
/// let store = ForwardingStore::new(MemoryStore::new())
///     .with_hold(Method::WaitForSequence, std::future::pending);
/// let waited = tokio::time::timeout(Duration::from_millis(10), store.wait_for_sequence(seq(1)));
///
/// assert!(waited.await.is_err());
/// assert_eq!(store.calls(), [Call::WaitForSequence(seq(1))]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct ForwardingStore<S: EventStore> {
    store: S,
    calls: watch::Sender<Vec<Call>>,
    holds: HashMap<Method, Hold>,
    refusals: Mutex<HashMap<Method, MakeError<S::Error>>>,
    health: Option<Health>,
    dropped: Arc<AtomicUsize>,
}

/// What [`ForwardingStore::call`] found for one call: the hold it waits
/// for and the refusal it answers with, either of which may be absent.
struct Answer<E> {
    hold: Option<Hold>,
    refusal: Option<MakeError<E>>,
}

impl<E> Answer<E> {
    /// Waits for the call's hold, when it has one.
    async fn held(&self) {
        if let Some(hold) = &self.hold {
            hold().await;
        }
    }
}

impl<S: EventStore> ForwardingStore<S> {
    /// A store that forwards every call to `store`.
    #[must_use]
    pub fn new(store: S) -> Self {
        Self {
            store,
            calls: watch::Sender::new(Vec::new()),
            holds: HashMap::new(),
            refusals: Mutex::new(HashMap::new()),
            health: None,
            dropped: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// The store it forwards to. A call made on it directly is not
    /// recorded.
    pub fn store(&self) -> &S {
        &self.store
    }

    /// The same store, each later call of `method` recorded, then held
    /// until the future `hold()` returns is ready, then forwarded: a call
    /// that never returns (`std::future::pending`), or one that waits at a
    /// gate the test opens. A second hold of the same method replaces the
    /// first.
    #[must_use]
    pub fn with_hold<H, F>(mut self, method: Method, hold: H) -> Self
    where
        H: Fn() -> F + Send + Sync + 'static,
        F: Future<Output = ()> + Send + 'static,
    {
        let hold: Hold = Arc::new(move || Box::pin(hold()));
        self.holds.insert(method, hold);
        self
    }

    /// The same store, the next call of `method` recorded and answered
    /// with `error` in place of the store's answer, after its hold if it
    /// has one; later calls are forwarded. A query so answered gives a
    /// stream that yields `error` from every poll and reports it as its
    /// start, and never ends, as a stream the store refused does. A second
    /// refusal of the same method replaces the first.
    ///
    /// # Panics
    ///
    /// When a thread panicked while it held the store's refusals.
    #[must_use]
    pub fn with_refusal(self, method: Method, error: S::Error) -> Self
    where
        S::Error: Clone,
    {
        let refusal: MakeError<S::Error> = Arc::new(move || error.clone());
        self.refusals
            .lock()
            .expect("not poisoned")
            .insert(method, refusal);
        self
    }

    /// Every call made through the store, in the order the methods were
    /// called.
    #[must_use]
    pub fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }

    /// Returns once `count` calls of `method` have been recorded.
    ///
    /// # Panics
    ///
    /// When that has not happened within `within`; the message names the
    /// method and both counts.
    pub async fn called_within(&self, method: Method, count: usize, within: Duration) {
        let made = |calls: &Vec<Call>| calls.iter().filter(|call| call.method() == method).count();
        let mut receiver = self.calls.subscribe();
        let reached = tokio::time::timeout(within, receiver.wait_for(|calls| made(calls) >= count));
        if reached.await.is_err() {
            let calls = made(&self.calls.borrow());
            panic!("{count} calls of {method:?} not made within {within:?}; {calls} were");
        }
    }

    /// How many of the streams the store gave have been dropped.
    #[must_use]
    pub fn streams_dropped(&self) -> usize {
        self.dropped.load(Ordering::SeqCst)
    }

    /// Records `call`, and takes what it is to wait for and answer with.
    fn call(&self, call: Call) -> Answer<S::Error> {
        let method = call.method();
        self.calls.send_modify(|calls| calls.push(call));
        let refusal = self.refusals.lock().expect("not poisoned").remove(&method);
        Answer {
            hold: self.holds.get(&method).cloned(),
            refusal,
        }
    }
}

impl<S: EventStore + HealthReporter> ForwardingStore<S> {
    /// The same store, reporting `health` in place of the store's.
    #[must_use]
    pub fn with_health(mut self, health: Health) -> Self {
        self.health = Some(health);
        self
    }
}

impl<S: EventStore + HealthReporter> HealthReporter for ForwardingStore<S> {
    /// The health given to [`with_health`](Self::with_health), or else the
    /// store's.
    fn health(&self) -> Health {
        self.health.clone().unwrap_or_else(|| self.store.health())
    }
}

impl<S: EventStore + Default> Default for ForwardingStore<S> {
    /// A store that forwards every call to `S::default()`.
    fn default() -> Self {
        Self::new(S::default())
    }
}

impl<S: EventStore + fmt::Debug> fmt::Debug for ForwardingStore<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ForwardingStore")
            .field("store", &self.store)
            .field("calls", &*self.calls.borrow())
            .field("held", &self.holds.keys().collect::<Vec<_>>())
            .field("health", &self.health)
            .field("streams_dropped", &self.streams_dropped())
            .finish_non_exhaustive()
    }
}
