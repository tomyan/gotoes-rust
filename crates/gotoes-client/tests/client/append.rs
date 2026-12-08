//! `POST /v1/events` (`PROTOCOL.md` section 4). Go has no client of this
//! protocol; `internal/eventclient`'s tests are ported where they apply
//! (MAPPING.md, slice K1).

use gotoes::EventStore;
use gotoes::{ErasureConfig, EventParams, EventSeqRef, Origin, StoreError, StoreErrorKind};
use gotoes_client::Error;
use gotoes_protocol::{AppendRequest, ErrorKind};
use http::{HeaderValue, StatusCode};
use serde_json::{Value, json};
use time::macros::datetime;

use crate::support::{Received, Server, Step};
use crate::{QuoteAnswered, acme_quote, seq};

const STORED: Step = Step::Reply(StatusCode::OK, r#"{"seq":12345}"#);

/// The request as a server decodes it, strictly (section 2), and as JSON.
fn decoded(request: &Received) -> (AppendRequest, Value) {
    let strict: AppendRequest = serde_json::from_slice(&request.body)
        .unwrap_or_else(|error| panic!("{} is refused: {error}", request.text()));
    (strict, serde_json::from_slice(&request.body).expect("JSON"))
}

// Go: TestClient_AddEvent (internal/eventclient/client_test.go).
#[tokio::test(start_paused = true)]
async fn given_an_event_when_appended_then_the_request_is_section_4s_and_the_sequence_is_returned()
{
    let server = Server::start(vec![STORED]).await;
    let params = EventParams::new("delivery", "delivery-1", acme_quote())
        .with_namespace("quotes")
        .with_id("quote-acme-1");

    let appended = server.client().add_event(params).await.expect("appended");

    assert_eq!(appended, seq(12345));
    let request = server.only();
    assert_eq!(
        (request.method.as_str(), request.target.as_str()),
        ("POST", "/v1/events")
    );
    assert_eq!(request.headers["content-type"], "application/json");
    let (_, body) = decoded(&request);
    assert_eq!(
        body,
        json!({
            "id": "quote-acme-1",
            "namespace": "quotes",
            "aggregate_type": "delivery",
            "aggregate_id": "delivery-1",
            "schema_type": "quote_received_v1",
            "data": {"carrier": "acme", "price": "12.50"}
        })
    );
}

#[tokio::test(start_paused = true)]
async fn given_no_id_owner_or_namespace_when_appended_then_a_ulid_and_the_default_namespace_are_sent_and_no_owner()
 {
    let server = Server::start(vec![STORED]).await;

    server
        .client()
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
        .await
        .expect("appended");

    let (request, body) = decoded(&server.only());
    let id = request.id.expect("an ID is sent");
    assert_eq!(id.len(), 26, "{id}");
    assert!(id.chars().all(|c| c.is_ascii_alphanumeric()), "{id}");
    assert_eq!(request.owner, None);
    assert_eq!(request.namespace.as_deref(), Some("default"));
    assert!(body.get("owner").is_none(), "{body}");
    assert!(body.get("erasure").is_none(), "{body}");
}

#[tokio::test(start_paused = true)]
async fn given_two_appends_without_an_id_then_each_is_sent_its_own_id() {
    let server = Server::start(vec![STORED]).await;
    let client = server.client();
    for _ in 0..2 {
        client
            .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
            .await
            .expect("appended");
    }
    let ids: Vec<_> = server
        .received()
        .iter()
        .map(|request| decoded(request).0.id)
        .collect();
    assert_ne!(ids[0], ids[1]);
}

#[tokio::test(start_paused = true)]
async fn given_an_owner_an_empty_owner_and_an_erasure_time_then_the_owner_is_sent_and_the_time_in_utc()
 {
    let server = Server::start(vec![STORED]).await;
    let client = server.client();
    let at = datetime!(2027-02-27 02:00 +02:00);
    client
        .add_event(
            EventParams::new("delivery", "delivery-1", acme_quote())
                .with_owner("team:quotes")
                .with_erasure(ErasureConfig::at(at))
                .with_origin(Origin::new("carrier:acme")),
        )
        .await
        .expect("appended");
    client
        .add_event(EventParams::new("delivery", "delivery-1", acme_quote()).with_owner(""))
        .await
        .expect("appended");

    let received = server.received();
    let (first, body) = decoded(&received[0]);
    assert_eq!(first.owner.as_deref(), Some("team:quotes"));
    assert_eq!(
        body["erasure"],
        json!({"expires_at": "2027-02-27T00:00:00Z"})
    );
    assert!(
        body.get("origin").is_none(),
        "the request has no origin field: {body}"
    );
    let (second, _) = decoded(&received[1]);
    assert_eq!(second.owner, None);
}

#[tokio::test(start_paused = true)]
async fn given_an_erasure_without_a_time_then_no_erasure_is_sent() {
    let server = Server::start(vec![STORED]).await;
    server
        .client()
        .add_event(
            EventParams::new("delivery", "delivery-1", acme_quote())
                .with_erasure(ErasureConfig::default()),
        )
        .await
        .expect("appended");
    let (request, _) = decoded(&server.only());
    assert!(request.erasure.is_none());
}

#[tokio::test(start_paused = true)]
async fn given_an_authorization_value_then_it_is_sent_and_without_one_none_is() {
    let server = Server::start(vec![STORED]).await;
    let params = || EventParams::new("delivery", "delivery-1", acme_quote());
    server
        .client()
        .with_authorization(HeaderValue::from_static("Bearer quote-service"))
        .add_event(params())
        .await
        .expect("appended");
    server.client().add_event(params()).await.expect("appended");

    let received = server.received();
    assert_eq!(received[0].headers["authorization"], "Bearer quote-service");
    assert!(received[1].headers.get("authorization").is_none());
}

#[tokio::test(start_paused = true)]
async fn given_a_base_url_with_a_path_then_the_route_is_under_it() {
    let server = Server::start(vec![STORED]).await;
    for base in ["quote-store", "quote-store/", "quote-store//"] {
        let url = format!("http://{}/{base}", server.address)
            .parse()
            .expect("a URL");
        gotoes_client::Client::new(url)
            .expect("a client")
            .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
            .await
            .expect("appended");
    }
    let targets: Vec<_> = server.received().into_iter().map(|r| r.target).collect();
    assert_eq!(targets, ["/quote-store/v1/events"; 3]);
}

/// Appends `params` to a server that would store it, and returns the
/// error and the number of requests the server received.
async fn refused_before_sending<P>(params: EventParams<P>) -> (Error, usize)
where
    P: gotoes::Payload + Send + 'static,
{
    let server = Server::start(vec![STORED]).await;
    let error = server
        .client()
        .add_event(params)
        .await
        .expect_err("refused");
    (error, server.received().len())
}

#[tokio::test(start_paused = true)]
async fn given_an_event_a_store_refuses_then_it_is_refused_before_sending() {
    let reserved = EventParams::new("system", "x", acme_quote()).with_namespace("system");
    let (error, sent) = refused_before_sending(reserved).await;
    assert!(matches!(error, Error::Prepare(_)), "{error:?}");
    assert_eq!((error.kind(), sent), (StoreErrorKind::ReservedKey, 0));

    let (error, sent) = refused_before_sending(EventParams::new("", "x", acme_quote())).await;
    assert!(matches!(error, Error::Prepare(_)), "{error:?}");
    assert_eq!(
        (error.to_string(), sent),
        ("prepare event 0: aggregate type is required".to_owned(), 0)
    );

    // A single append has no earlier event to refer to.
    let answer = QuoteAnswered {
        request: EventSeqRef::new(0),
    };
    let (error, sent) = refused_before_sending(EventParams::new("delivery", "d", answer)).await;
    assert!(matches!(error, Error::Prepare(_)), "{error:?}");
    assert_eq!(sent, 0);
}

#[tokio::test(start_paused = true)]
async fn given_an_erasure_time_rfc_3339_cannot_write_then_it_is_refused_before_sending() {
    let params = EventParams::new("delivery", "delivery-1", acme_quote())
        .with_erasure(ErasureConfig::at(datetime!(-0001-01-01 0:00 UTC)));
    let (error, sent) = refused_before_sending(params).await;
    assert!(matches!(error, Error::Encode(_)), "{error:?}");
    assert_eq!((error.kind(), sent), (StoreErrorKind::Other, 0));
    assert!(
        error
            .to_string()
            .starts_with("the request could not be written as JSON: "),
        "{error}"
    );
    assert!(std::error::Error::source(&error).is_some());
}

// Go: TestClientAddEvent_GivenAnIdenticalRetry_WhenAppended_ThenReturnsTheOriginalSequenceAsSuccess
// (internal/eventclient/idempotency_test.go), with the protocol's answer:
// a 409 `event_already_exists` with the original sequence (S4), which
// the client returns as an error carrying it.
#[tokio::test(start_paused = true)]
async fn given_an_identical_retry_then_the_error_carries_the_original_sequence() {
    let server = Server::start(vec![
        STORED,
        Step::Reply(
            StatusCode::CONFLICT,
            r#"{"error":{"kind":"event_already_exists","message":"event already exists at sequence 12345","sequence":12345}}"#,
        ),
    ])
    .await;
    let client = server.client();
    let params = || EventParams::new("case", "case-1", acme_quote()).with_id("stable-event-id");
    let first = client.add_event(params()).await.expect("appended");

    let error = client
        .add_event(params())
        .await
        .expect_err("already exists");

    assert!(error.is_event_already_exists());
    assert_eq!(error.existing_seq(), Some(first));
    let Error::Refused(refusal) = error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(refusal.status(), StatusCode::CONFLICT);
    assert_eq!(
        refusal.body().kind,
        ErrorKind::EventAlreadyExists {
            sequence: first.get(),
            position: None
        }
    );
}

// Go: TestClientAddEvent_GivenAConflictingRetry_WhenAppended_ThenReturnsATypedConflict
// (internal/eventclient/idempotency_test.go).
#[tokio::test(start_paused = true)]
async fn given_a_conflicting_retry_then_the_error_is_a_typed_conflict_with_the_stored_sequence() {
    let server = Server::start(vec![Step::Reply(
        StatusCode::CONFLICT,
        r#"{"error":{"kind":"idempotency_conflict","message":"idempotency key conflicts with event at sequence 12345: payload differs","sequence":12345,"reason":"payload differs"}}"#,
    )])
    .await;
    let params = EventParams::new("case", "case-1", acme_quote()).with_id("stable-event-id");

    let error = server
        .client()
        .add_event(params)
        .await
        .expect_err("a conflict");

    assert!(error.is_idempotency_conflict());
    assert_eq!(error.existing_seq(), Some(seq(12345)));
    let Error::Refused(refusal) = &error else {
        panic!("not a refusal: {error:?}")
    };
    let ErrorKind::IdempotencyConflict {
        sequence,
        reason,
        position,
    } = &refusal.body().kind
    else {
        panic!("not a conflict: {refusal:?}")
    };
    assert_eq!(
        (*sequence, reason.to_string(), *position),
        (12345, "payload differs".to_owned(), None)
    );
}
