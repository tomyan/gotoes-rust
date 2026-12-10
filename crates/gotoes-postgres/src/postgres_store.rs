//! The public store and the stream it returns: each wraps its crate-private
//! core on a `deadpool_postgres::Pool`, and passes each call through,
//! adding nothing (founder decision 67; `MAPPING.md`, "The store on its
//! pool alone (slice E5b)").

use std::fmt;
use std::future::Future;
use std::num::NonZeroUsize;

use deadpool_postgres::Pool;
use gotoes::{
    Clock, ConsistentSnapshotStore, EraseScope, EraserStore, EventBatch, EventParams, EventStore,
    Filter, Payload, QueryOptions, Seq, SnapshotError, SystemClock,
};

use crate::error::primary::Purpose;
use crate::store::Store;
use crate::{BufferStats, DefaultOwner, Error, StartError, Warning};

mod builder;
mod handlers;
mod stream;

pub use builder::PostgresStoreBuilder;
pub use stream::QueryStream;

/// A GoToES event store on one PostgreSQL table. Go: `postgresstore.Store`.
///
/// It takes its connections from a [`deadpool_postgres::Pool`] it builds
/// (founder decisions 1, 57 and 67). It reads the time from `C`, a [`Clock`](gotoes::Clock): by default the [`SystemClock`]. The store is
/// not `Clone`: share it by reference or in an `Arc`. The streams it
/// returns share its caches (the statement shapes, the names read from the
/// table's catalogue and the persisted watermark) and do not borrow it.
/// Dropping the store closes it, as [`close`](Self::close) does, but
/// without waiting for the reader's tasks to end.
///
/// # Examples
///
/// A store of carrier quotes, which appends a quote and then reads the
/// quotes appended from now on as they come:
///
/// ```no_run
/// use gotoes::{Delivery, EventParams, EventStore, Payload, QueryOptions, Start};
/// use gotoes_postgres::{DefaultOwner, PostgresStore, TableName};
/// use serde::Serialize;
/// use tokio_postgres::NoTls;
///
/// #[derive(Serialize)]
/// struct QuoteReceived {
///     carrier: String,
///     price: String,
/// }
///
/// impl Payload for QuoteReceived {
///     const SCHEMA_TYPE: &'static str = "quote_received_v1";
/// }
///
/// # async fn build() -> Result<(), Box<dyn std::error::Error>> {
/// let config: tokio_postgres::Config = "host=localhost user=quotes dbname=quotes".parse()?;
/// let store = PostgresStore::new(config, NoTls, TableName::try_from("carrier_quotes")?)
///     .with_default_owner(DefaultOwner::try_from("parcel_co")?);
/// store.start().await?;
///
/// let quotes = store.query_events(Vec::new(), QueryOptions::default().with_delivery(Delivery::Live).with_start(Start::Now)).await;
/// let quote = QuoteReceived { carrier: "acme".to_owned(), price: "12.50".to_owned() };
/// store
///     .add_event(EventParams::new("delivery", "delivery-1", quote).with_namespace("quotes"))
///     .await?;
/// # drop(quotes);
/// store.close().await;
/// # Ok(())
/// # }
/// ```
pub struct PostgresStore<C = SystemClock> {
    core: Store<Pool, C>,
}

impl<C: fmt::Debug> fmt::Debug for PostgresStore<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.core.fmt(formatter)
    }
}

impl<C> PostgresStore<C> {
    /// The public store over `core`.
    pub(crate) const fn wrapping(core: Store<Pool, C>) -> Self {
        Self { core }
    }

    /// The store with `clock` in place of its clock: the time of `created`
    /// and of an id the store makes is read from it (founder decision 6).
    /// Go calls `time.Now()`.
    #[must_use]
    pub fn with_clock<D: Clock>(self, clock: D) -> PostgresStore<D> {
        PostgresStore::wrapping(self.core.with_clock(clock))
    }

    /// The store with `owner` as the owner of an event appended without
    /// one, in place of `default`. Go: `NewWithOwner` and `Config.Owner`,
    /// whose refusal of an empty owner is [`DefaultOwner`]'s.
    #[must_use]
    pub fn with_default_owner(self, owner: DefaultOwner) -> Self {
        Self::wrapping(self.core.with_default_owner(owner))
    }

    /// The store with `handler` given each [`Warning`]: something that
    /// went wrong and did not fail the call that met it. A warning a call
    /// meets is given on the task of that call, before the call returns, as
    /// Go's `slog.Warn` runs in the call; a warning the `LISTEN` connection's
    /// task meets, its loss and a failed reconnect, is given on that task.
    /// Either way the handler should not block. With no
    /// handler, a warning is dropped (founder decision 3).
    #[must_use]
    pub fn with_warning_handler(self, handler: impl Fn(Warning) + Send + Sync + 'static) -> Self {
        Self::wrapping(self.core.with_warning_handler(handler))
    }

    /// The store with its buffer of recent events bounded by `bytes` of
    /// stored payload (the sum of the payloads' lengths), in place of
    /// [`DEFAULT_BUFFER_BYTES`](crate::DEFAULT_BUFFER_BYTES). One payload
    /// larger than the bound is held on its own. The buffer is made by
    /// [`start`](Self::start), which reads this then. Go:
    /// `Config.BufferBytes`.
    #[must_use]
    pub fn with_buffer_bytes(self, bytes: NonZeroUsize) -> Self {
        Self::wrapping(self.core.with_buffer_bytes(bytes))
    }

    /// The shared reader's buffer and watermark, read as one state; `None`
    /// before [`start`](Self::start). After [`close`](Self::close), the
    /// last state the reader reached. Go: `BufferStats`, which returns the
    /// zero value before `Start`.
    #[must_use]
    pub fn buffer_stats(&self) -> Option<BufferStats> {
        self.core.buffer_stats()
    }

    /// Ends every open live stream, which yields
    /// [`Error::StreamClosed`](crate::Error::StreamClosed) on every poll
    /// from then on; makes the store's health `Failed` with `closed`, since
    /// the time read from its clock; stops the shared reader and closes its `LISTEN`
    /// connection; and makes later live queries
    /// [`Error::StoreClosed`](crate::Error::StoreClosed). Returns once the
    /// store's tasks have ended. A statement a task had sent is not
    /// cancelled, and runs to its end on the server. A second `close` does
    /// nothing; `close` before `start` closes the store all the same.
    /// Appends and historical reads still work. Go: `Close`.
    pub async fn close(&self) {
        self.core.close().await;
    }
}

impl<C: Clock + Clone + 'static> PostgresStore<C> {
    /// Makes the store serve live queries. Checks that the table is what
    /// [`apply_schema`](crate::apply_schema) makes, and asks whether the
    /// server is in recovery or the connection read-only, within 10 s (a
    /// server in recovery or a read-only connection does not fail it: the
    /// store's health reports `writes_refused` until a write of its own is
    /// accepted); loads the
    /// persisted watermark; proves that every sequence above it has a row,
    /// filling those that do not; fills the buffer with the newest rows;
    /// opens the `LISTEN` connection; and starts the shared reader on the
    /// current Tokio runtime. A `LISTEN` connection that cannot be opened
    /// does not fail it: a [`Warning::ListenFailed`](crate::Warning) is
    /// given, the reader looks at the table every 100 ms, and the
    /// connection is tried again. On an error the store is not started,
    /// and nothing the start began is left running; a second `start`, or a
    /// `start` after `close`, is refused. The proof can wait on a
    /// transaction that holds a sequence; dropping the future stops the
    /// start. Appends and historical reads do not need it. Go: `Start`.
    ///
    /// # Errors
    ///
    /// [`StartError`] says which step refused or failed.
    pub async fn start(&self) -> Result<(), StartError> {
        self.core.start().await
    }
}

impl<C: Clock + Clone + 'static> EventStore for PostgresStore<C> {
    type Error = Error;
    type EventStream = QueryStream<C>;

    async fn add_event<P>(&self, params: EventParams<P>) -> Result<Seq, Error>
    where
        P: Payload + Send + 'static,
    {
        self.core.add_event(params).await
    }

    async fn add_event_batch(&self, batch: EventBatch) -> Result<Vec<Seq>, Error> {
        self.core.add_event_batch(batch).await
    }

    /// A historical query reads as its stream is polled. A start at the
    /// latest event of a schema type reads each branch's boundary first,
    /// unless the read has `at_least`, which reads them at its first poll,
    /// after its check. A live query reads the shared reader's buffer, and
    /// the table below it; before `start` it is refused with
    /// [`Error::StoreNotStarted`], after `close` with
    /// [`Error::StoreClosed`], and once the reader has failed with its
    /// failure.
    async fn query_events(&self, filters: Vec<Filter>, options: QueryOptions) -> QueryStream<C> {
        QueryStream::wrapping(EventStore::query_events(&self.core, filters, options).await)
    }

    async fn event_by_seq(&self, seq: Seq) -> Result<gotoes::Event, Error> {
        EventStore::event_by_seq(&self.core, seq).await
    }

    /// Waits until `seq` has a row, looking at each 10 ms mark from the
    /// start (founder decision 61), for at most 5 s (Go's
    /// `waitForSequenceDeadline`, chosen, not measured), measured on the
    /// store's clock and checked after each look; after that, an
    /// [`Error::Read`] of kind `WaitTimeout`. Dropping the future stops
    /// the wait.
    async fn wait_for_sequence(&self, seq: Seq) -> Result<(), Error> {
        EventStore::wait_for_sequence(&self.core, seq).await
    }
}

impl<C: Clock + Clone + 'static> ConsistentSnapshotStore for PostgresStore<C> {
    /// Reads the events `filters` match as a historical query from the
    /// primary, up to the contiguous watermark, hands them to `build`, and
    /// appends the built event as [`add_event`](EventStore::add_event)
    /// does. If a gap marker takes the built event's sequence, the
    /// snapshot is read and `build` called again, at most 5 times. No lock
    /// is taken: an append may commit while `build` runs. Go:
    /// `AppendEventFromSnapshot`.
    async fn append_event_from_snapshot<B, F, P, E>(
        &self,
        filters: Vec<Filter>,
        mut build: B,
    ) -> Result<Seq, SnapshotError<Error, E>>
    where
        B: FnMut(QueryStream<C>) -> F + Send,
        F: Future<Output = Result<EventParams<P>, E>> + Send,
        P: Payload + Send + 'static,
        E: Send,
    {
        let wrapped = move |events| build(QueryStream::wrapping(events));
        self.core.append_event_from_snapshot(filters, wrapped).await
    }
}

impl<C: Clock + Clone + 'static> EraserStore for PostgresStore<C> {
    /// Deletes, in one transaction, every event of exactly the scope's
    /// owner, namespace, aggregate type and aggregate ID, whatever its
    /// schema type, with its idempotency key, so that an erased event's id
    /// can be appended again; returns how many it deleted. No notification
    /// is sent, and deliveries already made are not recalled. Before it
    /// returns, the deleted events are removed from this store's buffer,
    /// so a live stream of this store that has not reached them does not
    /// receive them. A stream that had already read them (a page from the
    /// table, or the event it is delivering) still delivers them, and
    /// another store on the table keeps what it has buffered. It works before [`start`](Self::start) and after
    /// [`close`](Self::close). Dropping the future before the `DELETE` has
    /// returned sends a cancel request, as dropping an append does, so the
    /// transaction rolls back; once it has returned, the commit and the
    /// removal from the buffer run to their end. Go:
    /// `EraseAggregateEvents`.
    ///
    /// # Errors
    ///
    /// [`Error::Erase`] when the transaction does not start, the `DELETE`
    /// fails or the commit fails.
    async fn erase_aggregate_events(&self, scope: &EraseScope) -> Result<u64, Error> {
        self.core
            .refuse_while_down(Purpose::Write("EraseAggregateEvents"))?;
        Ok(self.core.erase_aggregate_events(scope).await?)
    }
}
