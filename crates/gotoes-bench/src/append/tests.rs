//! Append latency: what is counted, what is appended, and the span timed.

use std::time::Duration;

use gotoes::Seq;

use super::{check_sequences, measure_appends};
use crate::delayed_tests::{Delayed, deliveries};

const NONE: Duration = Duration::ZERO;

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

#[tokio::test]
async fn given_single_appends_then_each_counted_call_is_a_sample_and_every_call_appends() {
    let store = Delayed::new(NONE, NONE);
    let samples = measure_appends(&store, 1, 3, 5).await.expect("measured");
    assert_eq!(samples.len(), 5);
    assert!(samples.iter().all(|&sample| sample > 0), "{samples:?}");
    let ids = deliveries(&store).await;
    let expected: Vec<String> = (0..8).map(|n| format!("delivery-{n}")).collect();
    assert_eq!(ids, expected);
}

#[tokio::test]
async fn given_batches_then_each_call_appends_a_batch_of_the_quotes_after_the_last() {
    let store = Delayed::new(NONE, NONE);
    let samples = measure_appends(&store, 10, 2, 3).await.expect("measured");
    assert_eq!(samples.len(), 3);
    let ids = deliveries(&store).await;
    let expected: Vec<String> = (0..50).map(|n| format!("delivery-{n}")).collect();
    assert_eq!(ids, expected);
}

#[tokio::test]
async fn given_no_warmup_then_every_call_is_counted() {
    let store = Delayed::new(NONE, NONE);
    let samples = measure_appends(&store, 1, 0, 4).await.expect("measured");
    assert_eq!(samples.len(), 4);
    assert_eq!(deliveries(&store).await.len(), 4);
}

#[tokio::test]
async fn given_an_append_that_waits_before_and_after_the_store_then_the_sample_holds_both_waits() {
    let store = Delayed::new(Duration::from_millis(15), Duration::from_millis(25));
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
