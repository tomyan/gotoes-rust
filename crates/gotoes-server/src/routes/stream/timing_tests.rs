//! The route's timers: when heartbeats are sent, and when the maximum
//! duration of a connection ends the response. Most run on Tokio's paused
//! clock, which moves only when every task waits, so a time read is exact.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use super::support_tests::{Paced, Spy, Spying, router, stream};
use crate::{NonZeroDuration, StreamSettings};

fn millis(value: u64) -> NonZeroDuration {
    NonZeroDuration::new(Duration::from_millis(value)).expect("not zero")
}

const HEARTBEAT: &str = ": heartbeat\n\n";

#[tokio::test(start_paused = true)]
async fn given_a_body_not_read_for_several_intervals_then_one_heartbeat_is_sent_and_the_next_keep_their_times()
 {
    let spy = Spy::started();
    let settings = StreamSettings::default().with_heartbeat(millis(10));
    let opened_at = Instant::now();
    let mut opened = stream(&router(&spy, settings), "{}", None).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));

    tokio::time::sleep(Duration::from_millis(35)).await;

    assert_eq!(opened.frame().await.as_deref(), Some(HEARTBEAT));
    assert_eq!(opened_at.elapsed(), Duration::from_millis(35));
    assert_eq!(opened.frame().await.as_deref(), Some(HEARTBEAT));
    assert_eq!(opened_at.elapsed(), Duration::from_millis(40));
}

#[tokio::test(start_paused = true)]
async fn given_events_more_often_than_the_heartbeat_then_heartbeats_keep_their_interval() {
    let spy = Spy::started();
    let settings = StreamSettings::default().with_heartbeat(millis(10));
    let opened_at = Instant::now();
    let mut opened = stream(
        &router(&spy, settings),
        r#"{"options": {"from_now": true}}"#,
        None,
    )
    .await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let appender = Arc::clone(&spy);
    tokio::spawn(async move {
        for _ in 0..6 {
            tokio::time::sleep(Duration::from_millis(6)).await;
            appender.quote("owner-a", "acme").await;
        }
    });

    let mut heartbeats = Vec::new();
    while heartbeats.len() < 3 {
        let frame = opened.frame().await.expect("a frame");
        if frame == HEARTBEAT {
            heartbeats.push(opened_at.elapsed());
        }
    }

    let want = [10, 20, 30].map(Duration::from_millis);
    assert_eq!(heartbeats, want);
}

#[tokio::test(start_paused = true)]
async fn given_a_store_that_answers_slowly_then_the_maximum_duration_is_counted_from_the_request() {
    let store = Arc::new(Paced {
        delay: Duration::from_millis(60),
        ready: false,
    });
    let settings = StreamSettings::default().with_max_connection_duration(millis(100));
    let opened_at = Instant::now();
    let mut opened = stream(&router(&store, settings), "{}", None).await;
    assert_eq!(opened_at.elapsed(), Duration::from_millis(60));
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));

    assert_eq!(opened.frame().await, None);
    assert_eq!(opened_at.elapsed(), Duration::from_millis(100));
}

#[tokio::test]
async fn given_a_store_with_an_event_always_ready_then_the_maximum_duration_still_ends_the_body() {
    let store = Arc::new(Paced {
        delay: Duration::ZERO,
        ready: true,
    });
    let settings = StreamSettings::default().with_max_connection_duration(millis(50));
    let mut opened = stream(&router(&store, settings), "{}", None).await;
    // The body is always ready, so it never yields to the runtime and a
    // timeout around it could not fire: the deadline is read here.
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    let mut frames = 0_u64;
    while opened.frame().await.is_some() {
        frames += 1;
        assert!(
            std::time::Instant::now() < deadline,
            "the body did not end; {frames} frames"
        );
    }
    assert!(frames > 1, "{frames}");
}

#[tokio::test]
async fn given_the_longest_durations_then_a_stream_is_served() {
    let spy = Spy::started();
    let longest = NonZeroDuration::new(Duration::MAX).expect("not zero");
    let settings = StreamSettings::default()
        .with_heartbeat(longest)
        .with_max_connection_duration(longest);
    spy.quote("owner-a", "acme").await;

    let mut opened = stream(&router(&spy, settings), "{}", None).await;

    assert_eq!(opened.headers["gotoes-heartbeat-ms"], "946080000000");
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 1\n"));
}
