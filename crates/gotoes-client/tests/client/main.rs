//! The client against an in-process server that answers as `PROTOCOL.md`
//! says (`support`), with each request checked against the document. Each
//! module is marked `#[cfg(test)]` so that clippy reads its helpers as test
//! code.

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

use gotoes::{EventSeqRef, Payload, Seq};
use serde::Serialize;

/// The sequence `value`, which the test gives as 1 or above.
#[cfg(test)]
fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("the test's sequence is 1 or above")
}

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
