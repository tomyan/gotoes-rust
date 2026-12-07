//! What the tests of the authorised routes share: resolvers for a quote
//! service whose carriers send their name as a bearer token, the router
//! of an authorised server, and requests that carry the token.

use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::body::Body;
use gotoes::{EventMetadata, EventStore, Filter, HealthReporter, Origin, Owners};
use gotoes_authorise::{
    Error, EventFilterMap, OriginResolver, ReadGrant, ReadScope, ReadScopeResolver, WriteGrant,
    WriteIntent, WriteScopeResolver,
};
use http::request::Parts;
use http::{Method, Request};
use serde_json::value::RawValue;

use super::support_tests::{Answer, send_request};
use crate::{CallerResolver, Server};

/// A request with no carrier, or with one that is not a bearer token.
#[derive(Debug)]
pub(super) struct NoCarrier;

impl fmt::Display for NoCarrier {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("no carrier in the Authorization header")
    }
}

impl std::error::Error for NoCarrier {}

/// The carrier named by the request's bearer token.
pub(super) struct Bearer;

impl CallerResolver for Bearer {
    type Caller = String;
    type Error = NoCarrier;

    async fn resolve_caller(&self, request: &Parts) -> Result<String, NoCarrier> {
        let header = request.headers.get(http::header::AUTHORIZATION);
        let token = header.and_then(|value| value.to_str().ok());
        match token.and_then(|token| token.strip_prefix("Bearer ")) {
            Some(carrier) if !carrier.is_empty() => Ok(carrier.to_owned()),
            _ => Err(NoCarrier),
        }
    }
}

/// A grant of the carrier's own events, counting each resolution in a
/// count its clones share.
#[derive(Clone, Default)]
pub(super) struct OwnEvents {
    pub(super) resolved: Arc<AtomicUsize>,
}

impl OwnEvents {
    pub(super) fn resolutions(&self) -> usize {
        self.resolved.load(Ordering::SeqCst)
    }
}

impl ReadScopeResolver<String> for OwnEvents {
    type FilterMap = gotoes_authorise::NoFilterMap;
    type Error = Error;

    async fn resolve_read_scope(&self, carrier: &String) -> Result<ReadScope, Error> {
        self.resolved.fetch_add(1, Ordering::SeqCst);
        Ok(ReadScope::new(own(carrier)?))
    }
}

/// The grant of `carrier`'s own events.
pub(super) fn own(carrier: &str) -> Result<ReadGrant, gotoes_authorise::ReadFilterError> {
    let owners = Owners::Only(vec![carrier.to_owned()]);
    ReadGrant::try_from(vec![Filter::default().with_owners(owners)])
}

/// A grant of `filters`, refused as Go refuses it when they are not a
/// valid grant.
pub(super) struct Granting(pub(super) Vec<Filter>);

impl ReadScopeResolver<String> for Granting {
    type FilterMap = gotoes_authorise::NoFilterMap;
    type Error = Error;

    async fn resolve_read_scope(&self, _: &String) -> Result<ReadScope, Error> {
        Ok(ReadScope::new(ReadGrant::try_from(self.0.clone())?))
    }
}

/// A read-scope resolver that refuses every carrier with its text.
pub(super) struct Refusing(pub(super) &'static str);

impl ReadScopeResolver<String> for Refusing {
    type FilterMap = gotoes_authorise::NoFilterMap;
    type Error = Denied;

    async fn resolve_read_scope(&self, _: &String) -> Result<ReadScope, Denied> {
        Err(Denied(self.0))
    }
}

/// A resolver's refusal, as an application's resolver gives one.
#[derive(Debug)]
pub(super) struct Denied(pub(super) &'static str);

impl fmt::Display for Denied {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.0)
    }
}

impl std::error::Error for Denied {}

/// A filter/map that leaves out the event at `drop`, fails at `fail`, and
/// otherwise delivers the carrier as `redacted`.
#[derive(Clone, Copy, Default)]
pub(super) struct Redacting {
    pub(super) drop: Option<i64>,
    pub(super) fail: Option<i64>,
}

/// The data a [`Redacting`] filter/map delivers.
pub(super) const REDACTED: &str = r#"{"carrier":"redacted"}"#;

impl EventFilterMap<String> for Redacting {
    type Error = Denied;

    async fn filter_map(
        &self,
        _: &String,
        metadata: &EventMetadata,
        _: Box<RawValue>,
    ) -> Result<Option<Box<RawValue>>, Denied> {
        let seq = Some(metadata.seq.get());
        if seq == self.drop {
            return Ok(None);
        }
        if seq == self.fail {
            return Err(Denied("the quote cannot be shown"));
        }
        Ok(Some(
            RawValue::from_string(REDACTED.to_owned()).expect("JSON"),
        ))
    }
}

/// The carrier's own events through `M`, counting each resolution.
pub(super) struct OwnMapped<M> {
    pub(super) filter_map: M,
    pub(super) resolved: Arc<AtomicUsize>,
}

impl<M: EventFilterMap<String> + Clone + 'static> ReadScopeResolver<String> for OwnMapped<M> {
    type FilterMap = M;
    type Error = Error;

    async fn resolve_read_scope(&self, carrier: &String) -> Result<ReadScope<M>, Error> {
        self.resolved.fetch_add(1, Ordering::SeqCst);
        Ok(ReadScope::new(own(carrier)?).with_filter_map(self.filter_map.clone()))
    }
}

/// The write scope of the carrier itself, with no namespace.
pub(super) struct OwnScope;

impl WriteScopeResolver<String> for OwnScope {
    type Error = gotoes_authorise::EmptyScope;

    async fn resolve_write_scope(
        &self,
        carrier: &String,
        _: WriteIntent,
    ) -> Result<WriteGrant, gotoes_authorise::EmptyScope> {
        WriteGrant::new(carrier.clone())
    }
}

/// The carrier as the origin's actor, through the quote feed.
pub(super) struct FeedOrigin;

impl OriginResolver<String> for FeedOrigin {
    type Error = Infallible;

    async fn resolve_origin(&self, carrier: &String) -> Result<Origin, Infallible> {
        Ok(Origin::new(format!("carrier:{carrier}")).with_agent("quote-feed"))
    }
}

/// The router over `store` authorised by [`Bearer`], `read_scope`,
/// `write_scope` and `origin`.
pub(super) fn authorised_router<S, R, W, O>(
    store: &Arc<S>,
    read_scope: R,
    write_scope: W,
    origin: O,
) -> Router
where
    S: EventStore + HealthReporter + 'static,
    R: ReadScopeResolver<String> + 'static,
    R::FilterMap: 'static,
    W: WriteScopeResolver<String> + 'static,
    O: OriginResolver<String> + 'static,
{
    Server::new(Arc::clone(store))
        .with_authorisation(Bearer, read_scope, write_scope, origin)
        .into_router()
}

/// The router over `store` with the carrier's own events, scope and
/// origin, and the read scope's resolver, to count its resolutions.
pub(super) fn own_router<S: EventStore + HealthReporter + 'static>(
    store: &Arc<S>,
) -> (Router, OwnEvents) {
    let read = OwnEvents::default();
    let router = authorised_router(store, read.clone(), OwnScope, FeedOrigin);
    (router, read)
}

/// Sends `body` to `path` with `method`, as `carrier` when given.
pub(super) async fn send_as(
    router: &Router,
    method: Method,
    path: &str,
    carrier: Option<&str>,
    body: impl Into<Body>,
) -> Answer {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    if let Some(carrier) = carrier {
        request = request.header("authorization", format!("Bearer {carrier}"));
    }
    send_request(router, request.body(body.into()).expect("a request")).await
}
