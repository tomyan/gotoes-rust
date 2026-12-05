//! `ConsistentSnapshotStore` over the protocol (`PROTOCOL.md` section 1):
//! a historical query from the primary, read whole, then an append.

use std::sync::atomic::{AtomicUsize, Ordering};

use gotoes::{
    ConsistentSnapshotStore, EventParams, Filter, Payload, Seq, SnapshotError, StoreError,
    StoreErrorKind,
};
use gotoes_client::{Error, QueryStream};
use http::StatusCode;
use serde::Serialize;
use serde_json::{Value, json};

use crate::support::{Piece, Server, Step, Within, event_object, next_item};

/// The cheapest quote of a delivery so far, and the sequences it covers.
#[derive(Debug, Clone, Serialize)]
struct CheapestQuote {
    price: String,
    through: i64,
}

impl Payload for CheapestQuote {
    const SCHEMA_TYPE: &'static str = "cheapest_quote_v1";
}

/// The builder's own error.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NoQuotes;

fn quotes(seqs: &[i64]) -> Step {
    let mut pieces: Vec<Piece> = seqs
        .iter()
        .map(|&seq| Piece::Send(format!("{{\"event\":{}}}\n", event_object(seq))))
        .collect();
    pieces.push(Piece::Send("{\"done\":true}\n".to_owned()));
    Step::Stream(vec![("content-type", "application/x-ndjson")], pieces)
}

fn filters() -> Vec<Filter> {
    vec![
        Filter::default()
            .with_aggregate_type("delivery")
            .with_aggregate_ids(["delivery-1"]),
    ]
}

/// A builder that reads the snapshot whole and builds the cheapest quote
/// of its events, counting its calls.
async fn build(
    mut snapshot: QueryStream,
    calls: &AtomicUsize,
) -> Result<EventParams<CheapestQuote>, NoQuotes> {
    calls.fetch_add(1, Ordering::SeqCst);
    assert!(
        format!("{snapshot:?}").starts_with("QueryStream { reads: \"events already read\""),
        "{snapshot:?}"
    );
    let mut through = None;
    while let Some(item) = next_item(&mut snapshot).await {
        let item = item.map_err(|_| NoQuotes)?;
        assert_eq!(item.state.position.seq, Some(item.event.metadata.seq));
        through = Some(item.event.metadata.seq.get());
    }
    let through = through.ok_or(NoQuotes)?;
    let quote = CheapestQuote {
        price: "1.00".to_owned(),
        through,
    };
    Ok(EventParams::new("delivery", "delivery-1", quote).with_id("cheapest-1"))
}

#[tokio::test]
async fn given_a_snapshot_then_it_is_read_from_the_primary_and_the_built_event_appended() {
    let server = Server::start(vec![
        quotes(&[3, 8]),
        Step::Reply(StatusCode::OK, r#"{"seq":9}"#),
    ])
    .await;
    let calls = AtomicUsize::new(0);
    let seq = server
        .client()
        .append_event_from_snapshot(filters(), |snapshot| build(snapshot, &calls))
        .within()
        .await
        .expect("appended");

    assert_eq!(seq, Seq::try_from(9).expect("a sequence"));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let requests = server.received();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].target, "/v1/events/query");
    let query: Value = serde_json::from_slice(&requests[0].body).expect("JSON");
    assert_eq!(
        query,
        json!({"filters": [{"aggregate_type": "delivery", "aggregate_ids": ["delivery-1"]}],
               "options": {"from_primary": true}})
    );
    assert_eq!(requests[1].target, "/v1/events");
    let append: Value = serde_json::from_slice(&requests[1].body).expect("JSON");
    assert_eq!(append["data"], json!({"price": "1.00", "through": 8}));
    assert_eq!(append["id"], "cheapest-1");
}

#[tokio::test]
async fn given_a_snapshot_whose_read_fails_then_the_builder_is_not_called() {
    let cut_off = Step::Stream(
        vec![("content-type", "application/x-ndjson")],
        vec![Piece::Send(format!("{{\"event\":{}}}\n", event_object(3)))],
    );
    let server = Server::start(vec![cut_off]).await;
    let calls = AtomicUsize::new(0);
    let error = server
        .client()
        .append_event_from_snapshot(filters(), |snapshot| build(snapshot, &calls))
        .within()
        .await
        .expect_err("cut off");
    assert!(
        matches!(&error, SnapshotError::Store(Error::Response(_))),
        "{error:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(server.received().len(), 1);
}

#[tokio::test]
async fn given_a_builder_that_fails_then_its_error_is_returned_and_nothing_is_appended() {
    let server = Server::start(vec![quotes(&[])]).await;
    let calls = AtomicUsize::new(0);
    let error = server
        .client()
        .append_event_from_snapshot(filters(), |snapshot| build(snapshot, &calls))
        .within()
        .await
        .expect_err("no quotes");
    assert!(matches!(error, SnapshotError::Build(NoQuotes)), "{error:?}");
    assert_eq!(server.received().len(), 1);
}

#[tokio::test]
async fn given_an_append_refused_then_it_is_the_stores_error() {
    let server = Server::start(vec![
        quotes(&[3]),
        Step::Reply(
            StatusCode::CONFLICT,
            r#"{"error":{"kind":"event_already_exists","message":"event already exists at sequence 4","sequence":4}}"#,
        ),
    ])
    .await;
    let calls = AtomicUsize::new(0);
    let error = server
        .client()
        .append_event_from_snapshot(filters(), |snapshot| build(snapshot, &calls))
        .within()
        .await
        .expect_err("already stored");
    let SnapshotError::Store(store) = &error else {
        panic!("not the store's: {error:?}")
    };
    assert_eq!(store.kind(), StoreErrorKind::EventAlreadyExists);
    assert_eq!(
        store.existing_seq(),
        Some(Seq::try_from(4).expect("a sequence"))
    );
}
