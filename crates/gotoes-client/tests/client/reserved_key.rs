//! Go: `RunReservedKeyContract` (`internal/testutil/reserved_key_contract.go`),
//! over the client's three append paths: an event under the reserved key
//! (owner and namespace `system`, aggregate type `system` or `watermark`)
//! is refused, naming the key, and the client sends no append. The kit's
//! run of the contract on a real server is in `tests/contracts/suites.rs`;
//! these tests check what it cannot, that nothing is sent.

use gotoes::{
    ConsistentSnapshotStore, EventBatch, EventParams, EventStore, StoreError, StoreErrorKind,
};
use gotoes_client::Error;
use http::StatusCode;

use crate::support::{Piece, Server, Step, Within};
use crate::{QuoteReceived, acme_quote};

const RESERVED: [&str; 2] = ["system", "watermark"];

fn reserved(aggregate_type: &str) -> EventParams<QuoteReceived> {
    EventParams::new(aggregate_type, "a", acme_quote())
        .with_owner("system")
        .with_namespace("system")
}

/// Checks that `error` refuses the reserved key `aggregate_type`.
fn assert_refused(error: &Error, aggregate_type: &str) {
    assert_eq!(error.kind(), StoreErrorKind::ReservedKey, "{error}");
    let text = error.to_string();
    assert!(text.contains("reserved"), "{text}");
    let key = format!(r#"namespace "system", aggregate type "{aggregate_type}""#);
    assert!(text.contains(&key), "{text}");
}

fn appended() -> Step {
    Step::Reply(StatusCode::OK, r#"{"seq":1}"#)
}

#[tokio::test(start_paused = true)]
async fn given_add_event_under_a_reserved_key_then_it_is_refused_and_not_sent() {
    for aggregate_type in RESERVED {
        let server = Server::start(vec![appended()]).await;
        let error = server
            .client()
            .add_event(reserved(aggregate_type))
            .within()
            .await
            .expect_err("a reserved key");
        assert_refused(&error, aggregate_type);
        assert!(server.received().is_empty(), "{aggregate_type}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_batch_whose_second_event_is_under_a_reserved_key_then_it_is_refused_and_not_sent()
{
    for aggregate_type in RESERVED {
        let server = Server::start(vec![Step::Reply(StatusCode::OK, r#"{"seqs":[1,2]}"#)]).await;
        let mut batch = EventBatch::new();
        batch.push(EventParams::new("delivery", "delivery-1", acme_quote()));
        batch.push(reserved(aggregate_type));
        let error = server
            .client()
            .add_event_batch(batch)
            .within()
            .await
            .expect_err("a reserved key");
        assert_refused(&error, aggregate_type);
        let Error::Prepare(prepare) = &error else {
            panic!("not refused before sending: {error:?}")
        };
        assert_eq!(prepare.position(), 1);
        assert!(server.received().is_empty(), "{aggregate_type}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_snapshot_append_under_a_reserved_key_then_it_is_refused_and_not_sent() {
    for aggregate_type in RESERVED {
        let done = Piece::Send("{\"done\":true}\n".to_owned());
        let start = Piece::Send("{\"start\":{\"after\":0}}\n".to_owned());
        let snapshot = Step::Stream(
            vec![("content-type", "application/x-ndjson")],
            vec![start, done],
        );
        let server = Server::start(vec![snapshot, appended()]).await;
        let error = server
            .client()
            .append_event_from_snapshot(Vec::new(), |_snapshot| async move {
                Ok::<_, std::convert::Infallible>(reserved(aggregate_type))
            })
            .within()
            .await
            .expect_err("a reserved key");
        let gotoes::SnapshotError::Store(store) = &error else {
            panic!("not the store's: {error:?}")
        };
        assert_refused(store, aggregate_type);
        let targets: Vec<String> = server.received().into_iter().map(|r| r.target).collect();
        assert_eq!(targets, ["/v1/events/query"], "{aggregate_type}");
    }
}
