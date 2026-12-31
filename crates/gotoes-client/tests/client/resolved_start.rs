//! A query opened again before its first event, from the start the first
//! response reported (founder decisions 92 and 94; `PROTOCOL.md` sections
//! 6 and 7, as slice R1 proposes them): a start by time or interval is
//! sent again as the time the server reported; a start by the latest
//! event of a schema type, or by the latest n, goes on from the sequence
//! it reported. No Go test: Go's client does not reconnect.

use std::time::Duration;

use gotoes::{Delivery, Filter, QueryOptions, Start};
use serde_json::{Value, json};

use crate::historical_support::line;
use crate::historical_support::{NDJSON, count, done, query, read, sent_options};
use crate::live_support::{
    connection, event, last_event_ids, read_to_end, read_to_error, send, stream_end,
};
use crate::support::{Piece, Server, Step, Within, query_parameter};

/// The time a test's server reports as a start.
const FROM_TIME: &str = "2026-12-23T09:50:00.123456Z";

/// The options of each stream request `server` received.
fn stream_options(server: &Server) -> Vec<Value> {
    server
        .received()
        .iter()
        .map(|request| query_parameter(&request.target)["options"].clone())
        .collect()
}

fn live(start: Start) -> QueryOptions {
    QueryOptions::default()
        .with_delivery(Delivery::Live)
        .with_start(start)
}

/// A historical response with the start line `start`, then the events
/// `seqs`, cut off unless `ends`.
fn response(start: &str, seqs: &[i64], ends: bool) -> Step {
    let mut pieces = vec![line(&format!(r#"{{"start":{start}}}"#))];
    pieces.extend(
        seqs.iter()
            .map(|seq| crate::historical_support::event(*seq)),
    );
    if ends {
        pieces.push(done());
    }
    Step::Stream(vec![NDJSON], pieces)
}

// New (founder decision 92): a live stream from an interval closed after
// its start frame and before its first event is opened again from the
// time the start frame reported, with no `Last-Event-ID`.
#[tokio::test(start_paused = true)]
async fn given_a_live_stream_from_an_interval_closed_before_its_first_event_then_it_is_opened_again_from_the_reported_time()
 {
    let frame = format!("id:\ndata: {{\"from_time\":\"{FROM_TIME}\"}}\n\n");
    let server = Server::start(vec![
        connection(vec![send(&frame)]),
        connection(vec![send(&frame), event(3), stream_end()]),
    ])
    .await;
    let options = live(Start::Interval(Duration::from_mins(10)));
    let mut stream = query(&server, Vec::new(), options).await;
    assert_eq!(read_to_end(&mut stream).await, [3]);
    assert_eq!(
        stream_options(&server),
        [
            json!({"from_interval_ms": 600_000}),
            json!({"from_time": FROM_TIME})
        ]
    );
    assert_eq!(last_event_ids(&server), [None, None]);
}

// New (founder decision 92): a live stream from a time is opened again
// from the time the start frame reported, as the server rounded it.
#[tokio::test(start_paused = true)]
async fn given_a_live_stream_from_a_time_closed_before_its_first_event_then_it_is_opened_again_from_the_reported_time()
 {
    let frame = format!("id:\ndata: {{\"from_time\":\"{FROM_TIME}\"}}\n\n");
    let server = Server::start(vec![
        connection(vec![send(&frame)]),
        connection(vec![send(&frame), event(3), stream_end()]),
    ])
    .await;
    let asked = time::macros::datetime!(2026-12-23 09:50:00.1234567 UTC);
    let mut stream = query(&server, Vec::new(), live(Start::Time(asked))).await;
    assert_eq!(read_to_end(&mut stream).await, [3]);
    assert_eq!(
        stream_options(&server),
        [
            json!({"from_time": "2026-12-23T09:50:00.1234567Z"}),
            json!({"from_time": FROM_TIME})
        ]
    );
}

// New (founder decisions 92 and 94): a live stream from the latest event
// of a schema type, or of the latest n, closed after a start frame with a
// sequence and before its first event, is opened again after that
// sequence.
#[tokio::test(start_paused = true)]
async fn given_a_live_stream_from_a_schema_type_or_the_latest_n_closed_before_its_first_event_then_it_goes_on_from_the_reported_sequence()
 {
    let window = r#"{"count":0}"#;
    let starts = [
        (
            Start::LatestOfSchemaType("quote_received_v1".to_owned()),
            "id: 4\n\n".to_owned(),
        ),
        (
            Start::LatestN(count(2)),
            format!("id: 4\ndata: {{\"window\":{window}}}\n\n"),
        ),
    ];
    for (start, frame) in starts {
        let server = Server::start(vec![
            connection(vec![send(&frame)]),
            connection(vec![send("id: 4\n\n"), event(5), stream_end()]),
        ])
        .await;
        let mut stream = query(&server, Vec::new(), live(start.clone())).await;
        assert_eq!(read_to_end(&mut stream).await, [5], "{start:?}");
        assert_eq!(
            last_event_ids(&server),
            [None, Some("4".to_owned())],
            "{start:?}"
        );
    }
}

// New (founder decision 92): a historical query from an interval cut off
// after its start line and before its first event resumes from the time
// the start line reported.
#[tokio::test(start_paused = true)]
async fn given_a_historical_query_from_an_interval_cut_off_before_its_first_event_then_it_resumes_from_the_reported_time()
 {
    let start = format!(r#"{{"after":null,"from_time":"{FROM_TIME}"}}"#);
    let server = Server::start(vec![
        response(&start, &[], false),
        response(&start, &[3], true),
    ])
    .await;
    let options = QueryOptions::default().with_start(Start::Interval(Duration::from_mins(10)));
    let mut stream = query(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("the events"), [3]);
    assert_eq!(
        sent_options(&server),
        [
            json!({"from_interval_ms": 600_000}),
            json!({"from_time": FROM_TIME})
        ]
    );
}

// New (founder decision 92): a historical query from the latest event of
// a schema type cut off before its first event resumes after the sequence
// its start line reported, from the first event for 0; with no sequence
// reported, it is asked again as it was.
#[tokio::test(start_paused = true)]
async fn given_a_historical_query_from_a_schema_type_cut_off_before_its_first_event_then_it_resumes_from_the_reported_sequence()
 {
    let asked = json!({"from_latest_schema_type": "quote_received_v1"});
    let cases = [
        (r#"{"after":4}"#, Vec::new(), json!({"since_sequence": 4})),
        // `after` 0 resumes from the first event, with no start option
        // (`reviews/R1/adversary.md` C2).
        (r#"{"after":0}"#, Vec::new(), json!({})),
        (
            r#"{"after":null}"#,
            vec![
                Filter::default().with_namespace("quotes"),
                Filter::default().with_aggregate_type("delivery"),
            ],
            asked.clone(),
        ),
    ];
    for (start, filters, again) in cases {
        let server = Server::start(vec![
            response(start, &[], false),
            response(r#"{"after":4}"#, &[5], true),
        ])
        .await;
        let options = QueryOptions::default()
            .with_start(Start::LatestOfSchemaType("quote_received_v1".to_owned()));
        let mut stream = query(&server, filters, options).await;
        assert_eq!(read(&mut stream).await.expect("the events"), [5], "{start}");
        assert_eq!(sent_options(&server), [asked.clone(), again], "{start}");
    }
}

/// The error a query of `options` yields when its server answers once with
/// `answer`: the start time it reports, and its first item, the same
/// malformed response; the query is not made again.
async fn first_start_error(answer: Step, options: QueryOptions) -> gotoes_client::Error {
    let server = Server::start(vec![answer]).await;
    let mut stream = query(&server, Vec::new(), options).await;
    let reported = gotoes::QueryStart::start_time(&mut stream)
        .within()
        .await
        .expect_err("no start time");
    let error = read_to_error(&mut stream, &[]).await;
    assert_eq!(error.to_string(), reported.to_string());
    assert_malformed_once(&server, &error);
    error
}

/// `error` is a malformed response, and `server` was asked once.
fn assert_malformed_once(server: &Server, error: &gotoes_client::Error) {
    assert!(
        matches!(error, gotoes_client::Error::Response(_)),
        "{error:?}"
    );
    assert_eq!(server.received().len(), 1, "not made again: {error}");
}

// New (`MAPPING.md`, slice R1; `TIDY.md` "2026-12-23, slice R1" item 4):
// the first start frame of a live stream from a time or an interval
// without a `from_time` that is a time is a malformed response.
#[tokio::test(start_paused = true)]
async fn given_a_live_stream_from_a_time_whose_first_start_frame_has_no_from_time_then_it_is_a_malformed_response()
 {
    let starts = [
        Start::Interval(Duration::from_mins(10)),
        Start::Time(time::macros::datetime!(2026-12-23 09:50 UTC)),
    ];
    let frames = [
        "id:\n\n",
        "id:\ndata: {}\n\n",
        "id:\ndata: {\"from_time\":null}\n\n",
        "id:\ndata: {\"from_time\":\"yesterday\"}\n\n",
    ];
    for start in starts {
        for frame in frames {
            let answer = connection(vec![send(frame), Piece::Hold]);
            let error = first_start_error(answer, live(start.clone())).await;
            assert!(
                error.to_string().ends_with(
                    "the first start of a query from a time without a from_time that is a time"
                ),
                "{start:?} {frame:?}: {error}"
            );
        }
    }
}

// New (`MAPPING.md`, slice R1): the start line of a historical query from
// an interval without a `from_time` that is a time is a malformed
// response.
#[tokio::test(start_paused = true)]
async fn given_a_historical_query_from_an_interval_whose_start_line_has_no_from_time_then_it_is_a_malformed_response()
 {
    let options = QueryOptions::default().with_start(Start::Interval(Duration::from_mins(10)));
    for start in [r#"{"after":null}"#, r#"{"after":null,"from_time":5}"#] {
        let error = first_start_error(response(start, &[3], true), options.clone()).await;
        assert!(
            error
                .to_string()
                .contains("without a from_time that is a time"),
            "{start}: {error}"
        );
    }
}
