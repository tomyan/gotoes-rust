//! GoToES for Rust: the event model, filters, query options and idempotency
//! classification so far. This
//! crate is a port of the Go module `github.com/gotoesdev/gotoes`;
//! `MAPPING.md` at the repository root lists each Go item and its form here.

mod event;
mod filter;
mod idempotency;
mod object_only;
mod query_options;
mod rfc3339;

pub use event::{ErasureConfig, Event, EventMetadata, Origin};
pub use filter::{Filter, OWNER_WILDCARD, matches_filters};
pub use idempotency::{IdempotencyConflictReason, equal_json, idempotency_conflict_reason};
pub use query_options::{QueryOptions, QueryOptionsError};
