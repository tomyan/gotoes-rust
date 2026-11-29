//! GoToES wire protocol, version 1: the types a server and a client
//! exchange. `PROTOCOL.md` in the gotoes-meta repository is the
//! specification; `MAPPING.md` at the repository root lists each item here.
//!
//! The event object of section 8 is [`gotoes::Event`]; this crate adds no
//! type for it.

mod append;
mod batch;
mod error;
mod fields;
mod health;
mod limits;
mod seq_ref;
#[cfg(test)]
mod support_tests;
mod time_text;

pub use append::{AppendRequest, AppendResponse};
pub use batch::{BatchEvent, BatchRequest, BatchResponse, SeqRef};
pub use error::{
    ErrorBody, ErrorDecodeError, ErrorKind, REASON_PAYLOAD_DIFFERS, REASON_SCHEMA_TYPE_DIFFERS,
};
pub use health::{HealthReason, HealthResponse};
pub use limits::{
    DEFAULT_WAIT_TIMEOUT_MS, FRAME_WRITE_TIMEOUT, HEARTBEAT_INTERVAL, MAX_BATCH_EVENTS,
    MAX_FILTER_VALUES, MAX_LIVE_CONNECTION, MAX_QUERY_FILTERS, MAX_REQUEST_BODY_BYTES,
    MAX_SEQUENCE, MAX_WAIT_TIMEOUT_MS, wait_timeout_ms,
};
pub use seq_ref::{MARKER_MAX, MARKER_MIN, SeqRefError, SeqRefProblem};
