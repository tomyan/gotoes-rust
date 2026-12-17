//! The authorised boundary of GoToES: what a caller may read and write. So
//! far it holds the read-filter rules: what a read grant must be
//! ([`ReadGrant`]), what a client may ask for ([`ClientFilters`]), and the
//! filters a query runs with when both are applied ([`ReadGrant::narrow`]);
//! and the hooks an application supplies: the scope a subscriber may read
//! ([`ReadScopeResolver`], [`ReadScope`]) with its optional filter/map
//! ([`EventFilterMap`]), and the scope ([`WriteScopeResolver`],
//! [`WriteGrant`]) and origin ([`OriginResolver`]) of an append. The client
//! that applies them to a store is a later slice.
//! This crate is a port of the Go package
//! `github.com/gotoesdev/gotoes/authorise`; `MAPPING.md` at the repository
//! root lists each Go item and its form here.
//!
//! # Examples
//!
//! A carrier may read its own delivery quotes, and asks for the quotes it
//! has received:
//!
//! ```
//! use gotoes::{Filter, Owners};
//! use gotoes_authorise::{ClientFilters, ReadGrant};
//!
//! let north = Owners::Only(vec!["carrier:north".to_owned()]);
//! let grant = ReadGrant::try_from(vec![
//!     Filter::default().with_owners(north.clone()).with_namespace("quotes"),
//! ])?;
//! let asked = ClientFilters::try_from(vec![
//!     Filter::default().with_schema_types(["quote_received_v1"]),
//! ])?;
//! let effective = grant.narrow(&asked)?;
//! assert_eq!(effective.filters(), [Filter::default()
//!     .with_owners(north)
//!     .with_namespace("quotes")
//!     .with_schema_types(["quote_received_v1"])]);
//! # Ok::<(), gotoes_authorise::ReadFilterError>(())
//! ```

mod adapters;
mod error;
mod filter_map;
mod read_filters;
mod read_scope;
mod resolvers;
#[cfg(test)]
mod support_tests;
mod write_scope;

pub use error::Error;
pub use filter_map::{
    EventFilterMap, FilterMapError, FilterMapFn, NoFilterMap, filter_map_event, filter_map_fn,
};
pub use read_filters::{ClientFilters, FilterSource, ReadFilterError, ReadGrant, Selector};
pub use read_scope::ReadScope;
pub use resolvers::{
    OriginFn, OriginResolver, ReadScopeFn, ReadScopeResolver, WriteScopeFn, WriteScopeResolver,
    origin_fn, read_scope_fn, write_scope_fn,
};
pub use write_scope::{EmptyOriginActor, EmptyScope, WriteGrant, WriteIntent};
