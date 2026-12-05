//! The server of `PROTOCOL.md` version 1 over one store: the routes of
//! sections 4, 5, 6, 7 and 9 as an `axum` router.

use std::fmt;
use std::sync::Arc;

use axum::Router;
use axum::routing::{get, post};
use gotoes::{EventStore, HealthReporter};

use crate::routes::{Shared, append, append_batch, event, health, not_found, query, stream, wait};
use crate::{RequestLimits, StreamSettings};

/// The routes of `PROTOCOL.md` version 1 over one store: `POST /v1/events`
/// (section 4), `POST /v1/events/batch` (section 5),
/// `POST /v1/events/query` (section 6), the live stream
/// `GET /v1/events/stream` (section 7), and `GET /v1/events/{seq}`,
/// `GET /v1/events/wait/{seq}` and `GET /v1/health` (section 9). The
/// health route reports the store's [`HealthReporter::health`]. The
/// server has no authorisation: it stores the owner a request names and
/// an empty origin, and reads and streams every event a request selects.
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
    /// The routes over `store`, with [`RequestLimits::default`].
    #[must_use]
    pub fn new(store: Arc<S>) -> Self {
        Self {
            shared: Arc::new(Shared {
                store,
                limits: RequestLimits::default(),
                stream: StreamSettings::default(),
            }),
        }
    }

    /// The routes with `limits` in place of the limits they had.
    #[must_use]
    pub fn with_limits(self, limits: RequestLimits) -> Self {
        Self::sharing(Shared {
            store: Arc::clone(&self.shared.store),
            limits,
            stream: self.shared.stream.clone(),
        })
    }

    /// The routes with `settings` in place of the stream settings they
    /// had. The stream route reads the heartbeat interval and the maximum
    /// duration of a connection. It does not read the write timeout,
    /// which it does not enforce yet, or the query options: a stream's
    /// query is the request's.
    #[must_use]
    pub fn with_stream_settings(self, settings: StreamSettings) -> Self {
        Self::sharing(Shared {
            store: Arc::clone(&self.shared.store),
            limits: self.shared.limits,
            stream: settings,
        })
    }

    fn sharing(shared: Shared<S>) -> Self {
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
}

impl<S> Clone for Server<S> {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl<S> fmt::Debug for Server<S> {
    /// Writes the limits and the stream settings; the store is not written.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Server")
            .field("limits", &self.shared.limits)
            .field("stream_settings", &self.shared.stream)
            .finish_non_exhaustive()
    }
}
