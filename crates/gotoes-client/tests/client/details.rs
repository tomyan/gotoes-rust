//! The `gotoes` types of Go's errors read back from an error body
//! (`PROTOCOL.md` section 10; slice B2, `TIDY.md` "2026-12-05, slice B1"
//! items 12 and 13): what `StoreError::detail`, `conflict_reason` and
//! `batch_position` give for each kind. Go's `eventclient` builds its
//! conflict error from the body (`internal/eventclient/client.go:94-98`);
//! there is no Go test of it.

use gotoes::{
    EventAlreadyExists, EventNotFound, EventParams, EventStore, IdempotencyConflict,
    IdempotencyConflictReason, NotSupported, ReplicaBehind, SequenceNotCommitted, StoreError,
    StoreErrorDetail, StoreErrorKind,
};
use gotoes_client::Error;
use http::StatusCode;

use crate::support::{Server, Step};
use crate::{acme_quote, seq};

/// Appends a quote to a server that answers `status` with an error body
/// holding `fields`.
async fn refused(status: u16, fields: &str) -> Error {
    let body = format!(r#"{{"error":{{{fields},"message":"quote-1 refused"}}}}"#);
    let status = StatusCode::from_u16(status).expect("a status");
    let server = Server::start(vec![Step::Reply(status, Box::leak(body.into_boxed_str()))]).await;
    let params = EventParams::new("delivery", "delivery-1", acme_quote()).with_id("quote-1");
    server
        .client()
        .add_event(params)
        .await
        .expect_err("refused")
}

/// Asserts that a body of `status` with `fields` comes back with
/// `expected` as its detail, through the client's error and its refusal.
async fn assert_detail(status: u16, fields: &str, expected: StoreErrorDetail<'_>) {
    let error = refused(status, fields).await;
    assert_eq!(error.detail(), Some(expected), "{fields}");
    let Error::Refused(refusal) = &error else {
        panic!("{fields}: not a refusal")
    };
    assert_eq!(refusal.detail(), Some(expected), "{fields}");
}

#[tokio::test(start_paused = true)]
async fn given_an_existing_event_or_a_conflict_then_the_detail_holds_the_bodys_fields() {
    let exists = EventAlreadyExists::new(Some(seq(7)));
    let body = r#""kind":"event_already_exists","sequence":7"#;
    assert_detail(409, body, StoreErrorDetail::EventAlreadyExists(&exists)).await;
    let conflict =
        IdempotencyConflict::new(Some(seq(7)), IdempotencyConflictReason::PayloadDiffers);
    let body = r#""kind":"idempotency_conflict","sequence":7,"reason":"payload differs""#;
    assert_detail(409, body, StoreErrorDetail::IdempotencyConflict(&conflict)).await;
}

#[tokio::test(start_paused = true)]
async fn given_an_event_not_found_or_not_supported_then_the_detail_holds_the_bodys_fields() {
    let missing = EventNotFound::new(seq(42));
    let body = r#""kind":"event_not_found","sequence":42"#;
    assert_detail(404, body, StoreErrorDetail::EventNotFound(&missing)).await;
    let unsupported = NotSupported::new("AddEventBatch");
    let body = r#""kind":"not_supported","operation":"AddEventBatch""#;
    assert_detail(501, body, StoreErrorDetail::NotSupported(&unsupported)).await;
}

#[tokio::test(start_paused = true)]
async fn given_a_read_refused_then_the_detail_holds_the_bodys_sequences() {
    let ahead = SequenceNotCommitted::new(seq(9), Some(seq(7)));
    let body = r#""kind":"sequence_not_committed","wanted":9,"highest":7"#;
    assert_detail(409, body, StoreErrorDetail::SequenceNotCommitted(&ahead)).await;
    let behind = ReplicaBehind::new("replica-1", seq(9), Some(seq(7)));
    let body = r#""kind":"replica_behind","endpoint":"replica-1","wanted":9,"reached":7"#;
    assert_detail(503, body, StoreErrorDetail::ReplicaBehind(&behind)).await;
}

#[tokio::test(start_paused = true)]
async fn given_0_for_a_duplicates_sequence_then_it_is_none() {
    let exists = EventAlreadyExists::new(None);
    let body = r#""kind":"event_already_exists","sequence":0,"position":1"#;
    assert_detail(409, body, StoreErrorDetail::EventAlreadyExists(&exists)).await;
    let conflict = IdempotencyConflict::new(None, IdempotencyConflictReason::SchemaTypeDiffers);
    let body = r#""kind":"idempotency_conflict","sequence":0,"reason":"schema type differs""#;
    assert_detail(409, body, StoreErrorDetail::IdempotencyConflict(&conflict)).await;
    assert_eq!(refused(409, body).await.existing_seq(), None);
}

#[tokio::test(start_paused = true)]
async fn given_0_for_a_highest_or_reached_sequence_then_it_is_none() {
    let ahead = SequenceNotCommitted::new(seq(1), None);
    let body = r#""kind":"sequence_not_committed","wanted":1,"highest":0"#;
    assert_detail(409, body, StoreErrorDetail::SequenceNotCommitted(&ahead)).await;
    let behind = ReplicaBehind::new("replica-1", seq(3), None);
    let body = r#""kind":"replica_behind","endpoint":"replica-1","wanted":3,"reached":0"#;
    assert_detail(503, body, StoreErrorDetail::ReplicaBehind(&behind)).await;
}

/// Bodies whose values the `gotoes` type of their kind cannot hold, with
/// that kind.
const UNHELD: [(u16, &str, StoreErrorKind); 9] = [
    (
        409,
        r#""kind":"event_already_exists","sequence":-1"#,
        StoreErrorKind::EventAlreadyExists,
    ),
    (
        409,
        r#""kind":"idempotency_conflict","sequence":-1,"reason":"payload differs""#,
        StoreErrorKind::IdempotencyConflict,
    ),
    (
        409,
        r#""kind":"idempotency_conflict","sequence":7,"reason":"carrier differs""#,
        StoreErrorKind::IdempotencyConflict,
    ),
    (
        404,
        r#""kind":"event_not_found","sequence":0"#,
        StoreErrorKind::EventNotFound,
    ),
    (
        409,
        r#""kind":"sequence_not_committed","wanted":0,"highest":0"#,
        StoreErrorKind::SequenceNotCommitted,
    ),
    (
        409,
        r#""kind":"sequence_not_committed","wanted":4,"highest":-1"#,
        StoreErrorKind::SequenceNotCommitted,
    ),
    (
        503,
        r#""kind":"replica_behind","endpoint":"r","wanted":-3,"reached":0"#,
        StoreErrorKind::ReplicaBehind,
    ),
    (
        503,
        r#""kind":"replica_behind","endpoint":"r","wanted":3,"reached":-1"#,
        StoreErrorKind::ReplicaBehind,
    ),
    (500, r#""kind":"internal""#, StoreErrorKind::Other),
];

#[tokio::test(start_paused = true)]
async fn given_a_value_the_type_cannot_hold_then_there_is_no_detail_and_the_kind_stays() {
    for (status, fields, kind) in UNHELD {
        let error = refused(status, fields).await;
        assert_eq!(error.detail(), None, "{fields}");
        assert_eq!(error.kind(), kind, "{fields}");
    }
}

// The cold review of slice B2: the reason is read from the body, so a
// conflict whose sequence the type cannot hold still gives its known
// reason, and one with another reason gives none.
#[tokio::test(start_paused = true)]
async fn given_a_conflict_whose_detail_cannot_be_held_then_only_a_known_reason_is_given() {
    let below = r#""kind":"idempotency_conflict","sequence":-1,"reason":"payload differs""#;
    let error = refused(409, below).await;
    assert_eq!(error.detail(), None);
    assert_eq!(
        error.conflict_reason(),
        Some(IdempotencyConflictReason::PayloadDiffers)
    );
    let other = r#""kind":"idempotency_conflict","sequence":7,"reason":"carrier differs""#;
    assert_eq!(refused(409, other).await.conflict_reason(), None);
    assert_eq!(
        refused(500, r#""kind":"internal""#).await.conflict_reason(),
        None
    );
}

// The rows review of slice B2: a conflict whose reason is not one of Go's
// two still gives its sequence, as Go's client does.
#[tokio::test(start_paused = true)]
async fn given_a_conflict_with_another_reason_then_its_sequence_is_still_given() {
    let error = refused(
        409,
        r#""kind":"idempotency_conflict","sequence":7,"reason":"carrier differs""#,
    )
    .await;
    assert_eq!(error.existing_seq(), Some(seq(7)));
    assert_eq!(error.conflict_reason(), None);
}

#[tokio::test(start_paused = true)]
async fn given_a_conflict_then_its_reason_and_position_are_given() {
    let error = refused(
        409,
        r#""kind":"idempotency_conflict","sequence":7,"reason":"schema type differs","position":2"#,
    )
    .await;
    assert_eq!(
        error.conflict_reason(),
        Some(IdempotencyConflictReason::SchemaTypeDiffers)
    );
    assert_eq!(error.batch_position(), Some(2));
}

#[tokio::test(start_paused = true)]
async fn given_each_kind_with_a_position_then_it_is_the_batch_position() {
    let cases = [
        (400, r#""kind":"invalid_seq_ref","position":3"#, Some(3)),
        (
            409,
            r#""kind":"event_already_exists","sequence":7,"position":4"#,
            Some(4),
        ),
        (409, r#""kind":"event_already_exists","sequence":7"#, None),
        (
            409,
            r#""kind":"idempotency_conflict","sequence":7,"reason":"payload differs","position":0"#,
            Some(0),
        ),
        (
            409,
            r#""kind":"idempotency_conflict","sequence":7,"reason":"payload differs""#,
            None,
        ),
        (400, r#""kind":"reserved_key""#, None),
    ];
    for (status, fields, position) in cases {
        let error = refused(status, fields).await;
        assert_eq!(error.batch_position(), position, "{fields}");
    }
}
