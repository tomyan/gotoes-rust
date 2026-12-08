//! Error bodies read into the client's errors (`PROTOCOL.md` section 10,
//! W10), and responses the protocol does not allow (sections 2 and 10).

use gotoes::EventStore;
use gotoes::{EventParams, Seq, StoreError, StoreErrorKind};
use gotoes_client::Error;
use gotoes_protocol::ErrorKind;
use http::StatusCode;

use crate::acme_quote;
use crate::support::{Server, Step};

/// Appends a quote to a server that answers with `status` and `body`.
async fn answered(status: StatusCode, body: &'static str) -> Error {
    let server = Server::start(vec![Step::Reply(status, body)]).await;
    let params = EventParams::new("delivery", "delivery-1", acme_quote()).with_id("quote-1");
    let error = server
        .client()
        .add_event(params)
        .await
        .expect_err("an error");
    assert_eq!(server.received().len(), 1, "a response is never retried");
    error
}

/// Each kind of section 10's table, at its status, with its extra fields,
/// and the Go error it stands for.
const KINDS: &[(u16, &str, StoreErrorKind)] = &[
    (400, r#""kind":"invalid_request""#, StoreErrorKind::Other),
    (
        400,
        r#""kind":"invalid_query_options""#,
        StoreErrorKind::Other,
    ),
    (
        400,
        r#""kind":"invalid_seq_ref","position":1"#,
        StoreErrorKind::InvalidSeqRef,
    ),
    (400, r#""kind":"reserved_key""#, StoreErrorKind::ReservedKey),
    (401, r#""kind":"unauthenticated""#, StoreErrorKind::Other),
    (403, r#""kind":"forbidden""#, StoreErrorKind::Other),
    (404, r#""kind":"not_found""#, StoreErrorKind::Other),
    (
        404,
        r#""kind":"event_not_found","sequence":7"#,
        StoreErrorKind::EventNotFound,
    ),
    (408, r#""kind":"wait_timeout""#, StoreErrorKind::WaitTimeout),
    (
        409,
        r#""kind":"idempotency_conflict","sequence":7,"reason":"schema type differs""#,
        StoreErrorKind::IdempotencyConflict,
    ),
    (
        409,
        r#""kind":"event_already_exists","sequence":7"#,
        StoreErrorKind::EventAlreadyExists,
    ),
    (
        409,
        r#""kind":"sequence_not_committed","wanted":9,"highest":7"#,
        StoreErrorKind::SequenceNotCommitted,
    ),
    (413, r#""kind":"body_too_large""#, StoreErrorKind::Other),
    (
        501,
        r#""kind":"not_supported","operation":"AddEventBatch""#,
        StoreErrorKind::NotSupported,
    ),
    (
        503,
        r#""kind":"store_read_only""#,
        StoreErrorKind::StoreReadOnly,
    ),
    (
        503,
        r#""kind":"primary_unavailable""#,
        StoreErrorKind::PrimaryUnavailable,
    ),
    (
        503,
        r#""kind":"replica_behind","endpoint":"replica-1","wanted":9,"reached":7"#,
        StoreErrorKind::ReplicaBehind,
    ),
    (
        503,
        r#""kind":"store_not_started""#,
        StoreErrorKind::StoreNotStarted,
    ),
    (503, r#""kind":"store_closed""#, StoreErrorKind::StoreClosed),
    (500, r#""kind":"internal""#, StoreErrorKind::Other),
    (418, r#""kind":"quota_exceeded""#, StoreErrorKind::Other),
];

#[tokio::test(start_paused = true)]
async fn given_each_kind_then_the_error_is_a_refusal_with_the_body_and_the_kind_it_stands_for() {
    for &(status, fields, expected) in KINDS {
        let status = StatusCode::from_u16(status).expect("a status");
        let body = format!(r#"{{"error":{{{fields},"message":"quote-1 refused"}}}}"#);
        let error = answered(status, Box::leak(body.clone().into_boxed_str())).await;
        assert_eq!(error.kind(), expected, "{body}");
        let Error::Refused(refusal) = &error else {
            panic!("{body}: not a refusal: {error:?}")
        };
        assert_eq!(refusal.status(), status, "{body}");
        let decoded = gotoes_protocol::ErrorBody::decode(status, body.as_bytes()).expect("a body");
        assert_eq!(refusal.body(), &decoded, "{body}");
        assert_eq!(refusal.clone().into_body(), decoded, "{body}");
        assert_eq!(StoreError::kind(refusal), expected, "{body}");
        let stored = matches!(
            expected,
            StoreErrorKind::EventAlreadyExists | StoreErrorKind::IdempotencyConflict
        )
        .then(|| Seq::try_from(7).expect("a sequence"));
        assert_eq!(
            (refusal.existing_seq(), error.existing_seq()),
            (stored, stored),
            "{body}"
        );
        assert_eq!(
            error.to_string(),
            format!(
                "the server refused the request with status {status}, kind {}: quote-1 refused",
                decoded.kind
            )
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_known_kind_at_another_status_then_the_kind_decides() {
    let error = answered(
        StatusCode::INTERNAL_SERVER_ERROR,
        r#"{"error":{"kind":"store_closed","message":"closed"}}"#,
    )
    .await;
    assert!(error.is_store_closed(), "{error:?}");
}

#[tokio::test(start_paused = true)]
async fn given_an_unknown_kind_then_its_text_and_the_status_are_kept_and_no_kind_is_guessed() {
    let error = answered(
        StatusCode::SERVICE_UNAVAILABLE,
        r#"{"error":{"kind":"carrier_unreachable","message":"no carrier"}}"#,
    )
    .await;
    assert_eq!(error.kind(), StoreErrorKind::Other);
    let Error::Refused(refusal) = error else {
        panic!("not a refusal: {error:?}")
    };
    assert_eq!(
        refusal.body().kind,
        ErrorKind::Unknown {
            status: StatusCode::SERVICE_UNAVAILABLE,
            kind: "carrier_unreachable".to_owned()
        }
    );
}

/// Bodies at an error status that are not error bodies: a proxy's,
/// a known kind without its extra field, one with it mistyped.
const NOT_ERROR_BODIES: &[(u16, &str)] = &[
    (413, ""),
    (502, "<html>bad gateway</html>"),
    (
        409,
        r#"{"error":{"kind":"event_already_exists","message":"exists"}}"#,
    ),
    (
        409,
        r#"{"error":{"kind":"event_already_exists","message":"exists","sequence":"7"}}"#,
    ),
    (
        409,
        r#"{"error":{"kind":"event_already_exists","message":"exists","sequence":7.0}}"#,
    ),
    (400, r#"{"error":{"message":"no kind"}}"#),
    (
        400,
        r#"{"kind":"invalid_request","message":"not inside error"}"#,
    ),
];

#[tokio::test(start_paused = true)]
async fn given_an_error_status_without_an_error_body_then_the_status_and_the_body_are_kept() {
    for &(status, body) in NOT_ERROR_BODIES {
        let status = StatusCode::from_u16(status).expect("a status");
        let error = answered(status, body).await;
        assert_eq!(error.kind(), StoreErrorKind::Other, "{body}");
        let Error::Response(response) = &error else {
            panic!("{body}: not a response error: {error:?}")
        };
        assert_eq!(response.status(), status, "{body}");
        let text = error.to_string();
        assert!(
            text.starts_with(&format!(
                "unexpected response to POST /v1/events with status {status}: not an error body: "
            )),
            "{text}"
        );
        assert!(
            text.ends_with(&format!("; the body was {body:?}")),
            "{text}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_status_below_400_the_route_does_not_answer_with_then_it_is_a_response_error() {
    for status in [
        StatusCode::CREATED,
        StatusCode::NO_CONTENT,
        StatusCode::FOUND,
    ] {
        let error = answered(status, r#"{"seq":7}"#).await;
        let Error::Response(response) = &error else {
            panic!("{status}: not a response error: {error:?}")
        };
        assert_eq!(response.status(), status);
        assert_eq!(
            error.to_string(),
            format!(
                "unexpected response to POST /v1/events with status {status}: the route answers with 200 OK"
            )
        );
    }
}

/// Success bodies of an append that section 2 refuses.
const BAD_APPEND_BODIES: &[&str] = &[
    r#"{"seq":0}"#,
    r#"{"seq":-1}"#,
    r#"{"seq":9007199254740992}"#,
    r#"{"seq":7.0}"#,
    r#"{"seq":1e0}"#,
    r#"{"seq":-0}"#,
    r#"{"seq":"7"}"#,
    r#"{"seq":null}"#,
    "{}",
    "[7]",
    "",
    "seq=7",
];

#[tokio::test(start_paused = true)]
async fn given_an_append_answered_200_with_a_body_section_2_refuses_then_it_is_a_response_error() {
    for &body in BAD_APPEND_BODIES {
        let error = answered(StatusCode::OK, body).await;
        let Error::Response(response) = &error else {
            panic!("{body}: not a response error: {error:?}")
        };
        assert_eq!(response.status(), StatusCode::OK, "{body}");
        assert!(
            error
                .to_string()
                .starts_with("unexpected response to POST /v1/events with status 200 OK: "),
            "{error}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_an_append_response_with_fields_the_protocol_does_not_define_or_written_twice_then_they_are_read_leniently()
 {
    for (body, seq) in [
        (r#"{"seq":7,"existing":true}"#, 7),
        (r#"{"seq":7,"seq":9}"#, 9),
        (
            r#"{"note":1,"note":2,"seq":9007199254740991}"#,
            9_007_199_254_740_991,
        ),
    ] {
        let server = Server::start(vec![Step::Reply(StatusCode::OK, body)]).await;
        let appended = server
            .client()
            .add_event(EventParams::new("delivery", "delivery-1", acme_quote()))
            .await
            .unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(appended.get(), seq, "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_stored_sequence_below_1_then_there_is_no_existing_sequence() {
    for body in [
        r#"{"error":{"kind":"event_already_exists","message":"repeated in the batch","sequence":0,"position":1}}"#,
        r#"{"error":{"kind":"idempotency_conflict","message":"repeated in the batch","sequence":0,"reason":"payload differs","position":1}}"#,
        r#"{"error":{"kind":"event_already_exists","message":"exists","sequence":-3}}"#,
    ] {
        let error = answered(StatusCode::CONFLICT, body).await;
        assert!(matches!(error, Error::Refused(_)), "{body}: {error:?}");
        assert_eq!(error.existing_seq(), None, "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_an_error_that_is_not_a_refusal_then_there_is_no_existing_sequence() {
    let error = answered(StatusCode::BAD_GATEWAY, "<html>bad gateway</html>").await;
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert_eq!(error.existing_seq(), None);
}
