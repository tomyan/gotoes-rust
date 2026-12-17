//! The four resolvers of an authorised server behind one trait object, so
//! that `Server<S>` and the routes keep their types (`MAPPING.md`, area S,
//! "Authorisation, the observer and the write timeout (slice C3)"). Each
//! step is Go's `authorise.Client`'s (`authorise/client.go`), written by
//! the routes' rules: a caller not identified is 401, and a refusal of
//! the authorised path is 403 with Go's text. The read scope's filter/map
//! is here too, with its caller bound ([`FilterMap`]); the routes only
//! apply it.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use gotoes::{EncodedPayload, Event, EventParams, Filter};
use gotoes_authorise::{
    ClientFilters, EventFilterMap, OriginResolver, ReadScopeResolver, WriteIntent,
    WriteScopeResolver,
};
use gotoes_protocol::{ErrorBody, ErrorKind};
use http::request::Parts;

use crate::CallerResolver;

/// A future that borrows what made it.
type Borrowing<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A future that can be held across polls of the stream that awaits it.
pub(crate) type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// An error of an application's callback, kept as its source.
pub(crate) type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// A filter/map's answer for one event.
pub(crate) type Answer = BoxFuture<Result<Option<Event>, BoxError>>;

/// A read scope's filter/map, with the caller it was resolved for: what
/// [`Identified::read`] gives a read whose scope has one. The routes
/// apply it to each event they read (`routes::visible`).
pub(crate) trait FilterMap: Send + Sync {
    /// The event to deliver in place of `event`, with the metadata it was
    /// read with; or `None` to leave it out.
    fn apply(&self, event: Event) -> Answer;
}

/// Go's text for a caller that could not be identified
/// (`sse/handler.go:40`). The resolver's error is not written.
pub(crate) const UNAUTHENTICATED: &str = "subscriber authentication failed";

/// Go's refusal of a batch on the authorised boundary
/// (`authorise/client.go:134`).
pub(crate) const BATCH_REFUSED: &str = "authorise.Client does not support batch append; use AddEvent so write scope and origin are enforced";

/// The resolvers of an authorised server.
pub(crate) trait Authorisation: Send + Sync {
    /// The caller of the request whose head is `request`, or the 401 that
    /// answers it.
    fn identify(
        self: Arc<Self>,
        request: &Parts,
    ) -> Borrowing<'_, Result<Arc<dyn Identified>, ErrorBody>>;
}

/// An identified caller, who may read and append as its grants allow.
pub(crate) trait Identified: Send + Sync {
    /// The filters a read of `requested` runs with, and the filter/map its
    /// events pass through; or the 403 that refuses it.
    fn read(&self, requested: Vec<Filter>) -> Borrowing<'_, Result<ReadAccess, ErrorBody>>;

    /// `params` as the caller may append them: owner, origin and namespace
    /// set by the grant and the origin resolved; or the 403 that refuses
    /// the append.
    fn write(
        &self,
        params: EventParams<EncodedPayload>,
    ) -> Borrowing<'_, Result<EventParams<EncodedPayload>, ErrorBody>>;
}

/// What a read may see: the filters it runs with, and the filter/map its
/// events pass through when the scope has one.
#[derive(Clone)]
pub(crate) struct ReadAccess {
    pub(crate) filters: Vec<Filter>,
    pub(crate) filter_map: Option<Arc<dyn FilterMap>>,
}

impl ReadAccess {
    /// A read with no authorisation: the filters requested, no filter/map.
    pub(crate) fn open(filters: Vec<Filter>) -> Self {
        Self {
            filters,
            filter_map: None,
        }
    }
}

/// The four resolvers.
pub(crate) struct Resolvers<I, R, W, O> {
    pub(crate) caller: I,
    pub(crate) read_scope: R,
    pub(crate) write_scope: W,
    pub(crate) origin: O,
}

/// A caller the resolvers identified.
struct Caller<I: CallerResolver, R, W, O> {
    resolvers: Arc<Resolvers<I, R, W, O>>,
    caller: Arc<I::Caller>,
}

/// The 403 of a refusal on the authorised path.
pub(crate) fn forbidden(message: impl Into<String>) -> ErrorBody {
    ErrorBody::new(ErrorKind::Forbidden, message)
}

impl<I, R, W, O> Authorisation for Resolvers<I, R, W, O>
where
    I: CallerResolver + 'static,
    R: ReadScopeResolver<I::Caller> + 'static,
    R::FilterMap: 'static,
    W: WriteScopeResolver<I::Caller> + 'static,
    O: OriginResolver<I::Caller> + 'static,
{
    fn identify(
        self: Arc<Self>,
        request: &Parts,
    ) -> Borrowing<'_, Result<Arc<dyn Identified>, ErrorBody>> {
        Box::pin(async move {
            let caller = self
                .caller
                .resolve_caller(request)
                .await
                .map_err(|_| ErrorBody::new(ErrorKind::Unauthenticated, UNAUTHENTICATED))?;
            let identified: Arc<dyn Identified> = Arc::new(Caller {
                resolvers: self,
                caller: Arc::new(caller),
            });
            Ok(identified)
        })
    }
}

impl<I, R, W, O> Identified for Caller<I, R, W, O>
where
    I: CallerResolver + 'static,
    R: ReadScopeResolver<I::Caller> + 'static,
    R::FilterMap: 'static,
    W: WriteScopeResolver<I::Caller> + 'static,
    O: OriginResolver<I::Caller> + 'static,
{
    fn read(&self, requested: Vec<Filter>) -> Borrowing<'_, Result<ReadAccess, ErrorBody>> {
        Box::pin(async move {
            let refused = |error: &dyn std::fmt::Display| {
                forbidden(format!("read authorisation failed: {error}"))
            };
            let scope = self
                .resolvers
                .read_scope
                .resolve_read_scope(&*self.caller)
                .await
                .map_err(|error| refused(&error))?;
            let asked = ClientFilters::try_from(requested).map_err(|error| refused(&error))?;
            let effective = scope
                .grant
                .narrow(&asked)
                .map_err(|error| refused(&error))?;
            let filter_map = scope
                .filter_map
                .map(|filter_map| scoped(filter_map, Arc::clone(&self.caller)));
            Ok(ReadAccess {
                filters: effective.filters().to_vec(),
                filter_map,
            })
        })
    }

    fn write(
        &self,
        params: EventParams<EncodedPayload>,
    ) -> Borrowing<'_, Result<EventParams<EncodedPayload>, ErrorBody>> {
        Box::pin(async move {
            let mut intent = WriteIntent::new(&*params.aggregate_type, &*params.aggregate_id);
            if let Some(namespace) = &params.namespace {
                intent = intent.with_namespace(&**namespace);
            }
            let resolvers = &self.resolvers;
            let grant = resolvers
                .write_scope
                .resolve_write_scope(&*self.caller, intent)
                .await
                .map_err(|error| forbidden(format!("write authorisation failed: {error}")))?;
            let origin_refused = |error: &dyn std::fmt::Display| {
                forbidden(format!("origin resolution failed: {error}"))
            };
            let origin = resolvers
                .origin
                .resolve_origin(&*self.caller)
                .await
                .map_err(|error| origin_refused(&error))?;
            grant
                .stamp(params, origin)
                .map_err(|error| origin_refused(&error))
        })
    }
}

/// `filter_map` with the `caller` it was resolved for, as the routes
/// apply it to each event they read.
pub(crate) fn scoped<M, C>(filter_map: M, caller: Arc<C>) -> Arc<dyn FilterMap>
where
    M: EventFilterMap<C> + 'static,
    C: Send + Sync + 'static,
{
    Arc::new(Scoped {
        filter_map: Arc::new(filter_map),
        caller,
    })
}

/// A scope's filter/map with the caller it was resolved for.
struct Scoped<M, C> {
    filter_map: Arc<M>,
    caller: Arc<C>,
}

impl<M, C> FilterMap for Scoped<M, C>
where
    M: EventFilterMap<C> + 'static,
    C: Send + Sync + 'static,
{
    fn apply(&self, event: Event) -> Answer {
        let filter_map = Arc::clone(&self.filter_map);
        let caller = Arc::clone(&self.caller);
        Box::pin(async move {
            let Event { metadata, data } = event;
            let mapped = filter_map
                .filter_map(&*caller, &metadata, data)
                .await
                .map_err(|error| -> BoxError { Box::new(error) })?;
            Ok(mapped.map(|data| Event { metadata, data }))
        })
    }
}
