//! Live-delivery latency: what is counted, the streams' opening, and the
//! span timed.

use std::sync::Arc;
use std::time::Duration;

use super::measure_live;
use crate::delayed_tests::{Delayed, Doubled, deliveries};
use crate::targets::{served, stop};

const NONE: Duration = Duration::ZERO;
const PAUSE: Duration = Duration::from_millis(1);

/// A second in nanoseconds: far above any delivery on a local store.
const SECOND: i64 = 1_000_000_000;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_one_stream_then_each_counted_event_is_one_sample() {
    let store = Arc::new(Delayed::new(NONE, NONE));
    let deliveries = measure_live(Arc::clone(&store), 1, 2, 5, PAUSE)
        .await
        .expect("measured");
    assert_eq!(deliveries.each.len(), 5);
    assert_eq!(deliveries.last, deliveries.each);
    assert!(deliveries.each.iter().all(|&sample| sample.abs() < SECOND));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_several_streams_then_each_delivery_is_a_sample_and_the_last_of_each_event_is_its_largest()
 {
    let store = Arc::new(Delayed::new(NONE, NONE));
    let deliveries = measure_live(Arc::clone(&store), 3, 1, 4, PAUSE)
        .await
        .expect("measured");
    assert_eq!(deliveries.each.len(), 12);
    assert_eq!(deliveries.last.len(), 4);
    for (event, last) in deliveries.last.iter().enumerate() {
        let group = &deliveries.each[event * 3..event * 3 + 3];
        assert_eq!(Some(last), group.iter().max(), "{deliveries:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_the_streams_open_then_the_quotes_are_appended_in_order_and_nothing_else() {
    let store = Arc::new(Delayed::new(NONE, NONE));
    measure_live(Arc::clone(&store), 2, 1, 3, PAUSE)
        .await
        .expect("measured");
    let ids = deliveries(&*store).await;
    assert_eq!(
        ids,
        ["delivery-0", "delivery-1", "delivery-2", "delivery-3"]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_stream_that_delivers_each_event_twice_then_the_measurement_fails() {
    for streams in [1, 3] {
        let store = Arc::new(Doubled::new());
        let measured = measure_live(store, streams, 0, 3, PAUSE).await;
        assert!(
            measured
                .as_ref()
                .is_err_and(|error| error.to_string().contains("while sequence")),
            "{streams} streams: {measured:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_an_append_that_returns_late_then_the_delivery_is_timed_from_its_return() {
    // The event is stored, and so delivered, 60 ms before the append
    // returns: each sample is about -60 ms.
    let store = Arc::new(Delayed::new(NONE, Duration::from_millis(60)));
    let deliveries = measure_live(store, 2, 0, 3, PAUSE).await.expect("measured");
    for sample in deliveries.each {
        assert!(
            (-SECOND..-40_000_000).contains(&sample),
            "a delivery 60 ms before the return measured {sample} ns"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_an_append_that_starts_late_then_the_wait_before_it_is_not_timed() {
    // The append waits 60 ms before it stores the event and returns at
    // once: each sample is near zero.
    let store = Arc::new(Delayed::new(Duration::from_millis(60), NONE));
    let deliveries = measure_live(store, 2, 0, 3, PAUSE).await.expect("measured");
    for sample in deliveries.each {
        assert!(
            (-40_000_000..40_000_000).contains(&sample),
            "a delivery as the append returned measured {sample} ns"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_served_store_then_its_streams_open_and_deliver_through_the_client() {
    let store = Arc::new(Delayed::new(NONE, NONE).inner);
    let (client, serving) = served(Arc::clone(&store)).await.expect("served");
    let measured = measure_live(Arc::new(client), 2, 1, 3, PAUSE)
        .await
        .expect("measured");
    stop(serving).await.expect("stopped");
    assert_eq!(measured.each.len(), 6);
    assert!(measured.each.iter().all(|&sample| sample.abs() < SECOND));
    let ids = deliveries(&*store).await;
    assert_eq!(
        ids,
        ["delivery-0", "delivery-1", "delivery-2", "delivery-3"]
    );
}
