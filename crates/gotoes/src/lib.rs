//! GoToES for Rust: the event model, sequences, filters, query options,
//! idempotency classification, sequence reference markers, store health,
//! the reserved-key rule, the errors, the store and stream traits, and the
//! clock. This crate is a port of the Go module `github.com/gotoesdev/gotoes`; `MAPPING.md` at the repository
//! root lists each Go item and its form here.
//!
//! # Examples
//!
//! An event recording a carrier's quote, decoded from the JSON a store
//! holds, and the query that reads the quotes stored after it:
//!
//! ```
//! use gotoes::{Event, QueryOptions, Seq, Start};
//!
//! let stored = r#"{
//!     "metadata": {
//!         "seq": 7,
//!         "id": "quote-event-7",
//!         "owner": "team:demo",
//!         "created": "2026-12-03T09:30:00Z",
//!         "schema_type": "quote_received_v1",
//!         "aggregate_type": "delivery",
//!         "aggregate_id": "delivery-1",
//!         "namespace": "quotes",
//!         "origin": {"actor": "carrier:acme"}
//!     },
//!     "data": {"carrier": "acme", "price": "12.50"}
//! }"#;
//! let event: Event = serde_json::from_str(stored)?;
//! assert_eq!(event.metadata.seq, Seq::try_from(7)?);
//!
//! let after_it = QueryOptions::default().with_start(Start::AfterSeq(event.metadata.seq));
//! assert_eq!(after_it.start, Start::AfterSeq(Seq::try_from(7)?));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod backoff;
mod batch;
mod clock;
mod encoded_payload;
mod erase_scope;
mod error;
mod event;
mod filter;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod generated_tests;
mod go_quote;
mod health;
mod idempotency;
mod non_empty;
mod object_only;
mod payload;
mod prepare;
mod query_options;
mod query_start;
mod registry;
mod reserved_key;
mod rfc3339;
mod seq;
mod seq_ref;
mod start_window;
mod store;
mod stream_state;

pub use backoff::{BackoffError, BackoffOptions, ErrorBackoff, ZeroBackoff};
pub use batch::EventBatch;
pub use clock::{Clock, SystemClock};
pub use encoded_payload::EncodedPayload;
pub use erase_scope::{EraseScope, EraseScopeError};
pub use error::{
    Error, EventAlreadyExists, EventEvicted, EventNotFound, IdempotencyConflict, NotSupported,
    ReplicaBehind, SequenceNotCommitted, StoreError, StoreErrorDetail, StoreErrorKind,
};
pub use event::{ErasureConfig, Event, EventMetadata, Origin};
pub use filter::{Filter, Owners, matches_filters};
pub use health::{
    Health, HealthCondition, HealthReason, HealthReporter, HealthState, ParseHealthError,
};
pub use idempotency::{
    EventContent, IdempotencyConflictReason, ParseConflictReasonError, equal_json,
    idempotency_conflict_reason,
};
pub use payload::{EventSeqRef, Payload};
pub use prepare::{BatchContext, EventKey, EventParams, PrepareCause, PrepareError, PreparedEvent};
pub use query_options::{Delivery, HistoricalRead, QueryOptions, Start};
pub use query_start::QueryStart;
pub use registry::{DecodeError, Decoded, RegisterError, Registry};
pub use reserved_key::{ReservedKeyError, check_reserved_key};
pub use seq::{ParseSeqError, Seq, SeqOutOfRange};
pub use seq_ref::{
    DrawMarkerError, MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, RandomSourceError, SeqRefError,
    SeqRefMarker, SeqRefMarkers, find_seq_ref_markers, patch_seq_ref_markers,
    random_seq_ref_marker, seq_refs_as_written,
};
pub use start_window::{StartWindow, WindowEnd};
pub use store::{
    ConsistentSnapshotStore, EraserStore, EventStore, SnapshotError, expired_erasure, query_rules,
};
pub use stream_state::{StreamEvent, StreamPosition, StreamState};
/// The monotonic time a [`Clock`] returns: `std::time::Instant` on native
/// targets, and `web-time`'s instant, read from JavaScript's
/// `performance.now()`, on wasm32-unknown-unknown (founder decision 95).
pub use web_time::Instant;
