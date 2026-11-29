//! GoToES for Rust: the event model, filters, query options, store
//! health and the reserved-key rule so far. This
//! crate is a port of the Go module `github.com/gotoesdev/gotoes`;
//! `MAPPING.md` at the repository root lists each Go item and its form here.

mod event;
mod filter;
#[cfg(test)]
mod generated_tests;
mod health;
mod object_only;
mod query_options;
mod reserved_key;
mod rfc3339;

pub use event::{ErasureConfig, Event, EventMetadata, Origin};
pub use filter::{Filter, OWNER_WILDCARD, matches_filters};
pub use health::{
    Health, HealthCondition, HealthReason, HealthReporter, HealthState, UnknownHealthCondition,
    UnknownHealthState,
};
pub use query_options::{QueryOptions, QueryOptionsError};
pub use reserved_key::{ReservedKeyError, refuse_reserved_key};
