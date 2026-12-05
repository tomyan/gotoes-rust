//! What a contract suite needs from a store's tests: the stores it runs
//! its cases on, and what it cannot learn through the store traits. Go:
//! the factory types of `internal/testutil`.

use std::fmt::Display;
use std::future::Future;
use std::ops::RangeInclusive;

use gotoes::{EventStore, Seq};

use crate::ManualClock;

/// Makes the store each case of a suite runs on. Go: `testutil.StoreFactory`
/// and the factory function types of each contract.
///
/// # Examples
///
/// The memory store's factory, as its tests write it:
///
/// ```
/// use gotoes_memorystore::MemoryStore;
/// use gotoes_testkit::{ManualClock, StoreFactory};
///
/// struct Memory;
///
/// impl StoreFactory for Memory {
///     type Store = MemoryStore<ManualClock>;
///
///     async fn store(&self, clock: ManualClock) -> Self::Store {
///         let store = MemoryStore::with_clock(clock);
///         store.start().expect("a new store starts");
///         store
///     }
/// }
///
/// # tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
/// gotoes_testkit::assert_time_erasure(&Memory).await;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait StoreFactory {
    /// The store the suites run on.
    type Store: EventStore + 'static;

    /// A new, empty store on `clock`, serving live queries: started, where
    /// the store has a start.
    fn store(&self, clock: ManualClock) -> impl Future<Output = Self::Store>;

    /// Waits until a live stream opened now on `store` would resolve its
    /// start over every event already appended. Go:
    /// `testutil.AwaitReaderCaughtUp`. The suites fail when it has not
    /// returned within 5 s, Go's deadline. Returns at once: right for a
    /// store that publishes each append before the append returns.
    fn caught_up(&self, store: &Self::Store) -> impl Future<Output = ()> {
        let _ = store;
        async {}
    }

    /// What the store's live [`Start::Now`](gotoes::Start::Now) streams
    /// start after. Go: the `fromNow` argument of
    /// `RunStartPositionContract`. [`NowStart::AfterNewest`] unless a
    /// factory says otherwise.
    const NOW_START: NowStart = NowStart::AfterNewest;

    /// What `store`'s buffer of recent events holds. Go:
    /// `BehindConsumerBackend.Buffered`, or that it is `nil`. Returns
    /// [`Buffer::Unbuffered`]: right for a store that keeps no buffer.
    fn buffer(&self, store: &Self::Store) -> impl Future<Output = Buffer> {
        let _ = store;
        async { Buffer::Unbuffered }
    }
}

/// What a store's buffer of recent events holds, as
/// [`StoreFactory::buffer`] reports it. Go: the two sequences
/// `BehindConsumerBackend.Buffered` returns, or that it is `nil`.
///
/// Exhaustive: a store keeps no buffer, or keeps one that is empty or
/// holds a range, and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Buffer {
    /// The store keeps no buffer.
    Unbuffered,
    /// The store keeps a buffer, which holds nothing yet.
    Empty,
    /// The buffer holds the events from the lower sequence to the higher.
    Holding(RangeInclusive<Seq>),
}

/// What a store's live [`Start::Now`](gotoes::Start::Now) stream starts
/// after. Go: `testutil.FromNowStart`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NowStart {
    /// The newest event when the stream opens: an event appended before
    /// the open is never delivered (the memory store).
    AfterNewest,
    /// The store's reader position when the stream opens: an event
    /// appended just before the open that the reader had not passed may be
    /// delivered, at most once (Go's PostgreSQL store).
    AfterReaderPosition,
}

/// Makes a store that has not been started, and starts and closes it.
/// Go: `testutil.LifecycleStore` and `StoreLifecycleFactory`.
///
/// A start and a close are not on [`EventStore`]: the application holds
/// the store's own type where it makes the store, and so does the factory.
pub trait LifecycleFactory: StoreFactory {
    /// What a refused start returns.
    type StartError: Display;

    /// A new, empty store on `clock` that has not been started.
    fn unstarted(&self, clock: ManualClock) -> impl Future<Output = Self::Store>;

    /// Starts `store`: from then until it is closed it serves live queries.
    fn start(&self, store: &Self::Store) -> impl Future<Output = Result<(), Self::StartError>>;

    /// Closes `store`: its live streams end and it serves no more.
    fn close(&self, store: &Self::Store) -> impl Future<Output = ()>;
}
