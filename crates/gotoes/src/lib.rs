//! GoToES for Rust: the event model, filters, query options and the store
//! traits. This crate is a port of the Go module `github.com/gotoesdev/gotoes`;
//! `MAPPING.md` at the repository root lists each Go item and its form here.

mod event;

pub use event::{ErasureConfig, Event, EventMetadata, Origin};
