//! The client against an in-process server that answers as `PROTOCOL.md`
//! says (`support`), with each request checked against the document. Each
//! module is marked `#[cfg(test)]` so that clippy reads its helpers as test
//! code.
//!
//! Every test runs on Tokio's paused clock (`start_paused`): the clock
//! moves only when every task of the test is waiting, and then straight
//! to the next timer. The waits a test measures (the client's retry and
//! reconnect waits, its deadlines, the server's pauses) are therefore
//! exact, however loaded the machine. The server and the client talk over
//! a loopback socket, on which a write reaches the other end before the
//! write returns, so no task is waiting on the socket when the clock
//! moves. One exception is the kernel's own: a small write sent while an
//! earlier one is not yet acknowledged is held for up to about 40 ms of
//! real time (Nagle's algorithm with delayed acknowledgement), which the
//! paused clock would pass over; the server's connections set
//! `TCP_NODELAY` (`support::Server`).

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
mod live;
#[cfg(test)]
mod live_errors;
#[cfg(test)]
mod live_timing;
#[cfg(test)]
mod query;
#[cfg(test)]
mod query_request;
#[cfg(test)]
mod read;
#[cfg(test)]
mod reserved_key;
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
