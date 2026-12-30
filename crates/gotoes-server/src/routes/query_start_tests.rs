//! The start line of `POST /v1/events/query` and the window of a
//! `latest_n` query on it and on the stream route's start frame
//! (`PROTOCOL.md` sections 6 and 7; `MAPPING.md`, slice Q2). No Go test:
//! Go's handlers write neither (`GO-FINDINGS.md` 31). Each case is new.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use gotoes::{Seq, StartWindow, StoreErrorKind, WindowEnd};
use gotoes_protocol::MAX_SEQUENCE;
use http::{Method, StatusCode};
use serde_json::{Value, json};

use super::authorised_support_tests::{FeedOrigin, OwnMapped, OwnScope, Redacting};
use super::authorised_support_tests::{authorised_router, send_as};
use super::query_tests::all_lines;
use super::scripted_tests::{Starts, starting, stream_event};
use super::stream::support_tests::{Spy, Spying, stream};
use super::support_tests::{Answer, post, quote, serve};

/// The router over a memory store holding three quotes.
async fn three_quotes() -> axum::Router {
    let (_, router) = serve();
    for (id, price) in [("q1", "1.00"), ("q2", "2.00"), ("q3", "3.00")] {
        let appended = post(&router, "/v1/events", quote(id, price)).await;
        assert_eq!(appended.status, StatusCode::OK);
    }
    router
}

/// The start line of the query `body`, and the sequences of its events.
async fn start_and_seqs(router: &axum::Router, body: &str) -> (Value, Vec<i64>) {
    let answer = post(router, "/v1/events/query", body.to_owned()).await;
    start_and_seqs_of(&answer)
}

fn start_and_seqs_of(answer: &Answer) -> (Value, Vec<i64>) {
    let lines = all_lines(answer);
    assert_eq!(
        lines.last(),
        Some(&json!({"done": true})),
        "{}",
        answer.text()
    );
    let seqs = lines[1..]
        .iter()
        .filter_map(|line| line["event"]["metadata"]["seq"].as_i64())
        .collect();
    (lines[0].clone(), seqs)
}

/// The window of the events `first` to `last`, `created` as the store
/// wrote each, read from its event line.
fn window(count: u32, first: &Value, last: &Value) -> Value {
    json!({"count": count, "first": first, "last": last})
}

// Changed (founder decision 92): a start by time writes the time it
// starts from, and one by the latest event of a schema type the sequence
// below that event.
#[tokio::test]
async fn given_each_start_then_the_start_line_says_where_the_query_starts() {
    let router = three_quotes().await;
    let table = [
        ("{}", json!({"after": 0})),
        (r#"{"options": {"since_sequence": 2}}"#, json!({"after": 2})),
        (r#"{"options": {"from_now": true}}"#, json!({"after": 3})),
        (
            r#"{"options": {"from_time": "2026-01-01T00:00:00Z"}}"#,
            json!({"after": null, "from_time": "2026-01-01T00:00:00Z"}),
        ),
        (
            r#"{"options": {"from_latest_schema_type": "quote_received_v1"}}"#,
            json!({"after": 2}),
        ),
    ];
    for (body, expected) in table {
        let (start, _) = start_and_seqs(&router, body).await;
        assert_eq!(start, json!({"start": expected}), "{body}");
    }
}

// New (founder decision 92): a start by interval writes the store's
// clock, when the query was made, less the interval.
#[tokio::test]
async fn given_a_start_by_interval_then_the_start_line_has_the_time_it_starts_from() {
    let router = three_quotes().await;
    let minute = time::Duration::minutes(1);
    let earliest = time::OffsetDateTime::now_utc() - minute;
    let body = r#"{"options": {"from_interval_ms": 60000}}"#;
    let (start, _) = start_and_seqs(&router, body).await;
    let latest = time::OffsetDateTime::now_utc() - minute;
    assert_eq!(start["start"]["after"], Value::Null);
    let text = start["start"]["from_time"].as_str().expect("a from_time");
    let from = time::OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339)
        .expect("an RFC 3339 time");
    assert!(
        earliest <= from && from <= latest,
        "{from} from {earliest} to {latest}"
    );
}

#[tokio::test]
async fn given_latest_n_then_the_start_line_carries_the_window_of_what_is_sent() {
    let router = three_quotes().await;
    let answer = post(&router, "/v1/events/query", "{}").await;
    let lines = all_lines(&answer);
    let ends: Vec<Value> = lines[1..4]
        .iter()
        .map(|line| {
            let metadata = &line["event"]["metadata"];
            json!({"seq": metadata["seq"], "created": metadata["created"]})
        })
        .collect();
    let table = [
        (
            r#"{"latest_n": 2}"#,
            1,
            window(2, &ends[1], &ends[2]),
            vec![2, 3],
        ),
        (
            r#"{"latest_n": 5}"#,
            0,
            window(3, &ends[0], &ends[2]),
            vec![1, 2, 3],
        ),
        (
            r#"{"latest_n": 2, "limit": 1}"#,
            1,
            window(1, &ends[1], &ends[1]),
            vec![2],
        ),
    ];
    for (options, after, expected, seqs) in table {
        let body = format!(r#"{{"options": {options}}}"#);
        let (start, sent) = start_and_seqs(&router, &body).await;
        assert_eq!(
            start,
            json!({"start": {"after": after, "window": expected}}),
            "{options}"
        );
        assert_eq!(sent, seqs, "{options}");
    }
}

// Changed (founder decision 94): with none matching, the start is the
// highest sequence, as `from_now` writes it.
#[tokio::test]
async fn given_latest_n_and_no_event_matching_then_the_window_is_empty() {
    let router = three_quotes().await;
    let none = r#"{"filters": [{"namespace": "elsewhere"}], "options": {"latest_n": 2}}"#;
    let (start, sent) = start_and_seqs(&router, none).await;
    assert_eq!(
        start,
        json!({"start": {"after": 3, "window": {"count": 0}}})
    );
    assert!(sent.is_empty());
}

#[tokio::test]
async fn given_a_start_or_window_the_store_refuses_then_it_is_the_error_response() {
    let closed = Starts {
        after_refused: Some(StoreErrorKind::StoreClosed),
        ..Starts::default()
    };
    let window_closed = Starts {
        window_refused: Some(StoreErrorKind::StoreClosed),
        ..Starts::default()
    };
    for starts in [closed, window_closed] {
        let router = starting(vec![Ok(stream_event(1))], starts);
        let answer = post(&router, "/v1/events/query", "{}").await;
        answer.error("store_closed", StatusCode::SERVICE_UNAVAILABLE);
    }
}

fn end(seq: i64) -> WindowEnd {
    WindowEnd {
        seq: Seq::try_from(seq).expect("a sequence"),
        created: time::OffsetDateTime::UNIX_EPOCH,
    }
}

/// Streams that start, or whose window ends, above the protocol's
/// highest sequence.
fn above_the_highest() -> [Starts; 2] {
    let too_large = Seq::try_from(MAX_SEQUENCE + 1).expect("a sequence");
    let window = StartWindow::Events {
        count: NonZeroU32::MIN,
        first: end(MAX_SEQUENCE + 1),
        last: end(MAX_SEQUENCE + 1),
    };
    [
        Starts {
            after: Some(too_large),
            ..Starts::default()
        },
        Starts {
            window: Some(window),
            ..Starts::default()
        },
    ]
}

#[tokio::test]
async fn given_a_start_or_window_above_the_highest_sequence_then_it_is_internal() {
    for starts in above_the_highest() {
        let router = starting(vec![Ok(stream_event(1))], starts);
        let answer = post(&router, "/v1/events/query", "{}").await;
        let error = answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
        let message = error["message"].as_str().expect("a message");
        assert!(
            message.contains("above the protocol's highest"),
            "{message}"
        );
    }
}

#[tokio::test]
async fn given_a_start_or_window_refused_or_too_large_on_the_stream_route_then_it_is_gotoes_error()
{
    let refused = Starts {
        window_refused: Some(StoreErrorKind::StoreClosed),
        ..Starts::default()
    };
    let [after, window] = above_the_highest();
    for (starts, kind) in [
        (refused, "store_closed"),
        (after, "internal"),
        (window, "internal"),
    ] {
        let router = starting(vec![Ok(stream_event(1))], starts);
        let mut opened = stream(&router, r#"{"options": {"latest_n": 1}}"#, None).await;
        let frame = opened.frame().await.expect("a frame");
        assert!(frame.starts_with("event: gotoes.error\n"), "{frame}");
        assert!(frame.contains(&format!(r#""kind":"{kind}""#)), "{frame}");
    }
}

/// The router over `store` with the carrier's own events through
/// `filter_map`.
fn mapped(store: &Arc<Spy>, filter_map: Redacting) -> axum::Router {
    let resolved = Arc::new(AtomicUsize::new(0));
    let scope = OwnMapped {
        filter_map,
        resolved,
    };
    authorised_router(store, scope, OwnScope, FeedOrigin)
}

async fn mapped_query(router: &axum::Router, body: &str) -> Answer {
    send_as(
        router,
        Method::POST,
        "/v1/events/query",
        Some("north"),
        body.to_owned(),
    )
    .await
}

/// North's three quotes, 2 to 4, after one of another carrier.
async fn norths_quotes() -> Arc<Spy> {
    let store = Spy::started();
    store.quote("south", "private").await;
    for carrier in ["one", "two", "three"] {
        store.quote("north", carrier).await;
    }
    store
}

// With a filter/map, the window counts the events it passes, within the
// request's limit, and those events are sent.
#[tokio::test]
async fn given_a_filter_map_then_the_window_counts_the_events_it_passes_within_the_limit() {
    let store = norths_quotes().await;
    let drop_three = Redacting {
        drop: Some(3),
        fail: None,
    };
    let router = mapped(&store, drop_three);
    let table = [
        (r#"{"latest_n": 2}"#, vec![4]),
        (r#"{"latest_n": 3}"#, vec![2, 4]),
        (r#"{"latest_n": 3, "limit": 1}"#, vec![2]),
    ];
    for (options, seqs) in table {
        let answer = mapped_query(&router, &format!(r#"{{"options": {options}}}"#)).await;
        let (start, sent) = start_and_seqs_of(&answer);
        let window = &start["start"]["window"];
        assert_eq!(sent, seqs, "{options}");
        assert_eq!(window["count"], seqs.len(), "{options}: {window}");
        assert_eq!(window["first"]["seq"], seqs[0], "{options}: {window}");
        assert_eq!(
            window["last"]["seq"],
            seqs[seqs.len() - 1],
            "{options}: {window}"
        );
    }
}

// The filter/map's failure while the window is read is found before the
// 200: it is the error response.
#[tokio::test]
async fn given_a_filter_map_that_fails_within_the_window_then_it_is_the_error_response() {
    let store = norths_quotes().await;
    let fail_on_four = Redacting {
        drop: None,
        fail: Some(4),
    };
    let router = mapped(&store, fail_on_four);
    let answer = mapped_query(&router, r#"{"options": {"latest_n": 3}}"#).await;
    let error = answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        error["message"],
        "event filter/map failed: the quote cannot be shown"
    );
}

// A start by time or by interval writes `after` null, whatever the store
// reports (adversary, slice Q2, V11; the stream route's start frame has
// the same rule).
#[tokio::test]
async fn given_a_start_with_no_sequence_then_the_start_line_has_no_after_whatever_the_store_reports()
 {
    let starts = Starts {
        after: Some(Seq::try_from(7).expect("a sequence")),
        ..Starts::default()
    };
    for options in [
        r#"{"from_time": "2026-01-01T00:00:00Z"}"#,
        r#"{"from_interval_ms": 60000}"#,
    ] {
        let router = starting(vec![Ok(stream_event(1))], starts);
        let body = format!(r#"{{"options": {options}}}"#);
        let (start, _) = start_and_seqs(&router, &body).await;
        assert_eq!(start, json!({"start": {"after": null}}), "{options}");
    }
}

// Changed (founder decision 103, slice LB1; was "no `after`" under
// decision 92): a start by schema type writes the sequence the store
// reports for every filter list, as one sequence below the one boundary
// resumes it.
#[tokio::test]
async fn given_a_start_by_schema_type_with_any_filters_then_the_start_line_has_the_after_the_store_reports()
 {
    let starts = Starts {
        after: Some(Seq::try_from(7).expect("a sequence")),
        ..Starts::default()
    };
    for options in [
        r#"{"from_latest_schema_type": "quote_received_v1"}, "filters": [{}, {}]"#,
        r#"{"from_latest_schema_type": "quote_received_v1"},
            "filters": [{"schema_types": ["quote_withdrawn_v1"]}]"#,
    ] {
        let router = starting(vec![Ok(stream_event(8))], starts);
        let body = format!(r#"{{"options": {options}}}"#);
        let (start, _) = start_and_seqs(&router, &body).await;
        assert_eq!(start, json!({"start": {"after": 7}}), "{options}");
    }
}

// New (founder decision 92; `reviews/R1/adversary.md` S2), changed
// (founder decision 103, slice LB1): a `from_latest_schema_type` query
// starts one below the boundary of the filters the read scope leaves,
// narrowed to one filter or to two.
#[tokio::test]
async fn given_a_read_scope_that_narrows_the_filters_then_the_start_is_below_the_boundary_of_what_it_leaves()
 {
    let owned = |owner: &str| {
        gotoes::Filter::default().with_owners(gotoes::Owners::Only(vec![owner.to_owned()]))
    };
    let store = Spy::started();
    store.quote("o", "acme").await;
    store.quote("o", "north").await;
    let body = r#"{"options": {"from_latest_schema_type": "quote_received_v1"}}"#;
    for (grant, after, frame) in [
        (vec![owned("o")], json!(1), "id: 1\n\n"),
        (vec![owned("o"), owned("p")], json!(1), "id: 1\n\n"),
    ] {
        let router = authorised_router(
            &store,
            super::authorised_support_tests::Granting(grant),
            OwnScope,
            FeedOrigin,
        );
        let answer = send_as(&router, Method::POST, "/v1/events/query", Some("o"), body).await;
        let (start, sent) = start_and_seqs_of(&answer);
        assert_eq!(start, json!({"start": {"after": after}}), "{frame:?}");
        assert_eq!(sent, vec![2], "{frame:?}");
        let mut opened =
            super::stream::support_tests::stream_as(&router, body, None, Some("o")).await;
        assert_eq!(opened.frame().await.as_deref(), Some(frame));
    }
}
