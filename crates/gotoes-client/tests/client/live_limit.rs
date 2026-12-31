//! A live stream with a limit (founder decision 87): each reconnect sends
//! the limit less the events received, and a connection that closes once
//! the limit is reached ends the stream. Go has no limit, so no Go test is
//! ported here.

use std::num::NonZeroU32;

use gotoes::{EventStore, Start};

use crate::live_support::{
    connection, event, live, read_to_end, start, start_with_window, stream_end,
};
use crate::support::{Server, Within, query_parameter, window_of};

fn limited(limit: u32) -> gotoes::QueryOptions {
    live().with_limit(NonZeroU32::new(limit).expect("not zero"))
}

#[tokio::test(start_paused = true)]
async fn given_a_limit_when_a_connection_closes_then_the_reconnect_sends_what_remains() {
    let server = Server::start(vec![
        connection(vec![
            start_with_window(0, &window_of(1, 2)),
            event(1),
            event(2),
        ]),
        connection(vec![start(2), event(3), event(4), stream_end()]),
    ])
    .await;
    let options = limited(4).with_start(Start::LatestN(NonZeroU32::new(9).expect("not zero")));
    let mut stream = server
        .client()
        .query_events(Vec::new(), options)
        .within()
        .await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2, 3, 4]);
    let received = server.received();
    assert_eq!(received.len(), 2);
    let first = query_parameter(&received[0].target);
    assert_eq!(
        first["options"],
        serde_json::json!({"latest_n": 9, "limit": 4})
    );
    let second = query_parameter(&received[1].target);
    assert_eq!(
        second["options"],
        serde_json::json!({"latest_n": 9, "limit": 2})
    );
    assert_eq!(received[1].headers["last-event-id"], "2");
}

#[tokio::test(start_paused = true)]
async fn given_a_connection_that_closes_after_the_last_event_of_the_limit_then_the_stream_ends() {
    let server = Server::start(vec![connection(vec![start(0), event(1), event(2)])]).await;
    let mut stream = server
        .client()
        .query_events(Vec::new(), limited(2))
        .within()
        .await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    assert_eq!(server.received().len(), 1, "no reconnect");
}

#[tokio::test(start_paused = true)]
async fn given_no_limit_when_a_connection_closes_then_the_reconnect_sends_none() {
    let server = Server::start(vec![
        connection(vec![start(0), event(1)]),
        connection(vec![start(1), event(2), stream_end()]),
    ])
    .await;
    let mut stream = server
        .client()
        .query_events(Vec::new(), live())
        .within()
        .await;
    assert_eq!(read_to_end(&mut stream).await, [1, 2]);
    let second = query_parameter(&server.received()[1].target);
    assert_eq!(second["options"], serde_json::json!({}));
}
