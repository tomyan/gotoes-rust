//! GoToES HTTP server: the event store boundary. This crate is a port of
//! the Go package `sse` and of the server the wire protocol specifies;
//! `MAPPING.md` at the repository root lists each Go item and its form
//! here.
//!
//! It holds the routes of `PROTOCOL.md` version 1 for a single append, a
//! batch append, a historical query, the live stream of Server-Sent
//! Events, the read of one event by its sequence, the wait for a sequence
//! and the store's health ([`Server`]), the server's limits of section 11,
//! and the parts of `sse` that need no HTTP: the frames, the query options
//! a connection uses, the observation values and the settings.
//! Authorisation comes in a later slice.
//!
//! # Examples
//!
//! A stream of carriers' quotes, resumed after the last quote a client
//! received:
//!
//! ```
//! use gotoes::{Seq, Start};
//! use gotoes_server::{StreamSettings, event_frame, stream_options};
//!
//! let settings = StreamSettings::default();
//! let header = http::HeaderValue::from_static("41");
//! let options = stream_options(&settings.query_options, Some(&header))?;
//! assert_eq!(options.start, Start::AfterSeq(Seq::try_from(41)?));
//!
//! let frame = event_frame(Seq::try_from(42)?, "quote_received_v1", br#"{"carrier":"north"}"#);
//! assert!(frame.starts_with(b"id: 42\n"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod error;
mod frame;
mod limits;
mod non_zero_duration;
mod observability;
mod request_error;
mod resume;
mod routes;
mod server;
mod settings;
#[cfg(test)]
mod table_tests;

pub use error::Error;
pub use frame::{HEARTBEAT_FRAME, event_frame};
pub use limits::RequestLimits;
pub use non_zero_duration::{NonZeroDuration, ZeroDurationError};
pub use observability::{CloseReason, Observation, ObservationKind};
pub use request_error::StreamRequestError;
pub use resume::stream_options;
pub use server::Server;
pub use settings::StreamSettings;
