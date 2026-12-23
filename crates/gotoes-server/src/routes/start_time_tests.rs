//! The time a stream from a time or an interval starts from, on the query
//! route's start line and the stream route's start frame (founder decision
//! 92; `MAPPING.md`, slice R1): how a time is written, and a store that
//! refuses it. No Go test: Go writes neither. Each case is new.

use gotoes::StoreErrorKind;
use http::StatusCode;
use serde_json::json;
use time::OffsetDateTime;

use super::query_tests::all_lines;
use super::scripted_tests::{Starts, starting, stream_event};
use super::stream::support_tests::{Spy, Spying, stream};
use super::support_tests::post;

/// 0000-01-01T00:00:00Z, the earliest time RFC 3339 writes.
const YEAR_ZERO: i64 = -62_167_219_200;

fn at(unix: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(unix).expect("a time")
}

/// A router whose store starts every stream from `time`.
fn starting_at(time: OffsetDateTime) -> axum::Router {
    let starts = Starts {
        time: Some(time),
        ..Starts::default()
    };
    starting(vec![Ok(stream_event(1))], starts)
}

const FROM_INTERVAL: &str = r#"{"options": {"from_interval_ms": 60000}}"#;

// New (rows review finding 4; `TIDY.md` "2026-12-23, slice R1" item 5): a
// time before year 0 is written as 0000-01-01T00:00:00Z; that time and any
// later one are written as they are, in UTC.
#[tokio::test]
async fn given_a_start_time_before_and_after_year_0_then_each_route_writes_it_from_year_0() {
    let offset = time::macros::datetime!(2026-12-23 11:20:00.5 +01:00);
    let cases = [
        (at(YEAR_ZERO - 1), "0000-01-01T00:00:00Z"),
        (at(YEAR_ZERO - 86_400 * 400), "0000-01-01T00:00:00Z"),
        (at(YEAR_ZERO), "0000-01-01T00:00:00Z"),
        (at(YEAR_ZERO + 1), "0000-01-01T00:00:01Z"),
        (at(-62_135_596_800), "0001-01-01T00:00:00Z"),
        (offset, "2026-12-23T10:20:00.5Z"),
    ];
    for (time, written) in cases {
        let answer = post(
            &starting_at(time),
            "/v1/events/query",
            FROM_INTERVAL.to_owned(),
        )
        .await;
        assert_eq!(answer.status, StatusCode::OK, "{time}");
        let start = all_lines(&answer)[0].clone();
        assert_eq!(
            start,
            json!({"start": {"after": null, "from_time": written}}),
            "{time}"
        );
        let mut opened = stream(&starting_at(time), FROM_INTERVAL, None).await;
        let frame = opened.frame().await.expect("a start frame");
        assert_eq!(
            frame,
            format!("id:\ndata: {{\"from_time\":\"{written}\"}}\n\n"),
            "{time}"
        );
    }
}

// New: a start time the store refuses is the error response on the query
// route, before the 200, and `gotoes.error` on the stream route, in place
// of the start frame.
#[tokio::test]
async fn given_a_start_time_the_store_refuses_then_it_is_the_error_on_each_route() {
    let refused = Starts {
        time_refused: Some(StoreErrorKind::StoreClosed),
        ..Starts::default()
    };
    let router = starting(vec![Ok(stream_event(1))], refused);
    let answer = post(&router, "/v1/events/query", FROM_INTERVAL.to_owned()).await;
    answer.error("store_closed", StatusCode::SERVICE_UNAVAILABLE);

    let router = starting(vec![Ok(stream_event(1))], refused);
    let mut opened = stream(&router, FROM_INTERVAL, None).await;
    let frame = opened.frame().await.expect("a frame");
    assert!(frame.starts_with("event: gotoes.error\n"), "{frame}");
    assert!(frame.contains(r#""kind":"store_closed""#), "{frame}");
    assert_eq!(opened.frame().await, None);
}

// New (`reviews/R1/adversary.md` S3 and S4): on a memory store, the
// longest interval reaches before year 0 and is written as
// 0000-01-01T00:00:00Z, and a time in 1900 is written back as sent.
#[tokio::test]
async fn given_the_longest_interval_or_a_time_in_1900_then_each_route_writes_its_start_time() {
    let spy = Spy::started();
    let router = super::stream::support_tests::router(&spy, crate::StreamSettings::default());
    let cases = [
        (
            r#"{"options": {"from_interval_ms": 18446744073709551615}}"#,
            "0000-01-01T00:00:00Z",
        ),
        (
            r#"{"options": {"from_time": "1900-01-01T00:00:00Z"}}"#,
            "1900-01-01T00:00:00Z",
        ),
    ];
    for (body, written) in cases {
        let answer = post(&router, "/v1/events/query", body.to_owned()).await;
        assert_eq!(
            all_lines(&answer)[0],
            json!({"start": {"after": null, "from_time": written}}),
            "{body}"
        );
        let mut opened = stream(&router, body, None).await;
        assert_eq!(
            opened.frame().await.expect("a start frame"),
            format!("id:\ndata: {{\"from_time\":\"{written}\"}}\n\n"),
            "{body}"
        );
    }
}
