//! Closures as the hooks an application supplies: Go's
//! `ReadScopeResolverFunc`, `WriteScopeResolverFunc`, `OriginResolverFunc`
//! and `EventFilterMapFunc`.
//!
//! Each function's bound gives the closure the shape of its arguments, so
//! a closure names at most its context's type, where nothing else fixes
//! it. The closure's future cannot borrow the arguments: the closure clones
//! what its future needs, or reads it before making the future.

use std::fmt;
use std::future::Future;

use gotoes::{EventMetadata, Origin};
use serde_json::value::RawValue;

use crate::{
    EventFilterMap, OriginResolver, ReadScope, ReadScopeResolver, WriteGrant, WriteIntent,
    WriteScopeResolver,
};

/// A closure as a [`ReadScopeResolver`]; made by [`read_scope_fn`].
#[derive(Clone, Copy)]
pub struct ReadScopeFn<F>(F);

/// A closure as a [`WriteScopeResolver`]; made by [`write_scope_fn`].
#[derive(Clone, Copy)]
pub struct WriteScopeFn<F>(F);

/// A closure as an [`OriginResolver`]; made by [`origin_fn`].
#[derive(Clone, Copy)]
pub struct OriginFn<F>(F);

/// The closure `f` as a [`ReadScopeResolver`].
///
/// # Examples
///
/// ```
/// use gotoes::{Filter, Owners};
/// use gotoes_authorise::{Error, ReadGrant, ReadScope, ReadScopeResolver, read_scope_fn};
///
/// fn takes(resolver: impl ReadScopeResolver<String>) {}
///
/// takes(read_scope_fn(|carrier: &String| {
///     let owners = Owners::Only(vec![carrier.clone()]);
///     let scope: Result<ReadScope, Error> = ReadGrant::try_from(vec![
///         Filter::default().with_owners(owners).with_namespace("quotes"),
///     ])
///     .map(ReadScope::new)
///     .map_err(Error::from);
///     std::future::ready(scope)
/// }));
/// ```
pub fn read_scope_fn<C, F, Fut, M, E>(f: F) -> ReadScopeFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C) -> Fut + Send + Sync,
    Fut: Future<Output = Result<ReadScope<M>, E>> + Send,
    M: EventFilterMap<C>,
    E: std::error::Error + Send + Sync + 'static,
{
    ReadScopeFn(f)
}

/// The closure `f` as a [`WriteScopeResolver`].
///
/// # Examples
///
/// ```
/// use gotoes_authorise::{WriteGrant, WriteScopeResolver, write_scope_fn};
///
/// fn takes(resolver: impl WriteScopeResolver<String>) {}
///
/// takes(write_scope_fn(|carrier: &String, _intent| {
///     let grant = WriteGrant::new(carrier.clone()).map(|grant| grant.with_namespace("quotes"));
///     std::future::ready(grant)
/// }));
/// ```
pub fn write_scope_fn<C, F, Fut, E>(f: F) -> WriteScopeFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C, WriteIntent) -> Fut + Send + Sync,
    Fut: Future<Output = Result<WriteGrant, E>> + Send,
    E: std::error::Error + Send + Sync + 'static,
{
    WriteScopeFn(f)
}

/// The closure `f` as an [`OriginResolver`].
///
/// # Examples
///
/// ```
/// use std::convert::Infallible;
///
/// use gotoes::Origin;
/// use gotoes_authorise::{OriginResolver, origin_fn};
///
/// fn takes(resolver: impl OriginResolver<String>) {}
///
/// takes(origin_fn(|carrier: &String| {
///     let origin = Origin::new(carrier.clone()).with_agent("quote-feed");
///     std::future::ready(Ok::<_, Infallible>(origin))
/// }));
/// ```
pub fn origin_fn<C, F, Fut, E>(f: F) -> OriginFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C) -> Fut + Send + Sync,
    Fut: Future<Output = Result<Origin, E>> + Send,
    E: std::error::Error + Send + Sync + 'static,
{
    OriginFn(f)
}

impl<C, F, Fut, M, E> ReadScopeResolver<C> for ReadScopeFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C) -> Fut + Send + Sync,
    Fut: Future<Output = Result<ReadScope<M>, E>> + Send,
    M: EventFilterMap<C>,
    E: std::error::Error + Send + Sync + 'static,
{
    type FilterMap = M;
    type Error = E;

    fn resolve_read_scope(
        &self,
        subscriber: &C,
    ) -> impl Future<Output = Result<ReadScope<M>, E>> + Send {
        (self.0)(subscriber)
    }
}

impl<C, F, Fut, E> WriteScopeResolver<C> for WriteScopeFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C, WriteIntent) -> Fut + Send + Sync,
    Fut: Future<Output = Result<WriteGrant, E>> + Send,
    E: std::error::Error + Send + Sync + 'static,
{
    type Error = E;

    fn resolve_write_scope(
        &self,
        actor: &C,
        intent: WriteIntent,
    ) -> impl Future<Output = Result<WriteGrant, E>> + Send {
        (self.0)(actor, intent)
    }
}

impl<C, F, Fut, E> OriginResolver<C> for OriginFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C) -> Fut + Send + Sync,
    Fut: Future<Output = Result<Origin, E>> + Send,
    E: std::error::Error + Send + Sync + 'static,
{
    type Error = E;

    fn resolve_origin(&self, actor: &C) -> impl Future<Output = Result<Origin, E>> + Send {
        (self.0)(actor)
    }
}

/// A closure as an [`EventFilterMap`]; made by [`filter_map_fn`].
#[derive(Clone, Copy)]
pub struct FilterMapFn<F>(F);

/// The closure `f` as an [`EventFilterMap`]. Its bound gives the closure
/// its argument types. The closure's future cannot borrow the arguments:
/// the closure reads what it needs before making the future.
///
/// # Examples
///
/// A carrier reads only its own quotes; each quote of another carrier is
/// left out:
///
/// ```
/// use std::convert::Infallible;
///
/// use gotoes_authorise::{EventFilterMap, filter_map_fn};
///
/// fn takes(filter_map: impl EventFilterMap<String>) {}
///
/// takes(filter_map_fn(|carrier: &String, metadata, data| {
///     let own = metadata.owner == *carrier;
///     std::future::ready(Ok::<_, Infallible>(own.then_some(data)))
/// }));
/// ```
pub fn filter_map_fn<C, F, Fut, E>(f: F) -> FilterMapFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C, &EventMetadata, Box<RawValue>) -> Fut + Send + Sync,
    Fut: Future<Output = Result<Option<Box<RawValue>>, E>> + Send,
    E: std::error::Error + Send + Sync + 'static,
{
    FilterMapFn(f)
}

impl<C, F, Fut, E> EventFilterMap<C> for FilterMapFn<F>
where
    C: ?Sized + Sync,
    F: Fn(&C, &EventMetadata, Box<RawValue>) -> Fut + Send + Sync,
    Fut: Future<Output = Result<Option<Box<RawValue>>, E>> + Send,
    E: std::error::Error + Send + Sync + 'static,
{
    type Error = E;

    fn filter_map(
        &self,
        subscriber: &C,
        metadata: &EventMetadata,
        data: Box<RawValue>,
    ) -> impl Future<Output = Result<Option<Box<RawValue>>, E>> + Send {
        (self.0)(subscriber, metadata, data)
    }
}

// Each `Debug` writes the type's name only: a closure has no `Debug`.

impl<F> fmt::Debug for ReadScopeFn<F> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("ReadScopeFn").finish_non_exhaustive()
    }
}

impl<F> fmt::Debug for WriteScopeFn<F> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("WriteScopeFn").finish_non_exhaustive()
    }
}

impl<F> fmt::Debug for OriginFn<F> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("OriginFn").finish_non_exhaustive()
    }
}

impl<F> fmt::Debug for FilterMapFn<F> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("FilterMapFn").finish_non_exhaustive()
    }
}
