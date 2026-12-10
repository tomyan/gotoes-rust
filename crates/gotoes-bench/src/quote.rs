//! The events every case appends: delivery quotes from carriers. The Go
//! harness (`bench/go/quote.go`) appends the same payloads, field for field
//! and byte for byte, under the same keys.

use gotoes::{EventBatch, EventParams, Payload};
use serde::Serialize;

#[cfg(test)]
mod tests;

/// The namespace every event is appended to, and every live stream reads.
pub(crate) const NAMESPACE: &str = "quotes";

/// The aggregate type of every event.
const AGGREGATE_TYPE: &str = "delivery";

/// The carriers the quotes come from, in turn.
const CARRIERS: [&str; 3] = ["acme", "swift", "parcelco"];

/// A carrier's quote for a delivery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct QuoteReceived {
    quote_id: String,
    carrier: &'static str,
    service: &'static str,
    price_pence: u32,
    currency: &'static str,
    collection_postcode: &'static str,
    delivery_postcode: &'static str,
}

impl Payload for QuoteReceived {
    const SCHEMA_TYPE: &'static str = "quote_received_v1";
}

impl QuoteReceived {
    /// The `n`th quote: its carrier is the next in turn, and its price is
    /// between £10.00 and £59.99.
    pub(crate) fn numbered(n: usize) -> Self {
        let step = u32::try_from(n % 5_000).unwrap_or(0);
        Self {
            quote_id: format!("quote-{n}"),
            carrier: CARRIERS[n % CARRIERS.len()],
            service: "next-day",
            price_pence: 1_000 + (step * 37) % 5_000,
            currency: "GBP",
            collection_postcode: "LS1 4AP",
            delivery_postcode: "M1 1AE",
        }
    }
}

/// The parameters of the `n`th measured quote, for delivery `delivery-n`.
pub(crate) fn quote(n: usize) -> EventParams<QuoteReceived> {
    EventParams::new(
        AGGREGATE_TYPE,
        format!("delivery-{n}"),
        QuoteReceived::numbered(n),
    )
    .with_namespace(NAMESPACE)
}

/// The parameters of the `n`th quote appended to open the live streams,
/// for delivery `primer-n`, which no measurement counts.
pub(crate) fn primer(n: usize) -> EventParams<QuoteReceived> {
    EventParams::new(
        AGGREGATE_TYPE,
        format!("primer-{n}"),
        QuoteReceived::numbered(n),
    )
    .with_namespace(NAMESPACE)
}

/// A batch of the `size` quotes numbered from `first`.
pub(crate) fn batch(first: usize, size: usize) -> EventBatch {
    (first..first + size).map(quote).collect()
}
