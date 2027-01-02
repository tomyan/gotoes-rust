//! GoToES HTTP server: the event store boundary. This crate is a port of
//! the Go package `sse` and of the server the wire protocol specifies;
//! `MAPPING.md` at the repository root lists each Go item and its form
//! here.
//!
//! It holds the routes of `PROTOCOL.md` version 1 for a single append, a
//! batch append, a historical query, the live stream of Server-Sent
//! Events, the read of one event by its sequence, the wait for a sequence
//! and the store's health ([`Server`]), the server's limits of section 11,
//! and the parts of `sse` that need no HTTP: the frames, the observation
//! values and the settings.
//! With [`Server::with_authorisation`] every route but health is
//! authorised by the four resolvers an application supplies.
//!
//! The server is generic over its store: it serves the memory store
//! (`gotoes-memorystore`), the PostgreSQL store (`gotoes-postgres`) and the
//! `SQLite` store on a file (`gotoes-sqlite`) alike, and the health route
//! serves each store's own health. A `SQLite` file is served by one server
//! process: several processes sharing one file are not supported, and
//! nothing detects a second (`PLAN.md` decision 105).
//!
//! # Examples
//!
//! A carrier's quote as a frame of the live stream, whose heartbeat is
//! the default:
//!
//! ```
//! use gotoes::Seq;
//! use gotoes_server::{StreamSettings, event_frame};
//!
//! let settings = StreamSettings::default();
//! assert_eq!(settings.heartbeat, StreamSettings::DEFAULT_HEARTBEAT);
//!
//! let frame = event_frame(Seq::try_from(42)?, "quote_received_v1", br#"{"carrier":"north"}"#);
//! assert!(frame.starts_with(b"id: 42\n"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod authorisation;
mod caller;
mod error;
mod frame;
mod limits;
mod longest_wait;
mod non_zero_duration;
mod observability;
mod one_line;
mod request_error;
mod resume;
mod routes;
mod server;
mod settings;
mod shutdown;
#[cfg(test)]
mod table_tests;
mod write_timeout;

pub use caller::{CallerFn, CallerResolver, caller_fn};
pub use error::Error;
pub use frame::{HEARTBEAT_FRAME, event_frame};
pub use limits::RequestLimits;
pub use non_zero_duration::{NonZeroDuration, ZeroDurationError};
pub use observability::{CloseReason, Observation, ObservationKind};
pub use server::Server;
pub use settings::StreamSettings;
pub use write_timeout::{WriteTimeoutIo, WriteTimeoutListener};
