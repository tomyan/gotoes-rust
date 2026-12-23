//! A query opened again before its first event, from the start the first
//! response reported (founder decisions 92 and 94; `PROTOCOL.md` sections
//! 6 and 7, as slice R1 proposes them): a start by time or interval is
//! sent again as the time the server reported; a start by the latest
//! event of a schema type, or by the latest n, goes on from the sequence
//! it reported. No Go test: Go's client does not reconnect.

use std::time::Duration;

use gotoes::{Delivery, Filter, QueryOptions, Start};
use serde_json::{Value, json};

use crate::live::{connection, event, last_event_ids, read_to_end, send, stream_end};
use crate::query::line;
use crate::resume::{NDJSON, count, done, open, read, sent_options};
use crate::support::{Server, Step, query_parameter};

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
    pieces.extend(seqs.iter().map(|seq| crate::resume::event(*seq)));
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
    let mut stream = open(&server, Vec::new(), options).await;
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
    let mut stream = open(&server, Vec::new(), live(Start::Time(asked))).await;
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
        let mut stream = open(&server, Vec::new(), live(start.clone())).await;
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
    let mut stream = open(&server, Vec::new(), options).await;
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
// its start line reported; with no sequence reported, it is asked again
// as it was.
#[tokio::test(start_paused = true)]
async fn given_a_historical_query_from_a_schema_type_cut_off_before_its_first_event_then_it_resumes_from_the_reported_sequence()
 {
    let asked = json!({"from_latest_schema_type": "quote_received_v1"});
    let cases = [
        (r#"{"after":4}"#, Vec::new(), json!({"since_sequence": 4})),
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
        let mut stream = open(&server, filters, options).await;
        assert_eq!(read(&mut stream).await.expect("the events"), [5], "{start}");
        assert_eq!(sent_options(&server), [asked.clone(), again], "{start}");
    }
}
