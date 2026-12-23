//! `ConsistentSnapshotStore` over the protocol (`PROTOCOL.md` section 1):
//! a historical query from the primary, read whole, then an append.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gotoes::{
    ConsistentSnapshotStore, EventParams, Filter, Payload, Seq, SnapshotError, StoreError,
    StoreErrorKind,
};
use gotoes_client::{Error, QueryStream, Settings};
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

fn cheapest(price: &str, through: i64) -> CheapestQuote {
    CheapestQuote {
        price: price.to_owned(),
        through,
    }
}

/// The builder's own error.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NoQuotes;

fn quotes(seqs: &[i64]) -> Step {
    let mut pieces = vec![Piece::Send("{\"start\":{\"after\":0}}\n".to_owned())];
    pieces.extend(
        seqs.iter()
            .map(|&seq| Piece::Send(format!("{{\"event\":{}}}\n", event_object(seq)))),
    );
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

/// A snapshot is not a live stream, so it has no start (slice B6).
async fn assert_not_live(snapshot: &mut QueryStream) {
    let start = gotoes::QueryStart::start_after(snapshot).await;
    assert!(
        matches!(&start, Err(Error::NotSupported(unsupported))
            if unsupported.reason() == gotoes_client::UnsupportedReason::SnapshotStart),
        "{start:?}"
    );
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
    assert_not_live(&mut snapshot).await;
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

#[tokio::test(start_paused = true)]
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

#[tokio::test(start_paused = true)]
async fn given_a_snapshot_whose_read_fails_then_the_builder_is_not_called() {
    let cut_off = Step::Stream(
        vec![("content-type", "application/x-ndjson")],
        vec![
            Piece::Send("{\"start\":{\"after\":0}}\n".to_owned()),
            Piece::Send(format!("{{\"event\":{}}}\n", event_object(3))),
        ],
    );
    let server = Server::start(vec![cut_off]).await;
    let calls = AtomicUsize::new(0);
    // No attempt after the first, so the read cut off is not resumed
    // (founder decision 87; `resume.rs` tests the resume).
    let settings = Settings::default().with_retry_deadline(Duration::ZERO);
    let error = server
        .client()
        .with_settings(settings)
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

#[tokio::test(start_paused = true)]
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

#[tokio::test(start_paused = true)]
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

// Go: RunSnapshotAppendContract (internal/testutil/snapshot_append_contract.go):
// an ordinary append made while the builder runs completes before the
// builder returns. Behind the protocol the snapshot append is two
// requests, so the client holds nothing while the builder runs. The kit's
// run of the contract on a real server is in tests/contracts/suites.rs;
// this test checks the requests the client sends.
#[tokio::test(start_paused = true)]
async fn given_a_builder_running_then_an_ordinary_append_completes_before_it_returns() {
    let server = Server::start(vec![
        quotes(&[3]),
        Step::Reply(StatusCode::OK, r#"{"seq":4}"#),
        Step::Reply(StatusCode::OK, r#"{"seq":5}"#),
    ])
    .await;
    let client = server.client();
    let appended = std::sync::Mutex::new(None);
    let seq = client
        .append_event_from_snapshot(filters(), |_snapshot| async {
            let during = EventParams::new(
                "delivery",
                "delivery-1",
                CheapestQuote {
                    price: "2.00".to_owned(),
                    through: 3,
                },
            );
            let stored = tokio::time::timeout(
                std::time::Duration::from_secs(2),
                gotoes::EventStore::add_event(&client, during),
            )
            .await;
            *appended.lock().expect("not poisoned") = Some(stored);
            Ok::<_, NoQuotes>(EventParams::new("delivery", "rollup", cheapest("1.00", 4)))
        })
        .within()
        .await
        .expect("appended");
    let during = appended
        .lock()
        .expect("not poisoned")
        .take()
        .expect("called");
    let during = during.expect("the append did not wait for the builder");
    assert_eq!(during.expect("stored").get(), 4);
    assert_eq!(seq.get(), 5);
    let targets: Vec<String> = server.received().into_iter().map(|r| r.target).collect();
    assert_eq!(targets, ["/v1/events/query", "/v1/events", "/v1/events"]);
}

// Go: RunReservedKeyContract's AppendEventFromSnapshot cases
// (internal/testutil/reserved_key_contract.go): a built event under a
// reserved key is refused, naming the key, and nothing is appended; the
// client refuses it before sending. The kit's run of the contract on a
// real server is in tests/contracts/suites.rs; this test checks that
// nothing is sent.
#[tokio::test(start_paused = true)]
async fn given_a_built_event_under_a_reserved_key_then_it_is_refused_and_not_sent() {
    for aggregate_type in ["system", "watermark"] {
        let server = Server::start(vec![
            quotes(&[]),
            Step::Reply(StatusCode::OK, r#"{"seq":1}"#),
        ])
        .await;
        let error = server
            .client()
            .append_event_from_snapshot(Vec::new(), |_snapshot| async move {
                let params = EventParams::new(aggregate_type, "a", cheapest("1.00", 0))
                    .with_owner("system")
                    .with_namespace("system");
                Ok::<_, NoQuotes>(params)
            })
            .within()
            .await
            .expect_err("a reserved key");
        let SnapshotError::Store(store) = &error else {
            panic!("not the store's: {error:?}")
        };
        assert_eq!(store.kind(), StoreErrorKind::ReservedKey, "{error:?}");
        let text = store.to_string();
        assert!(text.contains("reserved"), "{text}");
        assert!(
            text.contains(&format!(
                r#"namespace "system", aggregate type "{aggregate_type}""#
            )),
            "{text}"
        );
        assert_eq!(server.received().len(), 1, "{aggregate_type}");
    }
}
