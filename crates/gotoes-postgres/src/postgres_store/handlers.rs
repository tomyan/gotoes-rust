//! The store's two callbacks, the reader failure handler and the health
//! change handler, and its `Health`. Go: `Config.OnReaderError`,
//! `Config.OnHealthChange` (`config.go`) and `Store.Health` (`health.go`)
//! at commit d9c89c7; `MAPPING.md`, "Reader failure, the reader failure
//! handler and health (slice E6)".

use gotoes::{Clock, Health, HealthReporter};

use super::PostgresStore;
use crate::ReaderFailure;

impl<C> PostgresStore<C> {
    /// The store with `handler` given each failed attempt of its shared
    /// reader (the read and fill steps) and of its watermark checkpoint,
    /// once the store is started. Go: `Config.OnReaderError`.
    ///
    /// The calls are made one at a time, in the order of the failures,
    /// each on a thread of the Tokio runtime's blocking pool, so the
    /// handler may block. The reader waits for each call to return before
    /// it acts on the failure: a recoverable failure's back-off starts
    /// when the call returns; for an unrecoverable one, every live poll and
    /// live query already yields the failure when the call is made.
    /// [`close`](Self::close) stops that wait and does not wait for a call
    /// in progress: when it returns, a call that had started may still be
    /// running, and one call may still start, for a failure handed over as
    /// `close` began; no other call is made after that. A handler that
    /// panics is taken as a call that returned. A handler set after
    /// [`start`](Self::start) is given the failures from then on. With no
    /// handler a failure is dropped; [`ReaderFailure::log_level`] and
    /// [`ReaderFailure::log_message`] give the level and message Go's
    /// default handler logs.
    ///
    /// # Examples
    ///
    /// A handler that closes the store once its reader has stopped. It
    /// holds the store through a [`Weak`](std::sync::Weak), since an `Arc`
    /// would keep the store from being dropped, and closes it from its own
    /// thread:
    ///
    /// ```no_run
    /// use std::sync::{Arc, OnceLock, Weak};
    ///
    /// use gotoes_postgres::{Next, PostgresStore, TableName};
    /// use tokio_postgres::NoTls;
    ///
    /// # async fn build(config: tokio_postgres::Config) -> Result<(), Box<dyn std::error::Error>> {
    /// let table: TableName = "carrier_quotes".parse()?;
    /// let this: Arc<OnceLock<Weak<PostgresStore>>> = Arc::default();
    /// let handle = Arc::clone(&this);
    /// let store = Arc::new(PostgresStore::new(config, NoTls, table).with_reader_failure_handler(
    ///     move |failure| {
    ///         eprintln!("{} {}: {}", failure.log_level(), failure.log_message(), failure.cause);
    ///         if failure.next == Next::Stopped
    ///             && let Some(store) = handle.get().and_then(Weak::upgrade)
    ///         {
    ///             tokio::runtime::Handle::current().block_on(store.close());
    ///         }
    ///     },
    /// ));
    /// let _ = this.set(Arc::downgrade(&store));
    /// store.start().await?;
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn with_reader_failure_handler(
        self,
        handler: impl FnMut(ReaderFailure) + Send + 'static,
    ) -> Self {
        Self::wrapping(self.core.with_reader_failure_handler(handler))
    }

    /// The store with `handler` given its [`Health`] each time it changes:
    /// its state, the set of its reasons' conditions and their `since`, a
    /// reason's detail, or its own `since`. Go: `Config.OnHealthChange`.
    ///
    /// The first call is after [`start`](Self::start), with the `Health`
    /// `start` established, and only when that is not `Ok`. The calls are
    /// made one at a time and in order, each on a thread of the Tokio
    /// runtime's blocking pool, and nothing in the store waits for a call.
    /// When the `Health` changes during a call, the next call carries the
    /// `Health` as it is when that call begins, so a change undone during a
    /// call is not passed, and each call differs from the one before.
    /// [`close`](Self::close) does not wait for a call in progress: when it
    /// returns, a call that had started may still be running, and one call
    /// may still start, for a change published before `close`; no other
    /// call is made after that. The change to `Failed` that `close` makes
    /// is not passed. A handler may close the store as the reader failure
    /// handler's example does, and one that panics is taken as a call that
    /// returned. With no handler nothing is called.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use gotoes::HealthState;
    /// use gotoes_postgres::{PostgresStore, TableName};
    /// use tokio_postgres::NoTls;
    ///
    /// # fn build(config: tokio_postgres::Config) -> Result<PostgresStore, Box<dyn std::error::Error>> {
    /// let table: TableName = "carrier_quotes".parse()?;
    /// let store = PostgresStore::new(config, NoTls, table).with_health_change_handler(|health| {
    ///     if health.state != HealthState::Ok {
    ///         eprintln!("the quote store is {} since {}", health.state, health.since);
    ///     }
    /// });
    /// # Ok(store)
    /// # }
    /// ```
    #[must_use]
    pub fn with_health_change_handler(self, handler: impl FnMut(Health) + Send + 'static) -> Self {
        Self::wrapping(self.core.with_health_change_handler(handler))
    }
}

impl<C: Clock + Clone + 'static> HealthReporter for PostgresStore<C> {
    /// The `Health` the store last published, with no query: before
    /// [`start`](Self::start), `Failed` with `not_started` since the store
    /// was built; after [`close`](Self::close), `Failed` with `closed`;
    /// once the shared reader has stopped, `Failed`, with `reader_stopped`
    /// beside the other conditions that hold; otherwise `Degraded` while
    /// any condition holds, and `Ok` with no reasons when none does. Go:
    /// `Health`.
    fn health(&self) -> Health {
        self.core.current_health()
    }
}
