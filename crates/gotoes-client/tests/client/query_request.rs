//! The request of `POST /v1/events/query` (`PROTOCOL.md` section 6): how
//! the client writes filters and options, and what it refuses to send.

use std::num::NonZeroU32;
use std::time::Duration;

use futures_core::FusedStream;
use gotoes::{
    Delivery, Filter, HistoricalRead, Owners, QueryOptions, Start, StoreError, StoreErrorKind,
};
use gotoes_client::{Error, UnsupportedReason};
use serde_json::{Value, json};
use time::macros::datetime;

use crate::historical_support::{answering, answering_lines, line, query};
use crate::seq;
use crate::support::next_item;

/// The body sent for `filters` and `options`. The start line carries an
/// empty window, which a query with `latest_n` must have (slice Q2), and a
/// `from_time`, which a query from a time must have (slice R1); any other
/// query leaves them unread.
async fn sent(filters: Vec<Filter>, options: QueryOptions) -> Value {
    let server = answering_lines(vec![
        line(r#"{"start":{"after":0,"window":{"count":0},"from_time":"2026-11-29T10:15:30Z"}}"#),
        line(r#"{"done":true}"#),
    ])
    .await;
    let mut stream = query(&server, filters, options).await;
    assert!(next_item(&mut stream).await.is_none());
    serde_json::from_slice(&server.only().body).expect("JSON")
}

#[tokio::test(start_paused = true)]
async fn given_each_field_of_a_filter_then_it_is_written_as_section_6_names_it() {
    let every = Filter::default()
        .with_owners(Owners::Only(vec![
            "carrier:acme".to_owned(),
            "*".to_owned(),
        ]))
        .with_namespace("quotes")
        .with_schema_types(["quote_received_v1", "quote_withdrawn_v1"])
        .with_aggregate_type("")
        .with_aggregate_ids(["delivery-1"]);
    let body = sent(vec![every, Filter::default()], QueryOptions::default()).await;
    assert_eq!(
        body["filters"],
        json!([
            {"owners": ["carrier:acme", "*"], "namespace": "quotes",
             "schema_types": ["quote_received_v1", "quote_withdrawn_v1"],
             "aggregate_type": "", "aggregate_ids": ["delivery-1"]},
            {}
        ])
    );
    assert_eq!(
        sent(Vec::new(), QueryOptions::default()).await,
        json!({"filters": [], "options": {}})
    );
}

/// Each start, and the options that write it.
fn starts() -> Vec<(Start, Value)> {
    let latest = NonZeroU32::new(7).expect("not zero");
    vec![
        (Start::Beginning, json!({})),
        (Start::AfterSeq(seq(41)), json!({"since_sequence": 41})),
        (
            Start::Time(datetime!(2026-11-29 12:15:30.5 +02:00)),
            json!({"from_time": "2026-11-29T10:15:30.5Z"}),
        ),
        (
            Start::Interval(Duration::from_secs(90)),
            json!({"from_interval_ms": 90_000}),
        ),
        (
            Start::Interval(Duration::from_micros(1500)),
            json!({"from_interval_ms": 2}),
        ),
        (
            Start::Interval(Duration::from_nanos(1)),
            json!({"from_interval_ms": 1}),
        ),
        (
            Start::Interval(Duration::ZERO),
            json!({"from_interval_ms": 0}),
        ),
        (
            Start::Interval(Duration::MAX),
            json!({"from_interval_ms": i64::MAX}),
        ),
        (Start::Now, json!({"from_now": true})),
        (
            Start::LatestOfSchemaType("quote_requested_v1".to_owned()),
            json!({"from_latest_schema_type": "quote_requested_v1"}),
        ),
        (Start::LatestN(latest), json!({"latest_n": 7})),
    ]
}

#[tokio::test(start_paused = true)]
async fn given_each_start_then_its_option_is_written() {
    for (start, options) in starts() {
        let body = sent(
            Vec::new(),
            QueryOptions::default().with_start(start.clone()),
        )
        .await;
        assert_eq!(body["options"], options, "{start:?}");
    }
}

// Go: TestQueryEvents_GivenFromPrimary_ThenNextReturnsNotSupportedNamingTheOption
// and TestQueryEvents_GivenAtLeastSequence_... (unsupported_test.go): Go's
// eventclient refused both; section 6 carries them, so they are sent.
#[tokio::test(start_paused = true)]
async fn given_a_historical_read_from_the_primary_at_least_a_sequence_then_both_are_written() {
    let read = HistoricalRead::default()
        .with_from_primary(true)
        .with_at_least(seq(3));
    let options = QueryOptions::default()
        .with_delivery(Delivery::Historical(read))
        .with_to_seq(seq(90));
    let body = sent(Vec::new(), options).await;
    assert_eq!(
        body["options"],
        json!({"from_primary": true, "at_least_sequence": 3, "to_sequence": 90})
    );
    let only_at_least = Delivery::Historical(HistoricalRead::default().with_at_least(seq(3)));
    let body = sent(
        Vec::new(),
        QueryOptions::default().with_delivery(only_at_least),
    )
    .await;
    assert_eq!(body["options"], json!({"at_least_sequence": 3}));
}

fn assert_unsupported(error: &Error, reason: UnsupportedReason, text: &str) {
    assert_eq!(error.kind(), StoreErrorKind::NotSupported);
    assert_eq!(error.to_string(), text);
    let Error::NotSupported(unsupported) = error else {
        panic!("not NotSupported: {error:?}")
    };
    assert_eq!(unsupported.reason(), reason);
    // Slice B2: Go's `ErrNotSupported`, with the operation the text names.
    let operation = text.strip_suffix(" is not supported").expect("Go's form");
    let Some(gotoes::StoreErrorDetail::NotSupported(detail)) = error.detail() else {
        panic!("no detail: {error:?}")
    };
    assert_eq!(detail.operation, operation);
    assert_eq!(detail.to_string(), text);
}

/// A filter whose namespace is `Some("")`.
fn empty_namespace() -> Filter {
    let mut filter = Filter::default();
    filter.namespace = Some(String::new());
    filter
}

#[tokio::test(start_paused = true)]
async fn given_a_filter_the_wire_cannot_carry_then_it_is_not_supported_and_nothing_is_sent() {
    let server = answering(vec![line(r#"{"done":true}"#)]).await;
    let table = [
        (
            vec![
                Filter::default(),
                Filter::default().with_owners(Owners::Only(Vec::new())),
            ],
            UnsupportedReason::NoOwners { filter: 1 },
            "a filter listing no owners (filter 1) is not supported",
        ),
        (
            vec![empty_namespace()],
            UnsupportedReason::EmptyNamespace { filter: 0 },
            "a filter whose namespace is empty (filter 0) is not supported",
        ),
        (
            vec![Filter::default(), Filter::default(), empty_namespace()],
            UnsupportedReason::EmptyNamespace { filter: 2 },
            "a filter whose namespace is empty (filter 2) is not supported",
        ),
    ];
    for (filters, reason, text) in table {
        let mut stream = query(&server, filters, QueryOptions::default()).await;
        for _ in 0..2 {
            let error = next_item(&mut stream)
                .await
                .expect("an item")
                .expect_err(text);
            assert_unsupported(&error, reason, text);
        }
        assert!(!stream.is_terminated());
    }
    assert!(server.received().is_empty());
}

#[tokio::test(start_paused = true)]
async fn given_a_start_time_rfc_3339_cannot_write_then_it_is_an_encode_error() {
    let server = answering(vec![line(r#"{"done":true}"#)]).await;
    let options = QueryOptions::default().with_start(Start::Time(datetime!(-0001-01-01 0:00 UTC)));
    let mut stream = query(&server, Vec::new(), options).await;
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("a year below 0");
    assert!(matches!(error, Error::Encode(_)), "{error:?}");
    assert!(server.received().is_empty());
}

#[tokio::test(start_paused = true)]
async fn given_a_start_time_after_9999_in_utc_then_it_is_an_encode_error() {
    let server = answering(vec![line(r#"{"done":true}"#)]).await;
    for time in [
        datetime!(9999-12-31 23:00 -05:00),
        datetime!(9999-12-31 23:59:59.999999999 -00:00:01),
    ] {
        let options = QueryOptions::default().with_start(Start::Time(time));
        let mut stream = query(&server, Vec::new(), options).await;
        let error = next_item(&mut stream)
            .await
            .expect("an item")
            .expect_err("after 9999 in UTC");
        assert!(matches!(error, Error::Encode(_)), "{time}: {error:?}");
    }
    let latest = datetime!(9999-12-31 23:59:59.999999999 UTC);
    let body = sent(
        Vec::new(),
        QueryOptions::default().with_start(Start::Time(latest)),
    )
    .await;
    assert_eq!(
        body["options"],
        json!({"from_time": "9999-12-31T23:59:59.999999999Z"})
    );
    assert!(server.received().is_empty());
}
