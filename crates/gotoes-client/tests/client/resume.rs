//! The resume of a historical query (founder decision 87): a response cut
//! off, broken or quiet, no response, and a 5xx are sent again with the
//! live stream's waits until the retry deadline, resuming after the last
//! event yielded with what the query's `limit` or `latest_n` leaves. Go's
//! client does not resume (`PROTOCOL.md` section 6 makes a cut-off an
//! error), so no Go test is ported here.

use std::num::NonZeroU32;
use std::time::Duration;

use futures_core::FusedStream;
use gotoes::{Delivery, EventStore, Filter, HistoricalRead, QueryOptions, Start};
use gotoes_client::{Error, QueryStream, Settings};
use http::StatusCode;
use serde_json::{Value, json};

use crate::query::line;
use crate::seq;
use crate::support::{Piece, Server, Step, Within, event_object, next_item};

const NDJSON: (&str, &str) = ("content-type", "application/x-ndjson");

fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a test's count is 1 or more")
}

fn event(seq: i64) -> Piece {
    line(&format!(r#"{{"event":{}}}"#, event_object(seq)))
}

fn done() -> Piece {
    line(r#"{"done":true}"#)
}

/// A response of these events, then the end when `ends`, or cut off.
pub(crate) fn response(seqs: &[i64], ends: bool) -> Step {
    let mut pieces: Vec<Piece> = seqs.iter().map(|seq| event(*seq)).collect();
    if ends {
        pieces.push(done());
    }
    Step::Stream(vec![NDJSON], pieces)
}

async fn open(server: &Server, filters: Vec<Filter>, options: QueryOptions) -> QueryStream {
    server
        .client()
        .query_events(filters, options)
        .within()
        .await
}

/// Every event `stream` yields, to its end; or the first error.
pub(crate) async fn read(stream: &mut QueryStream) -> Result<Vec<i64>, Error> {
    let mut seqs = Vec::new();
    while let Some(item) = next_item(stream).await {
        seqs.push(item?.event.metadata.seq.get());
    }
    assert!(stream.is_terminated());
    Ok(seqs)
}

/// The options of each request the server received.
fn sent_options(server: &Server) -> Vec<Value> {
    server
        .received()
        .iter()
        .map(|received| {
            let body: Value = serde_json::from_slice(&received.body).expect("JSON");
            body["options"].clone()
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn given_a_response_cut_off_then_the_query_resumes_after_the_last_event() {
    let server = Server::start(vec![response(&[1, 2], false), response(&[3, 4], true)]).await;
    let filter = Filter::default().with_namespace("quotes");
    let options = QueryOptions::default().with_to_seq(seq(9));
    let mut stream = open(&server, vec![filter], options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2, 3, 4]);
    let received = server.received();
    assert_eq!(
        sent_options(&server),
        [
            json!({"to_sequence": 9}),
            json!({"since_sequence": 2, "to_sequence": 9})
        ]
    );
    let body: Value = serde_json::from_slice(&received[1].body).expect("JSON");
    assert_eq!(body["filters"], json!([{"namespace": "quotes"}]));
    let waited = received[1].at - received[0].at;
    assert!(waited >= Duration::from_millis(100), "{waited:?}");
}

#[tokio::test(start_paused = true)]
async fn given_a_limit_when_cut_off_then_the_resume_asks_for_what_remains() {
    let server = Server::start(vec![
        response(&[1, 2], false),
        response(&[3], false),
        response(&[4, 5], true),
    ])
    .await;
    let options = QueryOptions::default().with_limit(count(5));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2, 3, 4, 5]);
    assert_eq!(
        sent_options(&server),
        [
            json!({"limit": 5}),
            json!({"since_sequence": 2, "limit": 3}),
            json!({"since_sequence": 3, "limit": 2})
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_when_cut_off_then_the_resume_asks_for_n_less_the_events_received() {
    let server = Server::start(vec![response(&[7, 8], false), response(&[9], true)]).await;
    let options = QueryOptions::default().with_start(Start::LatestN(count(3)));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [7, 8, 9]);
    assert_eq!(
        sent_options(&server),
        [
            json!({"latest_n": 3}),
            json!({"since_sequence": 8, "limit": 1})
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_and_a_smaller_limit_when_cut_off_then_the_resume_asks_for_the_smaller_less_received()
 {
    let server = Server::start(vec![response(&[7], false), response(&[8], true)]).await;
    let options = QueryOptions::default()
        .with_start(Start::LatestN(count(5)))
        .with_limit(count(2));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [7, 8]);
    assert_eq!(
        sent_options(&server)[1],
        json!({"since_sequence": 7, "limit": 1})
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_historical_read_when_resumed_then_from_primary_and_at_least_are_kept() {
    let server = Server::start(vec![response(&[1], false), response(&[2], true)]).await;
    let read_from = HistoricalRead::default()
        .with_from_primary(true)
        .with_at_least(seq(2));
    let options = QueryOptions::default().with_delivery(Delivery::Historical(read_from));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2]);
    let expected = json!({"since_sequence": 1, "from_primary": true, "at_least_sequence": 2});
    assert_eq!(sent_options(&server)[1], expected);
}

#[tokio::test(start_paused = true)]
async fn given_a_response_cut_off_before_any_event_then_the_request_is_sent_as_it_was() {
    let server = Server::start(vec![response(&[], false), response(&[5], true)]).await;
    let options = QueryOptions::default()
        .with_start(Start::LatestN(count(2)))
        .with_limit(count(4));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [5]);
    let sent = sent_options(&server);
    assert_eq!(
        sent,
        [
            json!({"latest_n": 2, "limit": 4}),
            json!({"latest_n": 2, "limit": 4})
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn given_a_5xx_then_the_query_is_sent_again() {
    let server = Server::start(vec![
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, "{}"),
        response(&[1], true),
    ])
    .await;
    let mut stream = open(&server, Vec::new(), QueryOptions::default()).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1]);
    assert_eq!(server.received().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_a_5xx_after_a_cut_off_then_the_resume_is_sent_again() {
    let server = Server::start(vec![
        response(&[1], false),
        Step::Reply(StatusCode::BAD_GATEWAY, "{}"),
        Step::Hang,
        response(&[2], true),
    ])
    .await;
    // Waits of 100, 200 and 400 ms: more than the test client's deadline.
    let settings = Settings::default().with_retry_deadline(Duration::from_secs(2));
    let mut stream = server
        .client()
        .with_settings(settings)
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2]);
    let sent = sent_options(&server);
    assert_eq!(sent.len(), 4);
    assert_eq!(sent[1..], vec![json!({"since_sequence": 1}); 3]);
}

#[tokio::test(start_paused = true)]
async fn given_a_4xx_after_a_cut_off_then_it_is_the_streams_error() {
    let server = Server::start(vec![
        response(&[1], false),
        Step::Reply(
            StatusCode::FORBIDDEN,
            r#"{"error":{"kind":"forbidden","message":"no"}}"#,
        ),
        response(&[2], true),
    ])
    .await;
    let mut stream = open(&server, Vec::new(), QueryOptions::default()).await;
    let first = next_item(&mut stream)
        .await
        .expect("an item")
        .expect("an event");
    assert_eq!(first.event.metadata.seq, seq(1));
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("refused");
    assert!(
        matches!(&error, Error::Refused(refusal) if refusal.status() == StatusCode::FORBIDDEN),
        "{error:?}"
    );
    assert_eq!(server.received().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_a_response_that_breaks_or_is_quiet_then_the_query_resumes() {
    let server = Server::start(vec![
        Step::Stream(vec![NDJSON], vec![event(1), Piece::Break]),
        Step::Stream(vec![NDJSON], vec![event(2), Piece::Hold]),
        response(&[3], true),
    ])
    .await;
    let settings = Settings::default().with_request_timeout(Duration::from_millis(200));
    let mut stream = server
        .client()
        .with_settings(settings)
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2, 3]);
    let sent = sent_options(&server);
    assert_eq!(
        sent[1..],
        [json!({"since_sequence": 1}), json!({"since_sequence": 2})]
    );
}

#[tokio::test(start_paused = true)]
async fn given_responses_cut_off_with_no_event_then_the_last_failure_is_given_at_the_retry_deadline()
 {
    let server = Server::start(vec![response(&[1], false), response(&[], false)]).await;
    let settings = Settings::default().with_retry_deadline(Duration::from_secs(1));
    let mut stream = server
        .client()
        .with_settings(settings)
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    let first = next_item(&mut stream)
        .await
        .expect("an item")
        .expect("an event");
    assert_eq!(first.event.metadata.seq, seq(1));
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("cut off");
    assert!(error.to_string().ends_with("it was cut off"), "{error}");
    // Attempts after the cut-off at 100, 300 and 700 ms; the next, at
    // 1500 ms, would start after the deadline.
    let received = server.received();
    assert_eq!(received.len(), 4);
    let waits: Vec<Duration> = received
        .windows(2)
        .map(|pair| pair[1].at - pair[0].at)
        .collect();
    for (wait, least) in waits.iter().zip([100, 200, 400]) {
        assert!(*wait >= Duration::from_millis(least), "{waits:?}");
        assert!(*wait < Duration::from_millis(least + 50), "{waits:?}");
    }
    assert!(!stream.is_terminated());
}

#[tokio::test(start_paused = true)]
async fn given_each_resume_yields_an_event_then_the_waits_and_the_deadline_start_again() {
    let server = Server::start(vec![
        response(&[1], false),
        response(&[2], false),
        response(&[3], false),
        response(&[4], true),
    ])
    .await;
    let settings = Settings::default().with_retry_deadline(Duration::from_millis(150));
    let mut stream = server
        .client()
        .with_settings(settings)
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2, 3, 4]);
    let received = server.received();
    for pair in received.windows(2) {
        let wait = pair[1].at - pair[0].at;
        assert!(
            wait < Duration::from_millis(150),
            "the wait starts at 100 ms again: {wait:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_cut_off_after_the_last_event_of_a_limit_then_the_stream_ends() {
    let server = Server::start(vec![response(&[1, 2], false)]).await;
    let options = QueryOptions::default().with_limit(count(2));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2]);
    assert_eq!(server.received().len(), 1);
    let latest = QueryOptions::default().with_start(Start::LatestN(count(2)));
    let mut stream = open(&server, Vec::new(), latest).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2]);
    assert_eq!(server.received().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn given_a_limit_whose_response_ends_then_the_end_is_read_as_before() {
    let server = Server::start(vec![response(&[1, 2], true)]).await;
    let options = QueryOptions::default().with_limit(count(2));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2]);
    assert_eq!(server.received().len(), 1);
    let error_after = Server::start(vec![Step::Stream(
        vec![NDJSON],
        vec![
            event(1),
            line(r#"{"error":{"kind":"internal","message":"the read failed"}}"#),
        ],
    )])
    .await;
    let options = QueryOptions::default().with_limit(count(1));
    let mut stream = open(&error_after, Vec::new(), options).await;
    assert!(next_item(&mut stream).await.expect("an item").is_ok());
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("the error line");
    assert!(error.to_string().contains("the read failed"), "{error}");
}

#[tokio::test(start_paused = true)]
async fn given_a_resumed_response_that_repeats_an_event_then_it_is_a_response_error() {
    let server = Server::start(vec![response(&[1, 2], false), response(&[2, 3], true)]).await;
    let mut stream = open(&server, Vec::new(), QueryOptions::default()).await;
    for expected in [1, 2] {
        let item = next_item(&mut stream)
            .await
            .expect("an item")
            .expect("an event");
        assert_eq!(item.event.metadata.seq, seq(expected));
    }
    let error = next_item(&mut stream)
        .await
        .expect("an item")
        .expect_err("a repeat");
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert!(
        error
            .to_string()
            .contains("not above the last event yielded"),
        "{error}"
    );
}

// Decision 87: a resumed `latest_n` query is not a snapshot at one instant;
// with fewer than n stored, the events appended since make up the count.
#[tokio::test(start_paused = true)]
async fn given_latest_n_with_fewer_stored_when_cut_off_then_events_appended_since_make_up_the_count()
 {
    let server = Server::start(vec![response(&[1, 2], false), response(&[3, 4, 5], true)]).await;
    let options = QueryOptions::default().with_start(Start::LatestN(count(5)));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2, 3, 4, 5]);
    assert_eq!(
        sent_options(&server)[1],
        json!({"since_sequence": 2, "limit": 3})
    );
}

// A response the protocol does not allow is not sent again, whatever the
// retry deadline: only no response, a 5xx and a cut-off are.
#[tokio::test(start_paused = true)]
async fn given_a_response_the_protocol_does_not_allow_then_it_is_not_sent_again() {
    let long = format!(r#"{{"note":"{}"}}"#, "x".repeat(2048));
    let cases = [
        Step::Stream(vec![NDJSON], vec![event(1), line("not json")]),
        Step::Stream(vec![NDJSON], vec![event(1), line(&long)]),
        Step::Stream(vec![("content-type", "text/plain")], vec![event(1), done()]),
        Step::Stream(vec![NDJSON], vec![event(1), line(r#"{"event":{}}"#)]),
    ];
    for step in cases {
        let server = Server::start(vec![step, response(&[2], true)]).await;
        let settings = Settings::default()
            .with_retry_deadline(Duration::from_secs(10))
            .with_max_response_bytes(1024);
        let mut stream = server
            .client()
            .with_settings(settings)
            .query_events(Vec::new(), QueryOptions::default())
            .within()
            .await;
        let error = first_error(&mut stream).await;
        assert!(matches!(error, Error::Response(_)), "{error:?}");
        assert_eq!(server.received().len(), 1, "{error}");
    }
}

/// The first error `stream` yields, after any events.
async fn first_error(stream: &mut QueryStream) -> Error {
    loop {
        if let Err(error) = next_item(stream).await.expect("an item") {
            return error;
        }
    }
}

// The opening's attempts do not count against a resume: a first response
// that is quiet for longer than the retry deadline is still resumed.
#[tokio::test(start_paused = true)]
async fn given_a_first_response_quiet_for_longer_than_the_retry_deadline_then_it_is_resumed() {
    let server = Server::start(vec![
        Step::Stream(vec![NDJSON], vec![Piece::Hold]),
        response(&[1], true),
    ])
    .await;
    let settings = Settings::default()
        .with_request_timeout(Duration::from_secs(2))
        .with_retry_deadline(Duration::from_millis(500));
    let mut stream = server
        .client()
        .with_settings(settings)
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    assert_eq!(read(&mut stream).await.expect("read"), [1]);
    assert_eq!(server.received().len(), 2);
}

// With latest_n below the limit, the resume asks for latest_n less the
// events received (adversary, slice Q1, survivor H).
#[tokio::test(start_paused = true)]
async fn given_latest_n_below_the_limit_when_cut_off_then_the_resume_asks_for_latest_n_less_received()
 {
    let server = Server::start(vec![response(&[7], false), response(&[8, 9], true)]).await;
    let options = QueryOptions::default()
        .with_start(Start::LatestN(count(3)))
        .with_limit(count(10));
    let mut stream = open(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [7, 8, 9]);
    assert_eq!(
        sent_options(&server)[1],
        json!({"since_sequence": 7, "limit": 2})
    );
}
