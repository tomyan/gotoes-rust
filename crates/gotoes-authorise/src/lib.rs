//! The authorised boundary of GoToES: what a caller may read and write. So
//! far it holds the read-filter rules: what a read grant must be
//! ([`ReadGrant`]), what a client may ask for ([`ClientFilters`]), and the
//! filters a query runs with when both are applied ([`ReadGrant::narrow`]).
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
//! use gotoes::Filter;
//! use gotoes_authorise::{ClientFilters, ReadGrant};
//!
//! let grant = ReadGrant::try_from(vec![Filter {
//!     owners: vec!["carrier:north".to_owned()],
//!     namespace: "quotes".to_owned(),
//!     ..Filter::default()
//! }])?;
//! let asked = ClientFilters::try_from(vec![Filter {
//!     schema_types: vec!["quote_received_v1".to_owned()],
//!     ..Filter::default()
//! }])?;
//! let effective = grant.narrow(&asked)?;
//! assert_eq!(effective.filters(), [Filter {
//!     owners: vec!["carrier:north".to_owned()],
//!     namespace: "quotes".to_owned(),
//!     schema_types: vec!["quote_received_v1".to_owned()],
//!     ..Filter::default()
//! }]);
//! # Ok::<(), gotoes_authorise::ReadFilterError>(())
//! ```

mod error;
mod read_filters;

pub use error::Error;
pub use read_filters::{ClientFilters, FilterSource, ReadFilterError, ReadGrant, Selector};
