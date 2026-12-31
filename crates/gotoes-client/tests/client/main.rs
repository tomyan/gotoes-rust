//! The client against an in-process server that answers as `PROTOCOL.md`
//! says (`support`), with each request checked against the document. Each
//! module is marked `#[cfg(test)]` so that clippy reads its helpers as test
//! code.
//!
//! Every test runs on Tokio's paused clock (`start_paused`): the clock
//! moves only when every task of the test is waiting, and then straight
//! to the next timer. The waits a test measures (the client's retry and
//! reconnect waits, its deadlines, the server's pauses) are then exact.
//! This relies on a loopback write reaching the other end before the
//! write returns, so that no task is waiting on the socket when the clock
//! moves. Linux usually does so, but does not promise it: under heavy
//! network load, or on a real-time kernel, the hand-over can run in a
//! kernel thread after the write returns. The clock can then move with
//! bytes in flight, and a test fails, as a rule by passing a deadline or
//! by an exact time that differs; it held in every run measured by slice
//! T14 (`TIDY.md`, "2026-12-07, slice T14"). The kernel also holds a small
//! write while an earlier one is not yet acknowledged, for up to about
//! 40 ms of real time (Nagle's algorithm with delayed acknowledgement),
//! which the paused clock would pass over, so the server's connections
//! set `TCP_NODELAY` (`support::Server`).

#[cfg(test)]
mod append;
#[cfg(test)]
mod batch;
#[cfg(test)]
mod details;
#[cfg(test)]
mod errors;
#[cfg(test)]
mod health;
#[cfg(test)]
mod historical_support;
#[cfg(test)]
mod live;
#[cfg(test)]
mod live_empty_start;
#[cfg(test)]
mod live_errors;
#[cfg(test)]
mod live_failures;
#[cfg(test)]
mod live_limit;
#[cfg(test)]
mod live_support;
#[cfg(test)]
mod live_timing;
#[cfg(test)]
mod live_window;
#[cfg(test)]
mod query;
#[cfg(test)]
mod query_request;
#[cfg(test)]
mod query_start;
#[cfg(test)]
mod query_start_line;
#[cfg(test)]
mod read;
#[cfg(test)]
mod reserved_key;
#[cfg(test)]
mod resolved_start;
#[cfg(test)]
mod resume;
#[cfg(test)]
mod resume_latest;
#[cfg(test)]
mod resume_opening;
#[cfg(test)]
mod retry;
#[cfg(test)]
mod settings;
#[cfg(test)]
mod snapshot;
#[cfg(test)]
mod support;

use gotoes::{EventSeqRef, Payload};
use serde::Serialize;

use gotoes_testkit::seq;

/// A carrier's quote for a delivery.
#[derive(Debug, Clone, Serialize)]
struct QuoteReceived {
    carrier: String,
    price: String,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

/// The quote of carrier `acme` at 12.50.
fn acme_quote() -> QuoteReceived {
    QuoteReceived {
        carrier: "acme".to_owned(),
        price: "12.50".to_owned(),
    }
}

/// A quote that names the request it answers, an earlier event of its
/// batch.
#[derive(Debug, Clone, Serialize)]
struct QuoteAnswered {
    request: EventSeqRef,
}

impl Payload for QuoteAnswered {
    const SCHEMA_TYPE: &'static str = "quote_answered_v1";
}
