//! Where a query's stream starts: the sequence the start frame of
//! `PROTOCOL.md` section 7 and the start line of section 6 hold (founder
//! decision 77), and the window of a `LatestN` query (founder decision
//! 90). Go's streams resolve their start and keep it to themselves: the
//! memory store's in `QueryEvents` (`liveStartCursor`), the PostgreSQL
//! store's at the open or the first `Next` (`fixOpenBound`,
//! `bufferedLiveStream.startLive`, `resolveStart`); no Go stream reports a
//! window.

use std::future::Future;

use time::OffsetDateTime;

use crate::{Seq, StartWindow};

/// A query's stream that reports the sequence it starts after and, for a
/// [`Start::LatestN`](crate::Start::LatestN) query, its window. Every
/// store's stream implements it ([`EventStore::EventStream`]), for a
/// historical query and a live stream alike (founder decision 91, which
/// renamed it from `LiveStart`).
///
/// [`EventStore::EventStream`]: crate::EventStore::EventStream
///
/// # Examples
///
/// The start of a live stream of a carrier's quotes, on any store:
///
/// ```
/// use gotoes::{Delivery, EventStore, Filter, QueryStart, QueryOptions, Seq, Start};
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
pub trait QueryStart {
    /// The stream's error.
    type Error;

    /// The sequence the stream starts after, or `None` for a start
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
    /// poll tries again; and, for a stream that is not a query's (a
    /// snapshot's), the store's error of kind
    /// [`NotSupported`](crate::StoreErrorKind::NotSupported).
    fn start_after(&mut self) -> impl Future<Output = Result<Option<Seq>, Self::Error>> + Send;

    /// The window of a stream whose query has
    /// [`Start::LatestN`](crate::Start::LatestN): how many events it will
    /// deliver from the set the store selected when the query started, and
    /// the first and the last of them; `None` for any other start. It
    /// counts what the stream delivers, after the filters, the upper bound
    /// and the limit; on a live stream, the stored events the start
    /// selects, not those appended after. Every call that succeeds gives
    /// the same window, before and after the stream has delivered events.
    ///
    /// The start is resolved first, as [`start_after`](Self::start_after)
    /// resolves it, and dropping the future loses nothing.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    fn window(&mut self) -> impl Future<Output = Result<Option<StartWindow>, Self::Error>> + Send;

    /// The time a stream that starts at a time starts from: for
    /// [`Start::Time`](crate::Start::Time), the time the store compares
    /// with, rounded as the store rounds it; for
    /// [`Start::Interval`](crate::Start::Interval), the time the store
    /// resolved it to when the query was made; `None` for any other start.
    /// Every event the stream delivers was created at or after it, and a
    /// query that starts at that time selects what the stream selects
    /// (founder decision 92). Every call that succeeds gives the same time.
    ///
    /// The start is resolved first, as [`start_after`](Self::start_after)
    /// resolves it, and dropping the future loses nothing.
    ///
    /// # Errors
    ///
    /// As [`start_after`](Self::start_after)'s.
    fn start_time(
        &mut self,
    ) -> impl Future<Output = Result<Option<OffsetDateTime>, Self::Error>> + Send;
}
