//! `GET /v1/events/stream` (`PROTOCOL.md` section 7): the timing of a
//! live stream's reconnects and of its heartbeat deadline, measured by
//! when the test server receives each request, and the bound on a frame.

use std::time::Duration;

use gotoes::EventStore;
use gotoes_client::Error;
use http::StatusCode;

use crate::live_support::{
    EVENT_STREAM, connection, event, gaps, last_event_ids, live, open, read_to_end, read_to_error,
    send, start, stream_end,
};
use crate::support::{Piece, Server, Step, Within, event_object};

#[tokio::test(start_paused = true)]
async fn given_reconnects_after_frames_with_an_id_then_each_waits_100_ms_again() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        connection(vec![start(1), event(2)]),
        connection(vec![start(2), event(3)]),
        connection(vec![start(3), event(4), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2, 3, 4]);
    // Without the reset the waits are 100, 200 and 400 ms. On the paused
    // clock each gap is the wait alone.
    let gaps = gaps(&server);
    assert!(
        gaps.iter().all(|gap| *gap < Duration::from_millis(350)),
        "{gaps:?}"
    );
    assert_eq!(gaps, [Duration::from_millis(100); 3]);
    assert_eq!(
        last_event_ids(&server),
        [
            None,
            Some("1".to_owned()),
            Some("2".to_owned()),
            Some("3".to_owned())
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn given_frames_two_and_a_half_heartbeats_apart_then_the_connection_is_kept() {
    let pause = || Piece::Pause(Duration::from_millis(250));
    let server = Server::start(vec![Step::Stream(
        vec![EVENT_STREAM, ("gotoes-heartbeat-ms", "100")],
        vec![start(0), pause(), event(1), pause(), event(2), stream_end()],
    )])
    .await;
    // A request timeout below the gaps: the deadline is the heartbeat's.
    let settings = server
        .client()
        .settings()
        .with_request_timeout(Duration::from_millis(200));
    let client = server.client().with_settings(settings);
    let mut stream = client.query_events(Vec::new(), live()).within().await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    assert_eq!(server.received().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn given_a_connection_quiet_for_three_heartbeats_then_it_is_closed_soon_after() {
    let server = Server::start(vec![
        Step::Stream(
            vec![EVENT_STREAM, ("gotoes-heartbeat-ms", "100")],
            vec![start(0), event(1), Piece::Hold],
        ),
        connection(vec![start(1), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    // 300 ms of silence and a wait of 100 ms; ten intervals would be 1.1 s.
    let gaps = gaps(&server);
    assert!(gaps[0] >= Duration::from_millis(300), "{gaps:?}");
    assert!(gaps[0] < Duration::from_millis(800), "{gaps:?}");
    assert_eq!(gaps, [Duration::from_millis(400)], "on the paused clock");
}

#[tokio::test(start_paused = true)]
async fn given_frames_each_within_the_limit_then_together_they_may_pass_it() {
    let server = Server::start(vec![connection(vec![
        start(0),
        event(1),
        event(2),
        event(3),
        stream_end(),
    ])])
    .await;
    let one_frame = format!(
        "id: 3\nevent: quote_received_v1\ndata: {}\n\n",
        event_object(3)
    )
    .len();
    let settings = server
        .client()
        .settings()
        .with_max_response_bytes(one_frame + one_frame / 2);
    let client = server.client().with_settings(settings);
    let mut stream = client.query_events(Vec::new(), live()).within().await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2, 3]);
}

const MS_100: Duration = Duration::from_millis(100);
const MS_200: Duration = Duration::from_millis(200);
const MS_400: Duration = Duration::from_millis(400);

/// A connection that sends a `gotoes.progress` frame, which has no `id`,
/// and closes.
fn progress_only() -> Step {
    connection(vec![send("event: gotoes.progress\ndata: {}\n\n")])
}

#[tokio::test(start_paused = true)]
async fn given_reconnects_that_send_only_a_start_frame_then_each_waits_100_ms_again() {
    let server = Server::start(vec![
        connection(vec![start(0)]),
        connection(vec![start(0)]),
        connection(vec![start(0)]),
        connection(vec![start(0), event(1), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1]);
    // A start frame has an id, and resets the wait as an event does.
    assert_eq!(gaps(&server), [MS_100; 3]);
}

// Changed by founder decision 83: a reconnect that sends an event and no
// start frame was read, and reset the wait; it is now a malformed
// response, after which no connection is made.
#[tokio::test(start_paused = true)]
async fn given_a_reconnect_that_sends_an_event_and_no_start_frame_then_no_further_connection_is_made()
 {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        connection(vec![event(2)]),
        connection(vec![start(2), event(3), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    let error = read_to_error(&mut stream, &[1]).await;
    assert!(matches!(error, Error::Response(_)), "{error:?}");
    assert_eq!(gaps(&server), [MS_100]);
}

#[tokio::test(start_paused = true)]
async fn given_reconnects_answered_200_with_no_frame_with_an_id_then_the_waits_double() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        progress_only(),
        progress_only(),
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    // Neither a 200 nor a frame without an id resets the wait.
    assert_eq!(gaps(&server), [MS_100, MS_200, MS_400]);
}

#[tokio::test(start_paused = true)]
async fn given_reconnects_that_fail_one_after_another_then_the_waits_double() {
    let internal = r#"{"error":{"kind":"internal","message":"restarting"}}"#;
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, internal),
        Step::Hang,
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = open(&server).await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    assert_eq!(gaps(&server), [MS_100, MS_200, MS_400]);
}

// The adversary's round-2 survivor n02 (reviews/T14/adversary.md): the
// waits double to section 7's longest wait, 5 s, and stay there.
#[tokio::test(start_paused = true)]
async fn given_eight_reconnects_that_fail_one_after_another_then_the_waits_double_to_5_s() {
    let internal = r#"{"error":{"kind":"internal","message":"restarting"}}"#;
    let mut steps = vec![connection(vec![start(0), event(1)])];
    steps.extend(vec![
        Step::Reply(StatusCode::SERVICE_UNAVAILABLE, internal);
        8
    ]);
    steps.push(connection(vec![start(1), event(2), stream_end()]));
    let server = Server::start(steps).await;
    let mut stream = open(&server).await;

    // The waits add up to 21.3 s, past the 5 s that `next_item` allows an
    // item. 60 s is above 51.1 s, the sum of the waits doubled with no
    // bound, so that such waits are reported by the gaps compared below.
    // On the paused clock it takes no real time.
    let read = async {
        let mut seqs = Vec::new();
        while let Some(item) = std::future::poll_fn(|context| {
            futures_core::Stream::poll_next(std::pin::Pin::new(&mut stream), context)
        })
        .await
        {
            seqs.push(item.expect("an event").event.metadata.seq.get());
        }
        seqs
    };
    let seqs = read.within_for(Duration::from_mins(1)).await;
    assert_eq!(seqs, [1, 2]);
    let longest = Duration::from_secs(5);
    assert_eq!(
        gaps(&server),
        [
            MS_100,
            MS_200,
            MS_400,
            Duration::from_millis(800),
            Duration::from_millis(1600),
            Duration::from_millis(3200),
            longest,
            longest,
            longest,
        ]
    );
}

// The adversary's survivor q02 of slice T16 (reviews/T16/adversary.md):
// the open's waits double to 5 s, as the reconnects' do.
#[tokio::test(start_paused = true)]
async fn given_an_open_answered_5xx_until_a_retry_deadline_of_12_s_then_its_waits_double_to_5_s() {
    let internal = r#"{"error":{"kind":"internal","message":"restarting"}}"#;
    let server = Server::start(vec![Step::Reply(StatusCode::SERVICE_UNAVAILABLE, internal)]).await;
    let settings = server
        .client()
        .settings()
        .with_retry_deadline(Duration::from_secs(12));
    let client = server.client().with_settings(settings);
    // Attempts start at 0, 0.1, 0.3, 0.7, 1.5, 3.1, 6.3 and 11.3 s, past
    // the 5 s of `within`; without the bound the eighth would start at
    // 12.7 s, after the retry deadline.
    let _stream = client
        .query_events(Vec::new(), live())
        .within_for(Duration::from_secs(17))
        .await;
    assert_eq!(
        gaps(&server),
        [
            MS_100,
            MS_200,
            MS_400,
            Duration::from_millis(800),
            Duration::from_millis(1600),
            Duration::from_millis(3200),
            Duration::from_secs(5),
        ]
    );
}
