//! A live stream from a time, cut before its first event, resumed through
//! the client on the memory store: the start frame has an empty `id`, so
//! the client reconnects with the request as it was and the time is
//! applied again (founder decision 78; `PROTOCOL.md` section 7). No Go
//! test: Go's `sse` handler writes no start frame.

use std::sync::Arc;
use std::time::Duration;

use gotoes::{Clock, EventStore, QueryStart, Start, SystemClock};
use gotoes_server::StreamSettings;

use crate::support::{ITEM_DEADLINE, Recorded, Recorder, live, millis, next_seq, serve};

/// Long enough for the server to close a connection of 200 ms, and short
/// enough that the client's reconnect, 100 ms after it, has not yet been
/// closed in turn.
const PAST_THE_FIRST_CONNECTION: Duration = Duration::from_millis(250);

// New (founder decision 78).
#[tokio::test]
async fn given_a_stream_from_a_time_cut_before_its_first_event_then_the_reconnect_yields_only_the_events_from_the_time()
 {
    let store = Arc::new(Recorder::default());
    store.store().start().expect("started");
    let settings = StreamSettings::default()
        .with_heartbeat(millis(50))
        .with_max_connection_duration(millis(200));
    let client = serve(&store, settings).await;
    store.quote("acme").await;
    store.quote("north").await;
    tokio::time::sleep(Duration::from_millis(5)).await;
    let from = Start::Time(SystemClock.now());
    tokio::time::sleep(Duration::from_millis(5)).await;

    let mut events = client
        .query_events(Vec::new(), live(None).with_start(from.clone()))
        .await;
    let start = next_start(&mut events).await;
    assert_eq!(start, None, "a stream from a time starts at no sequence");
    tokio::time::sleep(PAST_THE_FIRST_CONNECTION).await;
    let appended = store.quote("south").await;

    assert_eq!(next_seq(&mut events).await, appended.get());
    let starts: Vec<Start> = store
        .live_queries()
        .into_iter()
        .map(|options| options.start)
        .collect();
    assert!(starts.len() >= 2, "the client reconnected: {starts:?}");
    assert!(starts.iter().all(|start| *start == from), "{starts:?}");
    tokio::time::sleep(PAST_THE_FIRST_CONNECTION).await;
    let later = store.quote("east").await;
    assert_eq!(next_seq(&mut events).await, later.get());
}

/// Where `events` starts, within the item deadline.
async fn next_start(events: &mut gotoes_client::QueryStream) -> Option<gotoes::Seq> {
    let start = tokio::time::timeout(ITEM_DEADLINE, events.start_after()).await;
    start.expect("within the deadline").expect("a start")
}
