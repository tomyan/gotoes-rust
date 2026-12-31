//! The resume of a cut-off historical `latest_n` query (founder decisions
//! 87 and 90; `PROTOCOL.md` section 6): by default within the window the
//! first response's start line reported, to its last sequence, so that an
//! interruption does not change the events yielded; with
//! `RetryStrategy::top_up_to_n`, with what `latest_n` and `limit` leave,
//! as slice Q1 resumed every `latest_n` query. Go's client does not resume
//! and no Go stream reports a window, so no Go test is ported here.

use gotoes::{Delivery, HistoricalRead, QueryOptions, Start};
use gotoes_client::{QueryStream, RetryStrategy};
use serde_json::json;

use crate::historical_support::line;
use crate::historical_support::{NDJSON, count, done, event, query, read, sent_options};
use crate::seq;
use crate::support::{Piece, Server, Step, Within, window_of};

/// A response whose start line carries `window`, then these events, then
/// the end when `ends`, or cut off.
fn windowed(window: &str, seqs: &[i64], ends: bool) -> Step {
    let mut pieces = vec![line(&format!(
        r#"{{"start":{{"after":0,"window":{window}}}}}"#
    ))];
    pieces.extend(seqs.iter().map(|seq| event(*seq)));
    if ends {
        pieces.push(done());
    }
    Step::Stream(vec![NDJSON], pieces)
}

/// A resumed response, which has no window: its request has no `latest_n`.
fn resumed(seqs: &[i64], ends: bool) -> Step {
    crate::historical_support::response(seqs, ends)
}

fn latest(n: u32) -> QueryOptions {
    QueryOptions::default().with_start(Start::LatestN(count(n)))
}

async fn topped_up(server: &Server, options: QueryOptions) -> QueryStream {
    let retry = RetryStrategy::default().with_top_up_to_n(true);
    server
        .client()
        .query_events_with(Vec::new(), options, retry)
        .within()
        .await
}

// With fewer than n stored and a cut-off after k events while more are
// appended, the default resume yields exactly the set first selected: it
// asks for the window's last sequence, and stops at the window's count
// without reading what a server sends beyond it.
#[tokio::test(start_paused = true)]
async fn given_fewer_than_n_stored_when_cut_off_then_the_default_yields_the_set_first_selected() {
    let server = Server::start(vec![
        windowed(&window_of(1, 2), &[1], false),
        resumed(&[2, 3, 4], true),
    ])
    .await;
    let mut stream = query(&server, Vec::new(), latest(5)).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2]);
    assert_eq!(
        sent_options(&server),
        [
            json!({"latest_n": 5}),
            json!({"since_sequence": 1, "to_sequence": 2})
        ]
    );
}

// The same cut-off with `top_up_to_n`: events appended since make up the
// count, as slice Q1 resumed (decision 87).
#[tokio::test(start_paused = true)]
async fn given_fewer_than_n_stored_when_cut_off_with_top_up_to_n_then_appended_events_make_up_n() {
    let server = Server::start(vec![
        windowed(&window_of(1, 2), &[1], false),
        resumed(&[2, 3, 4, 5], true),
    ])
    .await;
    let mut stream = topped_up(&server, latest(5)).await;
    assert_eq!(read(&mut stream).await.expect("read"), [1, 2, 3, 4, 5]);
    assert_eq!(
        sent_options(&server),
        [
            json!({"latest_n": 5}),
            json!({"since_sequence": 1, "limit": 4})
        ]
    );
}

// With n stored, the two resumes yield the same events.
#[tokio::test(start_paused = true)]
async fn given_n_stored_when_cut_off_then_both_resumes_yield_the_same_events() {
    for top_up in [false, true] {
        let server = Server::start(vec![
            windowed(&window_of(7, 9), &[7, 8], false),
            resumed(&[9], true),
        ])
        .await;
        let retry = RetryStrategy::default().with_top_up_to_n(top_up);
        let mut stream = server
            .client()
            .query_events_with(Vec::new(), latest(3), retry)
            .within()
            .await;
        assert_eq!(
            read(&mut stream).await.expect("read"),
            [7, 8, 9],
            "{top_up}"
        );
        let expected = if top_up {
            json!({"since_sequence": 8, "limit": 1})
        } else {
            json!({"since_sequence": 8, "to_sequence": 9})
        };
        assert_eq!(sent_options(&server)[1], expected, "{top_up}");
    }
}

// By default a query's limit is not sent again, its filters, upper bound
// and historical read are, and the window's last sequence is the upper
// bound.
#[tokio::test(start_paused = true)]
async fn given_a_limit_and_a_historical_read_when_cut_off_then_the_default_keeps_the_read() {
    let server = Server::start(vec![
        windowed(&window_of(4, 5), &[4], false),
        resumed(&[5], true),
    ])
    .await;
    let read_from = HistoricalRead::default()
        .with_from_primary(true)
        .with_at_least(seq(3));
    let options = latest(5)
        .with_limit(count(2))
        .with_to_seq(seq(8))
        .with_delivery(Delivery::Historical(read_from));
    let mut stream = query(&server, Vec::new(), options).await;
    assert_eq!(read(&mut stream).await.expect("read"), [4, 5]);
    assert_eq!(
        sent_options(&server)[1],
        json!({"since_sequence": 4, "to_sequence": 5, "from_primary": true, "at_least_sequence": 3})
    );
}

// Cut off before any event: by default the resume asks for the window, one
// below its first sequence to its last, so that the set is the one first
// selected; from sequence 1 it has no `since_sequence`.
#[tokio::test(start_paused = true)]
async fn given_a_cut_off_before_any_event_then_the_default_asks_for_the_window() {
    for (first, since) in [(5, Some(4)), (1, None)] {
        let server = Server::start(vec![
            windowed(&window_of(first, first + 1), &[], false),
            resumed(&[first, first + 1], true),
        ])
        .await;
        let mut stream = query(&server, Vec::new(), latest(2).with_limit(count(4))).await;
        assert_eq!(read(&mut stream).await.expect("read"), [first, first + 1]);
        let mut expected = json!({"to_sequence": first + 1});
        if let Some(since) = since {
            expected["since_sequence"] = json!(since);
        }
        assert_eq!(
            sent_options(&server),
            [json!({"latest_n": 2, "limit": 4}), expected]
        );
    }
}

// Cut off before any event with `top_up_to_n`: the resume asks for what
// `latest_n` and `limit` leave from one below the window's first sequence,
// as `PROTOCOL.md` section 6 says at gotoes-meta `2181ce7` (decision 91),
// where slice Q1 sent the request again as it was. From sequence 1 it has
// no `since_sequence`; a window of fewer than n is topped up to n; the
// smaller of `latest_n` and `limit` is sent, each the smaller once (cold
// review finding 8 and the adversary's A7, A8 and A12, slice Q2).
#[tokio::test(start_paused = true)]
async fn given_a_cut_off_before_any_event_with_top_up_to_n_then_the_resume_starts_below_the_window()
{
    let cases = [
        (
            latest(2).with_limit(count(4)),
            (5, 6),
            vec![5, 6],
            json!({"since_sequence": 4, "limit": 2}),
        ),
        (latest(5), (1, 2), vec![1, 2, 3, 4, 5], json!({"limit": 5})),
        (
            latest(5).with_limit(count(3)),
            (3, 5),
            vec![3, 4, 5],
            json!({"since_sequence": 2, "limit": 3}),
        ),
    ];
    for (options, (first, last), events, resume) in cases {
        let server = Server::start(vec![
            windowed(&window_of(first, last), &[], false),
            resumed(&events, true),
        ])
        .await;
        let mut stream = topped_up(&server, options.clone()).await;
        assert_eq!(read(&mut stream).await.expect("read"), events);
        let mut asked = json!({"latest_n": count_of(&options)});
        if let Some(limit) = options.limit {
            asked["limit"] = json!(limit.get());
        }
        assert_eq!(sent_options(&server), [asked, resume]);
    }
}

/// The `latest_n` of `options`.
fn count_of(options: &QueryOptions) -> u32 {
    match options.start {
        Start::LatestN(n) => n.get(),
        _ => panic!("a latest_n query"),
    }
}

// An empty window is not resumed with `top_up_to_n` either: it has yielded
// all its events (`PROTOCOL.md` section 6 at gotoes-meta `2181ce7`).
#[tokio::test(start_paused = true)]
async fn given_an_empty_window_cut_off_with_top_up_to_n_then_it_is_not_resumed() {
    let server = Server::start(vec![
        windowed(r#"{"count":0}"#, &[], false),
        resumed(&[1], true),
    ])
    .await;
    let mut stream = topped_up(&server, latest(3)).await;
    assert_eq!(read(&mut stream).await.expect("read"), Vec::<i64>::new());
    assert_eq!(server.received().len(), 1);
}

// An empty window has nothing to yield: the stream ends without reading
// the response further, and without sending the query again.
#[tokio::test(start_paused = true)]
async fn given_an_empty_window_then_the_stream_ends_without_reading_further() {
    let server = Server::start(vec![windowed(r#"{"count":0}"#, &[], false)]).await;
    let mut stream = query(&server, Vec::new(), latest(3)).await;
    assert_eq!(read(&mut stream).await.expect("read"), Vec::<i64>::new());
    assert_eq!(server.received().len(), 1);
}

// Once the window's count is yielded the stream ends without reading the
// rest of the response: a response that holds after its last event does
// not keep the stream waiting.
#[tokio::test(start_paused = true)]
async fn given_the_windows_count_yielded_then_the_stream_ends_without_reading_further() {
    let server = Server::start(vec![Step::Stream(
        vec![NDJSON],
        vec![
            line(&format!(
                r#"{{"start":{{"after":6,"window":{}}}}}"#,
                window_of(7, 8)
            )),
            event(7),
            event(8),
            Piece::Hold,
        ],
    )])
    .await;
    let mut stream = query(&server, Vec::new(), latest(2)).await;
    assert_eq!(read(&mut stream).await.expect("read"), [7, 8]);
    assert_eq!(server.received().len(), 1);
}

// With `top_up_to_n`, latest_n below the limit: the resume asks for
// latest_n less the events received (adversary, slice Q1, survivor H).
#[tokio::test(start_paused = true)]
async fn given_latest_n_below_the_limit_with_top_up_to_n_then_the_resume_asks_for_latest_n_less_received()
 {
    let server = Server::start(vec![
        windowed(&window_of(7, 9), &[7], false),
        resumed(&[8, 9], true),
    ])
    .await;
    let mut stream = topped_up(&server, latest(3).with_limit(count(10))).await;
    assert_eq!(read(&mut stream).await.expect("read"), [7, 8, 9]);
    assert_eq!(
        sent_options(&server)[1],
        json!({"since_sequence": 7, "limit": 2})
    );
}

// With `top_up_to_n`, latest_n above the limit: the resume asks for the
// limit less the events received (slice Q1).
#[tokio::test(start_paused = true)]
async fn given_a_limit_below_latest_n_with_top_up_to_n_then_the_resume_asks_for_the_limit_less_received()
 {
    let server = Server::start(vec![
        windowed(&window_of(7, 8), &[7], false),
        resumed(&[8], true),
    ])
    .await;
    let mut stream = topped_up(&server, latest(5).with_limit(count(2))).await;
    assert_eq!(read(&mut stream).await.expect("read"), [7, 8]);
    assert_eq!(
        sent_options(&server)[1],
        json!({"since_sequence": 7, "limit": 1})
    );
}

// By default the resume sends the query's filters again (adversary, slice
// Q2, V15).
#[tokio::test(start_paused = true)]
async fn given_filters_when_cut_off_then_the_default_resume_sends_them_again() {
    let server = Server::start(vec![
        windowed(&window_of(3, 4), &[3], false),
        resumed(&[4], true),
    ])
    .await;
    let filter = gotoes::Filter::default().with_namespace("quotes");
    let mut stream = query(&server, vec![filter], latest(2)).await;
    assert_eq!(read(&mut stream).await.expect("read"), [3, 4]);
    let received = server.received();
    for request in &received {
        let body: serde_json::Value = serde_json::from_slice(&request.body).expect("JSON");
        assert_eq!(body["filters"], json!([{"namespace": "quotes"}]));
    }
    assert_eq!(received.len(), 2);
}
