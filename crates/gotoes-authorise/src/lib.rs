//! The authorised boundary of GoToES: what a caller may read and write. So
//! far it holds the read-filter rules: what a read grant must be, what a
//! client may ask for, and the filters a query runs with when both are
//! applied. This crate is a port of the Go package
//! `github.com/gotoesdev/gotoes/authorise`; `MAPPING.md` at the repository
//! root lists each Go item and its form here.

mod error;
mod read_filters;

pub use error::ReadFilterError;
pub use read_filters::{
    MAX_FILTER_BRANCHES, MAX_SELECTOR_VALUES, intersect_read_filters, validate_client_filters,
    validate_read_grant,
};
