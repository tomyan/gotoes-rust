//! `POST /v1/events/batch` (`PROTOCOL.md` section 5).

use std::time::Duration;

use gotoes::{
    EventBatch, EventParams, EventSeqRef, EventStore, MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER,
    Payload, Seq, StoreError, StoreErrorKind,
};
use gotoes_client::{Client, Error, Settings};
use gotoes_protocol::{BatchRequest, ErrorKind};
use http::StatusCode;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::QuoteAnswered;
use crate::support::{Server, Step, Within};

/// A request for quotes for a delivery.
#[derive(Debug, Clone, Serialize)]
struct QuoteRequested {
    weight_kg: u32,
}

impl Payload for QuoteRequested {
    const SCHEMA_TYPE: &'static str = "quote_requested_v1";
}

/// Section 5's example: a quote request, and the quote that answers it,
/// referring to the request by its position in the batch.
fn request_and_answer() -> EventBatch {
    let mut batch = EventBatch::new();
    batch.push(
        EventParams::new("delivery", "delivery-1", QuoteRequested { weight_kg: 12 })
            .with_namespace("quotes")
            .with_id("request-1"),
    );
    batch.push(
        EventParams::new(
            "delivery",
            "delivery-1",
            QuoteAnswered {
                request: EventSeqRef::new(0),
            },
        )
        .with_namespace("quotes")
        .with_id("answer-1"),
    );
    batch
}

fn seqs(values: &[i64]) -> Vec<Seq> {
    values
        .iter()
        .map(|&value| Seq::try_from(value).expect("a sequence"))
        .collect()
}

#[tokio::test]
async fn given_a_batch_then_it_is_sent_as_given_and_its_sequences_are_returned_in_order() {
    let server = Server::start(vec![Step::Reply(
        StatusCode::OK,
        r#"{"seqs":[12346,12347]}"#,
    )])
    .await;

    let stored = server
        .client()
        .add_event_batch(request_and_answer())
        .within()
        .await
        .expect("appended");

    assert_eq!(stored, seqs(&[12346, 12347]));
    let request = server.only();
    assert_eq!(
        (request.method.as_str(), request.target.as_str()),
        ("POST", "/v1/events/batch")
    );
    assert_eq!(request.headers["content-type"], "application/json");
    let strict: Result<BatchRequest, _> = serde_json::from_slice(&request.body);
    assert!(strict.is_ok(), "{}", request.text());
    let body: Value = serde_json::from_slice(&request.body).expect("JSON");
    let marker = body["events"][1]["seq_refs"][0]["marker"]
        .as_i64()
        .expect("a marker");
    assert!(
        (MIN_SEQ_REF_MARKER..=MAX_SEQ_REF_MARKER).contains(&marker),
        "{marker}"
    );
    assert_eq!(
        body,
        json!({"events": [
            {"id": "request-1", "namespace": "quotes", "aggregate_type": "delivery",
             "aggregate_id": "delivery-1", "schema_type": "quote_requested_v1",
             "data": {"weight_kg": 12}},
            {"id": "answer-1", "namespace": "quotes", "aggregate_type": "delivery",
             "aggregate_id": "delivery-1", "schema_type": "quote_answered_v1",
             "data": {"request": {"batch_index": marker}},
             "seq_refs": [{"marker": marker, "batch_index": 0}]}
        ]})
    );
}

#[tokio::test]
async fn given_a_batch_whose_events_have_no_id_then_each_is_sent_with_a_ulid() {
    let server = Server::start(vec![Step::Reply(StatusCode::OK, r#"{"seqs":[1,2]}"#)]).await;
    let batch: EventBatch = ["delivery-1", "delivery-2"]
        .into_iter()
        .map(|id| EventParams::new("delivery", id, QuoteRequested { weight_kg: 3 }))
        .collect();
    server
        .client()
        .add_event_batch(batch)
        .within()
        .await
        .expect("appended");
    let body: Value = serde_json::from_slice(&server.only().body).expect("JSON");
    let ids: Vec<&str> = (0..2)
        .map(|index| body["events"][index]["id"].as_str().expect("an id"))
        .collect();
    assert!(ids.iter().all(|id| id.len() == 26), "{ids:?}");
    assert_ne!(ids[0], ids[1]);
    assert_eq!(body["events"][0]["namespace"], "default");
    assert!(body["events"][0].get("owner").is_none(), "{body}");
    assert!(body["events"][0].get("seq_refs").is_none(), "{body}");
}

#[tokio::test]
async fn given_a_batch_a_store_refuses_then_the_refusal_names_the_event_and_nothing_is_sent() {
    let server = Server::start(vec![Step::Reply(StatusCode::OK, r#"{"seqs":[1,2]}"#)]).await;
    let mut batch = request_and_answer();
    batch.push(EventParams::new(
        "delivery",
        "delivery-1",
        QuoteAnswered {
            request: EventSeqRef::new(2),
        },
    ));
    let error = server
        .client()
        .add_event_batch(batch)
        .within()
        .await
        .expect_err("a reference to itself");
    let Error::Prepare(prepare) = &error else {
        panic!("not a refusal before sending: {error:?}")
    };
    assert_eq!(prepare.position(), 2, "{error}");
    assert!(server.received().is_empty());
}

#[tokio::test]
async fn given_an_empty_batch_then_it_is_sent_and_no_sequence_is_returned() {
    let server = Server::start(vec![Step::Reply(StatusCode::OK, r#"{"seqs":[]}"#)]).await;
    let stored = server
        .client()
        .add_event_batch(EventBatch::new())
        .within()
        .await
        .expect("appended");
    assert!(stored.is_empty());
    assert_eq!(server.only().text(), r#"{"events":[]}"#);
}

#[tokio::test]
async fn given_another_number_of_sequences_than_events_then_it_is_a_response_error() {
    for body in [
        r#"{"seqs":[12346]}"#,
        r#"{"seqs":[12346,12347,12348]}"#,
        r#"{"seqs":[]}"#,
    ] {
        let server = Server::start(vec![Step::Reply(StatusCode::OK, body)]).await;
        let error = server
            .client()
            .add_event_batch(request_and_answer())
            .within()
            .await
            .expect_err(body);
        let Error::Response(response) = &error else {
            panic!("{body}: not a response error: {error:?}")
        };
        assert_eq!(response.body(), body.as_bytes());
        let count = body.matches("123").count();
        assert_eq!(
            error.to_string(),
            format!(
                "unexpected response to POST /v1/events/batch with status 200 OK: {count} sequences for a batch of 2 events"
            )
        );
    }
}

#[tokio::test]
async fn given_a_batch_answered_with_a_sequence_section_2_refuses_then_it_is_a_response_error() {
    for body in [
        r#"{"seqs":[12346,0]}"#,
        r#"{"seqs":[12346,12347.0]}"#,
        r#"{"seqs":null}"#,
    ] {
        let server = Server::start(vec![Step::Reply(StatusCode::OK, body)]).await;
        let error = server
            .client()
            .add_event_batch(request_and_answer())
            .within()
            .await
            .expect_err(body);
        assert!(matches!(error, Error::Response(_)), "{body}: {error:?}");
    }
}

#[tokio::test]
async fn given_a_batch_refused_at_a_position_then_the_refusal_names_it() {
    let server = Server::start(vec![Step::Reply(
        StatusCode::CONFLICT,
        r#"{"error":{"kind":"idempotency_conflict","message":"idempotency key conflicts with event at sequence 12346: payload differs","sequence":12346,"reason":"payload differs","position":1}}"#,
    )])
    .await;
    let error = server
        .client()
        .add_event_batch(request_and_answer())
        .within()
        .await
        .expect_err("a conflict");
    assert_eq!(error.kind(), StoreErrorKind::IdempotencyConflict);
    let Error::Refused(refusal) = error else {
        panic!("not a refusal")
    };
    assert!(matches!(
        refusal.body().kind,
        ErrorKind::IdempotencyConflict {
            sequence: 12346,
            position: Some(1),
            ..
        }
    ));
}

#[tokio::test]
async fn given_a_batch_whose_connection_closes_unanswered_then_it_is_not_sent_again() {
    let server = Server::start(vec![
        Step::Hang,
        Step::Reply(StatusCode::OK, r#"{"seqs":[12346,12347]}"#),
    ])
    .await;
    let error = server
        .client()
        .add_event_batch(request_and_answer())
        .within()
        .await
        .expect_err("not sent again");
    assert!(matches!(error, Error::Transport(_)), "{error:?}");
    assert_eq!(server.received().len(), 1);
}

#[tokio::test]
async fn given_no_server_until_later_then_the_batch_is_sent_once_it_listens() {
    let listener = TcpListener::bind("127.0.0.1:0")
        .within()
        .await
        .expect("a port");
    let address = listener.local_addr().expect("an address");
    drop(listener);
    let client = Client::new(format!("http://{address}").parse().expect("a URL"))
        .expect("a client")
        .with_settings(Settings::default().with_retry_deadline(Duration::from_secs(2)));
    let later = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let listener = TcpListener::bind(address)
            .within()
            .await
            .expect("the same port");
        Server::serve(
            listener,
            vec![Step::Reply(StatusCode::OK, r#"{"seqs":[12346,12347]}"#)],
        )
    });

    let stored = client
        .add_event_batch(request_and_answer())
        .within()
        .await
        .expect("appended");

    assert_eq!(stored, seqs(&[12346, 12347]));
    assert_eq!(later.within().await.expect("started").received().len(), 1);
}

#[tokio::test]
async fn given_a_batch_whose_attempt_passes_its_deadline_then_it_is_not_sent_again() {
    let late = Step::Late(
        Duration::from_millis(400),
        StatusCode::OK,
        r#"{"seqs":[12346,12347]}"#,
    );
    let server = Server::start(vec![late]).await;
    let settings = Settings::default()
        .with_request_timeout(Duration::from_millis(100))
        .with_retry_deadline(Duration::from_secs(1));
    let error = server
        .client()
        .with_settings(settings)
        .add_event_batch(request_and_answer())
        .within()
        .await
        .expect_err("timed out");
    assert!(
        matches!(&error, Error::Transport(transport) if transport.is_timeout()),
        "{error:?}"
    );
    assert_eq!(server.received().len(), 1);
}
