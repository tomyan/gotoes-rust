//! The start line of a historical query's response (`PROTOCOL.md` section
//! 6; `MAPPING.md`, slice Q2): read and checked before the query's future
//! completes, its window kept for `QueryStart::window`. No Go test: no Go
//! client reads the NDJSON response (`GO-FINDINGS.md` 31). Each case below
//! is new.

use std::num::NonZeroU32;

use gotoes::{QueryOptions, QueryStart, Start, StartWindow, WindowEnd};
use gotoes_client::Error;
use time::macros::datetime;

use crate::historical_support::{answering_lines, line, query};
use crate::historical_support::{done, event};
use crate::seq;
use crate::support::{Piece, Within, next_item, window_of};

fn latest(n: u32) -> QueryOptions {
    QueryOptions::default().with_start(Start::LatestN(NonZeroU32::new(n).expect("not zero")))
}

/// The error a response of `pieces` to a query with `options` opens with:
/// it must be a malformed response, given by `start_after` and as the
/// stream's item, and not sent again.
async fn opening_error(pieces: Vec<Piece>, options: QueryOptions) -> Error {
    let server = answering_lines(pieces).await;
    let mut stream = query(&server, Vec::new(), options).await;
    let reported = stream.start_after().within().await.expect_err("no start");
    let item = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("an error");
    assert_eq!(item.to_string(), reported.to_string());
    assert_malformed(&item);
    assert_eq!(server.received().len(), 1, "not sent again: {item}");
    item
}

fn assert_malformed(error: &Error) {
    assert!(matches!(error, Error::Response(_)), "{error:?}");
}

/// The window a response whose start line carries `window` gives a query
/// with `options`.
async fn window_read(window: &str, options: QueryOptions) -> Option<StartWindow> {
    let start = format!(r#"{{"start":{{"after":0,"window":{window}}}}}"#);
    let server = answering_lines(vec![line(&start), done()]).await;
    let mut stream = query(&server, Vec::new(), options).await;
    stream.window().within().await.expect("a window")
}

fn end(seq_of: i64) -> WindowEnd {
    WindowEnd {
        seq: seq(seq_of),
        created: datetime!(2026-11-29 10:15:30 UTC),
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_first_line_that_is_not_a_start_line_then_it_is_a_malformed_response() {
    let first_lines = [
        format!(r#"{{"event":{}}}"#, crate::support::event_object(1)),
        r#"{"done":true}"#.to_owned(),
        r#"{"error":{"kind":"internal","message":"the read failed"}}"#.to_owned(),
        "[1]".to_owned(),
        r#"{"start":3}"#.to_owned(),
        r#"{"start":{}}"#.to_owned(),
    ];
    for first in first_lines {
        let error = opening_error(vec![line(&first), done()], QueryOptions::default()).await;
        assert!(error.to_string().contains("start"), "{first}: {error}");
    }
    let error = opening_error(Vec::new(), QueryOptions::default()).await;
    assert!(
        error
            .to_string()
            .ends_with("the response ended before its start line"),
        "{error}"
    );
}

#[tokio::test(start_paused = true)]
async fn given_an_after_that_is_not_null_or_a_sequence_then_it_is_a_malformed_response() {
    for after in ["-1", "1.0", "1e0", "9007199254740992", r#""3""#, "true"] {
        let start = format!(r#"{{"start":{{"after":{after}}}}}"#);
        let error = opening_error(vec![line(&start), done()], QueryOptions::default()).await;
        assert!(
            error
                .to_string()
                .contains("whose after is not null or an integer"),
            "{after}: {error}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_blank_lines_and_fields_not_defined_then_the_start_line_is_read_leniently() {
    let server = answering_lines(vec![
        line(""),
        line("  "),
        line(r#"{"start":{"after":4,"after":9007199254740991,"shard":2},"links":{}}"#),
        event(9_007_199_254_740_991),
        done(),
    ])
    .await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    let start = stream.start_after().within().await.expect("a start");
    assert_eq!(start, Some(seq(9_007_199_254_740_991)));
}

#[tokio::test(start_paused = true)]
async fn given_a_second_start_line_then_it_is_a_malformed_response() {
    let server = answering_lines(vec![
        line(r#"{"start":{"after":0}}"#),
        event(1),
        line(r#"{"start":{"after":1}}"#),
        done(),
    ])
    .await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    assert!(next_item(&mut stream).await.expect("an item").is_ok());
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("a second start line");
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert!(
        error.to_string().ends_with("a second start line"),
        "{error}"
    );
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_then_the_window_of_the_start_line_is_read() {
    assert_eq!(
        window_read(r#"{"count":0}"#, latest(3)).await,
        Some(StartWindow::Empty)
    );
    assert_eq!(
        window_read(r#"{"count":0,"first":null,"last":null}"#, latest(3)).await,
        Some(StartWindow::Empty)
    );
    let events = StartWindow::Events {
        count: NonZeroU32::new(2).expect("not zero"),
        first: end(3),
        last: end(9),
    };
    let window = r#"{"count":5,"count":2,"first":{"seq":3,"created":"2026-11-29T10:15:30Z","shard":1},"last":{"seq":9,"created":"2026-11-29T11:15:30+01:00"},"links":{}}"#;
    assert_eq!(window_read(window, latest(3)).await, Some(events));
    let one = StartWindow::Events {
        count: NonZeroU32::MIN,
        first: end(4),
        last: end(4),
    };
    assert_eq!(window_read(&window_of(4, 4), latest(1)).await, Some(one));
}

#[tokio::test(start_paused = true)]
async fn given_a_query_without_latest_n_then_a_window_is_not_read() {
    for window in [r#""junk""#, &window_of(1, 3)] {
        assert_eq!(window_read(window, QueryOptions::default()).await, None);
    }
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_and_a_window_not_of_section_6_then_it_is_a_malformed_response() {
    let table = [
        ("", 3, None, "without a window"),
        (r#","window":null"#, 3, None, "without a window"),
        (r#","window":[]"#, 3, None, "not a JSON object"),
        (r#","window":{"count":4}"#, 3, None, "above the 3"),
        (r#","window":{"count":3}"#, 5, Some(2), "above the 2"),
        (r#","window":{"count":-1}"#, 3, None, "count is not"),
        (r#","window":{"count":1.0}"#, 3, None, "count is not"),
        (r#","window":{"count":4294967296}"#, 3, None, "count is not"),
        (r#","window":{"first":null}"#, 3, None, "count is not"),
    ];
    for (window, n, limit, problem) in table {
        let start = format!(r#"{{"start":{{"after":0{window}}}}}"#);
        let mut options = latest(n);
        options.limit = limit.and_then(NonZeroU32::new);
        let error = opening_error(vec![line(&start), done()], options).await;
        assert!(error.to_string().contains(problem), "{window}: {error}");
    }
}

/// Windows whose ends are missing or do not fit their count, and the
/// problem each is refused for.
fn ends_that_do_not_fit() -> Vec<(String, &'static str)> {
    let first = r#"{"seq":5,"created":"2026-11-29T10:15:30Z"}"#;
    let other_time = r#"{"seq":5,"created":"2026-11-29T10:15:31Z"}"#;
    vec![
        (
            format!(r#"{{"count":0,"first":{first}}}"#),
            "0 events with a first",
        ),
        (
            format!(r#"{{"count":2,"first":{first}}}"#),
            "without a first and a last",
        ),
        (
            format!(r#"{{"count":2,"last":{first}}}"#),
            "without a first and a last",
        ),
        (
            format!(r#"{{"count":1,"first":{first},"last":{other_time}}}"#),
            "whose first is not its last",
        ),
        (
            window_of(6, 5).replace("\"count\":0", "\"count\":1"),
            "is above its last",
        ),
        (
            window_of(5, 6).replace("\"count\":2", "\"count\":3"),
            "of 3 events from sequence 5 to 6",
        ),
    ]
}

/// Windows whose ends are not of section 6, and the problem each is
/// refused for.
fn ends_not_of_section_6() -> Vec<(String, &'static str)> {
    vec![
        (window_of(0, 1), "first.seq is not"),
        (
            window_of(1, 9_007_199_254_740_992)
                .replace("\"count\":9007199254740992", "\"count\":2"),
            "last.seq is not",
        ),
        (
            window_of(1, 2).replacen("2026-11-29T10:15:30Z", "yesterday", 1),
            "first.created is not",
        ),
        (
            window_of(1, 2).replace("\"created\":\"2026-11-29T10:15:30Z\"}}", "\"created\":7}}"),
            "last.created is not",
        ),
        (
            r#"{"count":1,"first":3,"last":3}"#.to_owned(),
            "first is not an object",
        ),
    ]
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_and_window_ends_not_of_section_6_then_it_is_a_malformed_response() {
    for (window, problem) in ends_that_do_not_fit()
        .into_iter()
        .chain(ends_not_of_section_6())
    {
        let start = format!(r#"{{"start":{{"after":0,"window":{window}}}}}"#);
        let error = opening_error(vec![line(&start), done()], latest(3)).await;
        assert!(error.to_string().contains(problem), "{window}: {error}");
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_resumed_response_without_a_start_line_then_it_is_a_malformed_response() {
    let server = crate::support::Server::start(vec![
        crate::historical_support::response(&[1], false),
        crate::support::Step::Stream(
            vec![crate::historical_support::NDJSON],
            vec![event(2), done()],
        ),
    ])
    .await;
    let mut stream = query(&server, Vec::new(), QueryOptions::default()).await;
    assert!(next_item(&mut stream).await.expect("an item").is_ok());
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("no start line");
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert!(error.to_string().contains("not the start line"), "{error}");
    assert_eq!(server.received().len(), 2);
}
