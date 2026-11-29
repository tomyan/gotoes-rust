//! GoToES HTTP server: the event store boundary. This crate is a port of the Go package `sse` and of the server the wire protocol specifies; `MAPPING.md` at the repository root lists each Go item and its form here.
//!
//! So far it holds only the parts of `sse` that need no HTTP: the frames,
//! the query options a connection uses, the observation values, and the
//! settings that can be checked without a store. The handler and the rest
//! of the server come in later slices.

mod frame;
mod observability;
mod resume;
mod settings;
#[cfg(test)]
mod table_tests;

pub use frame::{event_frame, heartbeat_frame};
pub use observability::{CloseReason, Observation, ObservationType};
pub use resume::{RequestRefusal, resume_after, stream_options};
pub use settings::{
    DEFAULT_MAX_CONNECTION_DURATION, DEFAULT_WRITE_TIMEOUT, StreamSettings, StreamSettingsError,
};
