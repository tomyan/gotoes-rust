//! Append latency: what is counted, what is appended, and the span timed.

use std::time::Duration;

use gotoes::Seq;

use super::{check_sequences, measure_appends};
use crate::test_store_tests::{Call, Fault, TestStore, deliveries};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

fn ids(range: std::ops::Range<usize>) -> Vec<String> {
    range.map(|n| format!("delivery-{n}")).collect()
}

#[tokio::test]
async fn given_single_appends_then_each_counted_call_is_a_sample_and_every_call_appends_one_event()
{
    let store = TestStore::new();
    let samples = measure_appends(&store, 1, 3, 5).await.expect("measured");
    assert_eq!(samples.len(), 5);
    assert!(samples.iter().all(|&sample| sample > 0), "{samples:?}");
    assert_eq!(deliveries(&store).await, ids(0..8));
    let single = Call {
        batch: None,
        id_given: Some(false),
    };
    assert_eq!(*store.calls.lock().expect("not poisoned"), [single; 8]);
}

#[tokio::test]
async fn given_batches_then_each_call_is_one_batch_of_the_quotes_after_the_last() {
    let store = TestStore::new();
    let samples = measure_appends(&store, 10, 2, 3).await.expect("measured");
    assert_eq!(samples.len(), 3);
    assert_eq!(deliveries(&store).await, ids(0..50));
    let batch = Call {
        batch: Some(10),
        id_given: None,
    };
    assert_eq!(*store.calls.lock().expect("not poisoned"), [batch; 5]);
}

#[tokio::test]
async fn given_no_warmup_then_every_call_is_counted() {
    let store = TestStore::new();
    let samples = measure_appends(&store, 1, 0, 4).await.expect("measured");
    assert_eq!(samples.len(), 4);
    assert_eq!(deliveries(&store).await.len(), 4);
}

#[tokio::test]
async fn given_slow_warmup_calls_then_no_sample_is_one_of_them() {
    // The first three calls each take at least 30 ms; the rest do not.
    for size in [1, 10] {
        let store = TestStore::new()
            .delayed(Duration::ZERO, Duration::from_millis(30))
            .slow_first(3);
        let samples = measure_appends(&store, size, 3, 4).await.expect("measured");
        assert_eq!(samples.len(), 4);
        assert!(
            samples.iter().all(|&sample| sample < 20_000_000),
            "a warm-up call was counted: {samples:?}"
        );
    }
}

#[tokio::test]
async fn given_an_append_that_waits_before_and_after_the_store_then_the_sample_holds_both_waits() {
    let store = TestStore::new().delayed(Duration::from_millis(15), Duration::from_millis(25));
    for size in [1, 10] {
        let samples = measure_appends(&store, size, 0, 2).await.expect("measured");
        for sample in samples {
            assert!(
                (40_000_000..1_000_000_000).contains(&sample),
                "a call that waits 40 ms took {sample} ns"
            );
        }
    }
}

#[tokio::test]
async fn given_an_append_that_fails_then_the_measurement_fails() {
    for size in [1, 10] {
        let store = TestStore::new().faulty(Fault::AppendsFailFrom(2));
        let measured = measure_appends(&store, size, 1, 3).await;
        assert!(
            measured
                .as_ref()
                .is_err_and(|error| error.to_string().starts_with("an append failed")),
            "{measured:?}"
        );
    }
}

#[test]
fn given_as_many_sequences_as_events_each_above_the_last_then_the_last_is_returned() {
    assert_eq!(
        check_sequences(None, &[seq(1), seq(2), seq(5)], 3),
        Ok(Some(seq(5)))
    );
    assert_eq!(
        check_sequences(Some(seq(5)), &[seq(6)], 1),
        Ok(Some(seq(6)))
    );
}

#[test]
fn given_too_few_or_too_many_sequences_then_the_append_fails() {
    for sequences in [vec![seq(1)], vec![seq(1), seq(2), seq(3)]] {
        let checked = check_sequences(None, &sequences, 2);
        assert!(
            checked
                .as_ref()
                .is_err_and(|error| error.to_string().contains("returned")),
            "{checked:?}"
        );
    }
}

#[test]
fn given_a_sequence_not_above_the_one_before_then_the_append_fails() {
    for (last, sequences) in [
        (Some(seq(4)), vec![seq(4)]),
        (Some(seq(4)), vec![seq(3)]),
        (None, vec![seq(2), seq(2)]),
        (None, vec![seq(3), seq(1)]),
        (Some(seq(1)), vec![seq(2), seq(2)]),
    ] {
        let size = sequences.len();
        let checked = check_sequences(last, &sequences, size);
        assert!(checked.is_err(), "{last:?} then {sequences:?}: {checked:?}");
    }
}
