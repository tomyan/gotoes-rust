//! The server of `PROTOCOL.md` version 1 over one store: the routes of
//! sections 4, 5, 6, 7 and 9 as an `axum` router.

use std::fmt;
use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post};
use axum::serve::Listener;
use gotoes::{EventStore, HealthReporter};
use gotoes_authorise::{OriginResolver, ReadScopeResolver, WriteScopeResolver};
use http::request::Parts;

use crate::authorisation::{Authorisation, Resolvers};
use crate::routes::{
    Observer, Shared, append, append_batch, event, health, not_found, query, stream, wait,
};
use crate::shutdown::Shutdown;
use crate::{CallerResolver, Observation, RequestLimits, StreamSettings, WriteTimeoutListener};

/// The routes of `PROTOCOL.md` version 1 over one store: `POST /v1/events`
/// (section 4), `POST /v1/events/batch` (section 5),
/// `POST /v1/events/query` (section 6), the live stream
/// `GET /v1/events/stream` (section 7), and `GET /v1/events/{seq}`,
/// `GET /v1/events/wait/{seq}` and `GET /v1/health` (section 9). The
/// health route reports the store's [`HealthReporter::health`]. Without
/// [`Server::with_authorisation`] the server stores the owner a request
/// names and an empty origin, and reads and streams every event a request
/// selects.
///
/// # Examples
///
/// The router of a store, which an application serves with `axum::serve`:
///
/// ```
/// use std::num::NonZeroUsize;
/// use std::sync::Arc;
/// use std::time::Duration;
///
/// use gotoes::{EventStore, HealthReporter};
/// use gotoes_server::{NonZeroDuration, RequestLimits, Server, StreamSettings};
///
/// fn quote_router<S: EventStore + HealthReporter + 'static>(store: Arc<S>) -> axum::Router {
///     let limits = RequestLimits::default()
///         .with_max_batch_events(NonZeroUsize::new(100).expect("not zero"));
///     Server::new(store).with_limits(limits).into_router()
/// }
/// ```
pub struct Server<S> {
    shared: Arc<Shared<S>>,
}

impl<S: EventStore + 'static> Server<S> {
    /// The routes over `store`, with [`RequestLimits::default`],
    /// [`StreamSettings::default`], no authorisation and no observer.
    #[must_use]
    pub fn new(store: Arc<S>) -> Self {
        Self {
            shared: Arc::new(Shared {
                store,
                limits: RequestLimits::default(),
                stream: StreamSettings::default(),
                authorisation: None,
                observer: None,
                shutdown: Arc::new(Shutdown::new()),
            }),
        }
    }

    /// The routes with `limits` in place of the limits they had.
    #[must_use]
    pub fn with_limits(self, limits: RequestLimits) -> Self {
        self.changed(|shared| shared.limits = limits)
    }

    /// The routes with `settings` in place of the stream settings they
    /// had. The stream route reads the heartbeat interval and the maximum
    /// duration of a connection, and the write timeout, which
    /// [`Server::write_timeout_listener`] applies to the connection's
    /// writes.
    #[must_use]
    pub fn with_stream_settings(self, settings: StreamSettings) -> Self {
        self.changed(|shared| shared.stream = settings)
    }

    /// The routes authorised by the four resolvers, in place of any given
    /// before: every route but `GET /v1/health` resolves the caller with
    /// `caller` (401 `unauthenticated` when it fails); the reads are
    /// limited to the scope `read_scope` resolves, narrowed by the
    /// request's filters and passed through its filter/map; an append's
    /// owner, namespace and origin are set from the grant `write_scope`
    /// resolves and the origin `origin` resolves; a batch is refused. A
    /// refusal is 403 `forbidden`, and an event outside the read scope is
    /// answered as one that does not exist. Go: `authorise.Client`, and
    /// `sse.Config`'s `Subscriber` and `ReadScope`.
    #[must_use]
    pub fn with_authorisation<I, R, W, O>(
        self,
        caller: I,
        read_scope: R,
        write_scope: W,
        origin: O,
    ) -> Self
    where
        I: CallerResolver + 'static,
        R: ReadScopeResolver<I::Caller> + 'static,
        R::FilterMap: 'static,
        W: WriteScopeResolver<I::Caller> + 'static,
        O: OriginResolver<I::Caller> + 'static,
    {
        let authorisation: Arc<dyn Authorisation> = Arc::new(Resolvers {
            caller,
            read_scope,
            write_scope,
            origin,
        });
        self.changed(|shared| shared.authorisation = Some(authorisation))
    }

    /// The routes with `observer` in place of any given before: the stream
    /// route calls it, on the task that serves the connection, for each
    /// connection that reached its 200, with the request's head. It should
    /// return at once. Go: `sse.Config.Observe`.
    #[must_use]
    pub fn with_observer<F>(self, observer: F) -> Self
    where
        F: Fn(&Parts, Observation) + Send + Sync + 'static,
    {
        let observer: Arc<Observer> = Arc::new(observer);
        self.changed(|shared| shared.observer = Some(observer))
    }

    /// A server whose shared state is this one's with `change` made.
    fn changed(self, change: impl FnOnce(&mut Shared<S>)) -> Self {
        let mut shared = Shared {
            store: Arc::clone(&self.shared.store),
            limits: self.shared.limits,
            stream: self.shared.stream.clone(),
            authorisation: self.shared.authorisation.clone(),
            observer: self.shared.observer.clone(),
            shutdown: Arc::new(Shutdown::new()),
        };
        change(&mut shared);
        Self {
            shared: Arc::new(shared),
        }
    }

    /// The limits the routes apply.
    #[must_use]
    pub fn limits(&self) -> RequestLimits {
        self.shared.limits
    }

    /// The stream settings the stream route applies.
    #[must_use]
    pub fn stream_settings(&self) -> &StreamSettings {
        &self.shared.stream
    }

    /// Ends every live stream (`GET /v1/events/stream`) and every wait
    /// (`GET /v1/events/wait/{seq}`) of the routes, at once and at each
    /// later request. A stream's connection is closed with no final frame,
    /// whatever its keep-alive, so that its client reconnects from the last
    /// `id` it received (`PROTOCOL.md` section 7), and its store stream is
    /// dropped; a stream whose store has not opened its live query yet
    /// is sent its 200 and closed before any frame. A stream or wait is
    /// still refused as before when its caller or its request is refused. The observer is told
    /// [`CloseReason::RequestCancelled`], as Go's handler reports a request
    /// the server cancelled. A wait is answered 408 `wait_timeout`, as its
    /// time limit would answer it. Appends, reads and historical queries
    /// are not changed.
    ///
    /// Call it as the server stops accepting connections, for example in
    /// the future given to `axum::serve(...).with_graceful_shutdown`, and
    /// before the store is closed: a stream the store's close reaches
    /// sends `gotoes.error` `store_closed`, after which its client does
    /// not reconnect. The server and its clones share it, so it may be
    /// called on a clone kept beside the router; a server made by a `with_`
    /// method has its own. A second call does nothing more.
    ///
    /// [`CloseReason::RequestCancelled`]: crate::CloseReason::RequestCancelled
    pub fn end_streams_and_waits(&self) {
        self.shared.shutdown.end();
    }
}

impl<S: EventStore + HealthReporter + 'static> Server<S> {
    /// The router: the seven routes, and `not_found` for any other path or
    /// method, `HEAD` included. The store must report its health, which
    /// `GET /v1/health` answers with.
    pub fn into_router(self) -> Router {
        Router::new()
            .route("/v1/events", post(append::<S>))
            .route("/v1/events/batch", post(append_batch::<S>))
            .route("/v1/events/query", post(query::<S>))
            .route("/v1/events/stream", get(stream::<S>).head(not_found))
            .route("/v1/events/{seq}", get(event::<S>).head(not_found))
            .route("/v1/events/wait/{seq}", get(wait::<S>).head(not_found))
            .route("/v1/health", get(health::<S>).head(not_found))
            .fallback(not_found)
            .method_not_allowed_fallback(not_found)
            .with_state(self.shared)
    }

    /// `listener`, whose connections fail a write or flush that has not
    /// completed within the stream settings' write timeout, so that a
    /// client that stops reading is disconnected and its stream's store
    /// stream dropped. Serve the router with it:
    /// `axum::serve(server.write_timeout_listener(listener), server.into_router())`.
    /// Go: `sse.Config.WriteTimeout`.
    #[must_use]
    pub fn write_timeout_listener<L: Listener>(&self, listener: L) -> WriteTimeoutListener<L> {
        WriteTimeoutListener::new(listener, self.shared.stream.write_timeout)
    }
}

impl<S> Clone for Server<S> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<S> fmt::Debug for Server<S> {
    /// Writes the limits, the stream settings, and whether authorisation
    /// and an observer are set; the store and the resolvers are not
    /// written.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Server")
            .field("limits", &self.shared.limits)
            .field("stream_settings", &self.shared.stream)
            .field("authorised", &self.shared.authorisation.is_some())
            .field("observed", &self.shared.observer.is_some())
            .finish_non_exhaustive()
    }
}
