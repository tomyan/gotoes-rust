//! The client's snapshot append over the routes: `PROTOCOL.md` carries it
//! as a historical query from the primary and an append (section 1), so
//! the client does it and does not refuse it with `NotSupported`.

use std::future::poll_fn;
use std::pin::Pin;
use std::sync::Arc;

use futures_core::Stream;
use gotoes::{ConsistentSnapshotStore, EventParams, EventStore, Filter, Payload, SnapshotError};
use gotoes_client::QueryStream;
use serde::Serialize;

use crate::support::{Wrapped, quote, seq, serve, within};

/// The cheapest quote of a delivery, and the last sequence it covers.
#[derive(Debug, Clone, Serialize)]
struct CheapestQuote {
    price: String,
    through: i64,
}

impl Payload for CheapestQuote {
    const SCHEMA_TYPE: &'static str = "cheapest_quote_v1";
}

/// The builder's own error: a snapshot with no quotes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NoQuotes;

fn delivery_1() -> Vec<Filter> {
    vec![
        Filter::default()
            .with_aggregate_type("delivery")
            .with_aggregate_ids(["delivery-1"])
            .with_schema_types(["quote_received_v1"]),
    ]
}

/// The cheapest quote of the snapshot's events.
async fn cheapest(mut snapshot: QueryStream) -> Result<EventParams<CheapestQuote>, NoQuotes> {
    let mut best: Option<(String, i64)> = None;
    while let Some(item) = poll_fn(|context| Pin::new(&mut snapshot).poll_next(context)).await {
        let item = item.map_err(|_| NoQuotes)?;
        let data: serde_json::Value = serde_json::from_str(item.event.data.get()).unwrap();
        let price = data["price"].as_str().unwrap().to_owned();
        let through = item.event.metadata.seq.get();
        if best.as_ref().is_none_or(|(lowest, _)| price < *lowest) {
            best = Some((price, through));
        } else if let Some(best) = best.as_mut() {
            best.1 = through;
        }
    }
    let (price, through) = best.ok_or(NoQuotes)?;
    let summary = CheapestQuote { price, through };
    Ok(EventParams::new("delivery", "delivery-1", summary).with_id("cheapest-1"))
}

#[tokio::test]
async fn given_quotes_then_the_snapshot_append_reads_them_and_appends_the_summary() {
    let store = Arc::new(Wrapped::default());
    let client = serve(&store).await;
    for (id, carrier, price) in [
        ("q1", "acme", "12.50"),
        ("q2", "north", "11.00"),
        ("q3", "west", "13.75"),
    ] {
        within(client.add_event(quote(id, carrier, price)))
            .await
            .unwrap();
    }

    let appended = within(client.append_event_from_snapshot(delivery_1(), cheapest))
        .await
        .unwrap();

    assert_eq!(appended, seq(4));
    let stored = store.store().event_by_seq(seq(4)).await.unwrap();
    assert_eq!(stored.metadata.schema_type, "cheapest_quote_v1");
    assert_eq!(stored.metadata.id, "cheapest-1");
    assert_eq!(stored.data.get(), r#"{"price":"11.00","through":3}"#);
}

#[tokio::test]
async fn given_no_quotes_then_the_builders_error_comes_back_and_nothing_is_appended() {
    let store = Arc::new(Wrapped::default());
    let client = serve(&store).await;

    let error = within(client.append_event_from_snapshot(delivery_1(), cheapest))
        .await
        .unwrap_err();

    assert!(matches!(error, SnapshotError::Build(NoQuotes)), "{error:?}");
    assert!(store.store().event_by_seq(seq(1)).await.is_err());
}
