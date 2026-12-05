//! The resolvers an application supplies: what a subscriber may read
//! ([`ReadScopeResolver`]), what an append may write
//! ([`WriteScopeResolver`]) and who made it ([`OriginResolver`]). Go:
//! `authorise/read_scope.go` and `authorise/write_scope.go`.
//!
//! Each method returns a future that is `Send`; an implementation writes
//! it as `async fn`. Dropping the future cancels the call, where Go
//! passes a context. A closure becomes a resolver through
//! [`read_scope_fn`], [`write_scope_fn`] or [`origin_fn`], as Go's
//! `...Func` types adapt a function.

mod adapters;

#[cfg(test)]
mod tests;

use std::future::Future;

use gotoes::Origin;

use crate::{EventFilterMap, ReadScope, WriteGrant, WriteIntent};
pub use adapters::{OriginFn, ReadScopeFn, WriteScopeFn, origin_fn, read_scope_fn, write_scope_fn};

/// Resolves the scope a subscriber may read: a validated grant, and an
/// optional filter/map applied to each event the grant selects.
///
/// `C` is the authenticated context the application gives the client.
///
/// # Examples
///
/// A carrier may read the quotes of its own scope:
///
/// ```
/// use gotoes::{Filter, Owners};
/// use gotoes_authorise::{Error, ReadGrant, ReadScope, ReadScopeResolver};
///
/// struct CarrierQuotes;
///
/// impl ReadScopeResolver<String> for CarrierQuotes {
///     type FilterMap = gotoes_authorise::NoFilterMap;
///     type Error = Error;
///
///     async fn resolve_read_scope(&self, carrier: &String) -> Result<ReadScope, Error> {
///         let owners = Owners::Only(vec![carrier.clone()]);
///         let grant = ReadGrant::try_from(vec![
///             Filter::default().with_owners(owners).with_namespace("quotes"),
///         ])?;
///         Ok(ReadScope::new(grant))
///     }
/// }
/// ```
pub trait ReadScopeResolver<C: ?Sized + Sync>: Send + Sync {
    /// The filter/map of the scopes this resolver gives;
    /// [`NoFilterMap`](crate::NoFilterMap) when they have none.
    type FilterMap: EventFilterMap<C>;

    /// Why a scope could not be resolved.
    type Error: std::error::Error + Send + Sync + 'static;

    /// The scope `subscriber` may read.
    fn resolve_read_scope(
        &self,
        subscriber: &C,
    ) -> impl Future<Output = Result<ReadScope<Self::FilterMap>, Self::Error>> + Send;
}

/// Resolves the scope, and optionally the namespace, an append is stored
/// under, from the authenticated actor and the routing fields the caller
/// asked for.
///
/// # Examples
///
/// Each carrier writes quotes in its own scope, in the namespace `quotes`:
///
/// ```
/// use gotoes_authorise::{Error, WriteGrant, WriteIntent, WriteScopeResolver};
///
/// struct CarrierScope;
///
/// impl WriteScopeResolver<String> for CarrierScope {
///     type Error = Error;
///
///     async fn resolve_write_scope(
///         &self,
///         carrier: &String,
///         _intent: WriteIntent,
///     ) -> Result<WriteGrant, Error> {
///         Ok(WriteGrant::new(carrier.clone())?.with_namespace("quotes"))
///     }
/// }
/// ```
pub trait WriteScopeResolver<C: ?Sized + Sync>: Send + Sync {
    /// Why a scope could not be resolved.
    type Error: std::error::Error + Send + Sync + 'static;

    /// The grant for an append by `actor` asking for `intent`.
    fn resolve_write_scope(
        &self,
        actor: &C,
        intent: WriteIntent,
    ) -> impl Future<Output = Result<WriteGrant, Self::Error>> + Send;
}

/// Resolves the origin stamped on an append: who made it, and through
/// what. The boundary refuses an origin whose actor is empty.
///
/// # Examples
///
/// A carrier's appends come through its quote feed:
///
/// ```
/// use std::convert::Infallible;
///
/// use gotoes::Origin;
/// use gotoes_authorise::OriginResolver;
///
/// struct QuoteFeed;
///
/// impl OriginResolver<String> for QuoteFeed {
///     type Error = Infallible;
///
///     async fn resolve_origin(&self, carrier: &String) -> Result<Origin, Infallible> {
///         Ok(Origin::new(carrier.clone()).with_agent("quote-feed"))
///     }
/// }
/// ```
pub trait OriginResolver<C: ?Sized + Sync>: Send + Sync {
    /// Why an origin could not be resolved.
    type Error: std::error::Error + Send + Sync + 'static;

    /// The origin of an append by `actor`.
    fn resolve_origin(&self, actor: &C)
    -> impl Future<Output = Result<Origin, Self::Error>> + Send;
}
