//! GoToES for Rust: the event model, filters, query options and sequence
//! reference markers so far. This
//! crate is a port of the Go module `github.com/gotoesdev/gotoes`;
//! `MAPPING.md` at the repository root lists each Go item and its form here.

mod event;
mod filter;
mod object_only;
mod query_options;
mod rfc3339;
mod seq_ref;

pub use event::{ErasureConfig, Event, EventMetadata, Origin};
pub use filter::{Filter, OWNER_WILDCARD, matches_filters};
pub use query_options::{QueryOptions, QueryOptionsError};
pub use seq_ref::{
    MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER, SeqRefError, SeqRefMarker, SeqRefMarkers,
    find_seq_ref_markers, patch_seq_ref_markers, random_seq_ref_marker,
};
