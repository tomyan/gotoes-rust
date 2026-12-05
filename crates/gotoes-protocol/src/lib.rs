//! GoToES wire protocol, version 1: the types a server and a client
//! exchange. `PROTOCOL.md` in the gotoes-meta repository is the
//! specification; `MAPPING.md` at the repository root lists each item here.
//!
//! The event object of section 8 is [`gotoes::Event`]; this crate adds no
//! type for it.
//!
//! # Examples
//!
//! A client reads the answer to an append of a carrier's quote: the
//! sequence it was stored at, or the error a retry with other content gets.
//!
//! ```
//! use gotoes::IdempotencyConflictReason;
//! use gotoes_protocol::{AppendResponse, ErrorBody, ErrorKind, WireName};
//! use http::StatusCode;
//!
//! let stored: AppendResponse = serde_json::from_str(r#"{"seq": 12345}"#)?;
//! assert_eq!(stored.seq.get(), 12345);
//!
//! let body = br#"{"error": {"kind": "idempotency_conflict",
//!     "message": "quote-event-1 holds another quote",
//!     "sequence": 12345, "reason": "payload differs"}}"#;
//! let refused = ErrorBody::decode(StatusCode::CONFLICT, body)?;
//! assert_eq!(
//!     refused.kind,
//!     ErrorKind::IdempotencyConflict {
//!         sequence: 12345,
//!         reason: WireName::from(IdempotencyConflictReason::PayloadDiffers),
//!         position: None,
//!     }
//! );
//! assert_eq!(refused.kind.status(), StatusCode::CONFLICT);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod append;
mod batch;
mod crate_error;
mod error_body;
mod fields;
mod health;
mod limits;
mod seq_ref;
#[cfg(test)]
mod support_tests;
mod time_text;
mod wire_name;

pub use append::{AppendRequest, AppendResponse};
pub use batch::{BatchEvent, BatchRequest, BatchResponse, SeqRef};
pub use crate_error::Error;
pub use error_body::{ErrorBody, ErrorDecodeError, ErrorKind};
pub use health::{HealthEntry, HealthResponse};
pub use limits::{
    DEFAULT_WAIT_TIMEOUT, HEARTBEAT_INTERVAL, MAX_BATCH_EVENTS, MAX_FILTER_VALUES,
    MAX_QUERY_FILTERS, MAX_REQUEST_BODY_BYTES, MAX_SEQUENCE, MAX_WAIT_TIMEOUT, wait_timeout,
};
pub use seq_ref::{BatchSeqRefError, CheckedBatch, CheckedEvent, SeqRefProblem};
pub use wire_name::WireName;
