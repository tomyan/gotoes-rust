//! Where a live stream starts: the sequence the start frame of
//! `PROTOCOL.md` section 7 holds (founder decision 77). Go's live streams
//! resolve their start and keep it to themselves: the memory store's in
//! `QueryEvents` (`liveStartCursor`), the PostgreSQL store's at the open
//! or the first `Next` (`fixOpenBound`, `bufferedLiveStream.startLive`).

use std::future::Future;

use crate::Seq;

/// A query's stream that reports the sequence a live query starts after.
/// Every store's stream implements it ([`EventStore::EventStream`]).
///
/// [`EventStore::EventStream`]: crate::EventStore::EventStream
///
/// # Examples
///
/// The start of a live stream of a carrier's quotes, on any store:
///
/// ```
/// use gotoes::{Delivery, EventStore, Filter, LiveStart, QueryOptions, Seq, Start};
///
/// async fn quotes_from_now<S: EventStore>(store: &S) -> Result<Option<Seq>, S::Error> {
///     let quotes = Filter::default().with_schema_types(["quote_received_v1"]);
///     let options = QueryOptions::default()
///         .with_delivery(Delivery::Live)
///         .with_start(Start::Now);
///     let mut stream = store.query_events(vec![quotes], options).await;
///     stream.start_after().await
/// }
/// ```
pub trait LiveStart {
    /// The stream's error.
    type Error;

    /// The sequence a live stream starts after, or `None` for a start
    /// before the first sequence: every event the stream delivers is above
    /// it, and it delivers each event it selects above it. It is the
    /// store's position, not the sequence of an event the query selects.
    ///
    /// A stream whose start is not yet resolved resolves it first, as its
    /// first poll would, and is not resolved again by a poll; a stream
    /// that has delivered events still reports where it started. Dropping
    /// the future loses nothing: the stream keeps what was done, and the
    /// next call or poll goes on from it. How long it may wait is the
    /// store's, as a poll's is.
    ///
    /// # Errors
    ///
    /// A refused stream's refusal, the error of its first item; the error
    /// of a failure while resolving the start, after which a later call or
    /// poll tries again; and, for a stream that is not live (a historical
    /// query's, a snapshot's), the store's error of kind
    /// [`NotSupported`](crate::StoreErrorKind::NotSupported).
    fn start_after(&mut self) -> impl Future<Output = Result<Option<Seq>, Self::Error>> + Send;
}
