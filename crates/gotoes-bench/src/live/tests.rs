//! Live-delivery latency: what is counted, the streams' opening, the span
//! timed and the failures seen.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gotoes::EventStore;

use super::{PAUSE, measure_live};
use crate::quote::quote;
use crate::targets::{served, stop};
use crate::test_store_tests::{Call, Fault, TestStore, deliveries};

/// A second in nanoseconds: far above any delivery on a local store.
const SECOND: i64 = 1_000_000_000;

fn ids(range: std::ops::Range<usize>) -> Vec<String> {
    range.map(|n| format!("delivery-{n}")).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_one_stream_then_each_counted_event_is_one_sample() {
    let store = Arc::new(TestStore::new());
    let deliveries = measure_live(Arc::clone(&store), 1, 2, 5)
        .await
        .expect("measured");
    assert_eq!(deliveries.each.len(), 5);
    assert_eq!(deliveries.last, deliveries.each);
    assert!(deliveries.each.iter().all(|&sample| sample.abs() < SECOND));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_several_streams_then_each_delivery_is_a_sample_and_the_last_of_each_event_is_its_largest()
 {
    let store = Arc::new(TestStore::new());
    let deliveries = measure_live(Arc::clone(&store), 3, 1, 4)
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
async fn given_the_streams_open_then_the_quotes_and_one_more_are_appended_one_at_a_time() {
    let store = Arc::new(TestStore::new());
    measure_live(Arc::clone(&store), 2, 1, 3)
        .await
        .expect("measured");
    // One warm-up, three counted and the uncounted last.
    assert_eq!(deliveries(&*store).await, ids(0..5));
    let single = Call {
        batch: None,
        id_given: Some(false),
    };
    assert_eq!(*store.calls.lock().expect("not poisoned"), [single; 5]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_events_stored_before_the_streams_open_then_they_are_not_delivered() {
    let store = Arc::new(TestStore::new());
    for n in 100..103 {
        store.add_event(quote(n)).await.expect("appended");
    }
    let measured = measure_live(Arc::clone(&store), 2, 0, 3)
        .await
        .expect("measured");
    assert_eq!(measured.each.len(), 6);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_number_of_events_then_each_append_waits_the_pause_first() {
    let store = Arc::new(TestStore::new());
    let started = Instant::now();
    measure_live(store, 1, 0, 9).await.expect("measured");
    // Ten appends: nine counted and the last.
    assert!(started.elapsed() >= PAUSE * 10, "{:?}", started.elapsed());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_stream_that_delivers_each_event_twice_then_the_measurement_fails() {
    // At least one counted event: with none, the case may end on the last
    // event's first deliveries, before a duplicate arrives.
    for (streams, count) in [(1, 3), (3, 3), (1, 1)] {
        let store = Arc::new(TestStore::new().faulty(Fault::Twice));
        let measured = measure_live(store, streams, 0, count).await;
        assert!(
            measured
                .as_ref()
                .is_err_and(|error| error.to_string().contains("while sequence")),
            "{streams} streams, {count} events: {measured:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_stream_that_yields_an_error_then_the_measurement_fails() {
    // At least one counted event: with none, the case may end on the last
    // event's deliveries, before the error arrives.
    for count in [3, 1] {
        let store = Arc::new(TestStore::new().faulty(Fault::StreamError));
        let measured = measure_live(store, 2, 0, count).await;
        assert!(
            measured
                .as_ref()
                .is_err_and(|error| error.to_string().contains("failed")),
            "{count} events: {measured:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_an_append_that_fails_then_the_measurement_fails() {
    for from in [0, 2, 4] {
        let store = Arc::new(TestStore::new().faulty(Fault::AppendsFailFrom(from)));
        let measured = measure_live(store, 1, 1, 3).await;
        assert!(
            measured
                .as_ref()
                .is_err_and(|error| error.to_string().starts_with("an append failed")),
            "failing from {from}: {measured:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_an_append_that_returns_late_then_the_delivery_is_timed_from_its_return() {
    // The event is stored, and so delivered, 60 ms before the append
    // returns: each sample is about -60 ms.
    let store = Arc::new(TestStore::new().delayed(Duration::ZERO, Duration::from_millis(60)));
    let deliveries = measure_live(store, 2, 0, 3).await.expect("measured");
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
    let store = Arc::new(TestStore::new().delayed(Duration::from_millis(60), Duration::ZERO));
    let deliveries = measure_live(store, 2, 0, 3).await.expect("measured");
    for sample in deliveries.each {
        assert!(
            (-40_000_000..40_000_000).contains(&sample),
            "a delivery as the append returned measured {sample} ns"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_warmup_appends_that_return_late_then_no_sample_is_one_of_them() {
    // The two warm-up appends return 60 ms after their event is stored;
    // the counted ones at once.
    let store = TestStore::new()
        .delayed(Duration::ZERO, Duration::from_millis(60))
        .slow_first(2);
    let deliveries = measure_live(Arc::new(store), 2, 2, 3)
        .await
        .expect("measured");
    assert_eq!(deliveries.each.len(), 6);
    assert!(
        deliveries.each.iter().all(|&sample| sample > -30_000_000),
        "a warm-up delivery was counted: {deliveries:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_served_store_then_its_streams_open_and_deliver_through_the_client() {
    let store = Arc::new(TestStore::new());
    let (client, serving) = served(Arc::clone(&store)).await.expect("served");
    let measured = measure_live(Arc::new(client), 2, 1, 3)
        .await
        .expect("measured");
    stop(serving).await.expect("stopped");
    assert_eq!(measured.each.len(), 6);
    assert!(measured.each.iter().all(|&sample| sample.abs() < SECOND));
    assert_eq!(deliveries(&*store).await, ids(0..5));
    // The server's append route appends one event as a batch of one.
    let through_client = Call {
        batch: Some(1),
        id_given: None,
    };
    assert_eq!(
        *store.calls.lock().expect("not poisoned"),
        [through_client; 5]
    );
}
