//! The server of `PROTOCOL.md` version 1 over one store: the routes of
//! sections 4, 5 and 6 as an `axum` router.

use std::fmt;
use std::sync::Arc;

use axum::Router;
use axum::routing::post;
use gotoes::EventStore;

use crate::RequestLimits;
use crate::routes::{append, append_batch, not_found, query};

/// The routes of `PROTOCOL.md` version 1 over one store: `POST /v1/events`
/// (section 4), `POST /v1/events/batch` (section 5) and
/// `POST /v1/events/query` (section 6). The server has no authorisation:
/// it stores the owner a request names and an empty origin.
///
/// # Examples
///
/// The router of a store, which an application serves with `axum::serve`:
///
/// ```
/// use std::num::NonZeroUsize;
/// use std::sync::Arc;
///
/// use gotoes::EventStore;
/// use gotoes_server::{RequestLimits, Server};
///
/// fn quote_router<S: EventStore + 'static>(store: Arc<S>) -> axum::Router {
///     let limits = RequestLimits::default()
///         .with_max_batch_events(NonZeroUsize::new(100).expect("not zero"));
///     Server::new(store).with_limits(limits).into_router()
/// }
/// ```
pub struct Server<S> {
    shared: Arc<Shared<S>>,
}

/// What every route reads. Phase C adds the authorisation resolvers here,
/// so no route's signature changes.
pub(crate) struct Shared<S> {
    pub(crate) store: Arc<S>,
    pub(crate) limits: RequestLimits,
}

impl<S: EventStore + 'static> Server<S> {
    /// The routes over `store`, with [`RequestLimits::default`].
    #[must_use]
    pub fn new(store: Arc<S>) -> Self {
        Self {
            shared: Arc::new(Shared {
                store,
                limits: RequestLimits::default(),
            }),
        }
    }

    /// The routes with `limits` in place of the limits they had.
    #[must_use]
    pub fn with_limits(self, limits: RequestLimits) -> Self {
        Self {
            shared: Arc::new(Shared {
                store: Arc::clone(&self.shared.store),
                limits,
            }),
        }
    }

    /// The limits the routes apply.
    #[must_use]
    pub fn limits(&self) -> RequestLimits {
        self.shared.limits
    }

    /// The router: the three routes, and `not_found` for any other path or
    /// method.
    pub fn into_router(self) -> Router {
        Router::new()
            .route("/v1/events", post(append::<S>))
            .route("/v1/events/batch", post(append_batch::<S>))
            .route("/v1/events/query", post(query::<S>))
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
    /// Writes the limits; the store is not written.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Server")
            .field("limits", &self.shared.limits)
            .finish_non_exhaustive()
    }
}
