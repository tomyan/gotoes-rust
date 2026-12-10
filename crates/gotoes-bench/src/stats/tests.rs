//! The summary's percentiles and the signed time between two instants.

use std::time::{Duration, Instant};

use super::{Summary, nanos, signed_nanos};

#[test]
fn given_no_samples_then_there_is_no_summary() {
    assert_eq!(Summary::of(&[]), None);
}

#[test]
fn given_one_sample_then_every_figure_is_that_sample() {
    assert_eq!(
        Summary::of(&[7]),
        Some(Summary {
            count: 1,
            median: 7,
            p90: 7,
            p99: 7,
            max: 7
        })
    );
}

#[test]
fn given_a_hundred_samples_out_of_order_then_each_percentile_is_the_sample_at_its_rank() {
    // 1..=100 shuffled by a fixed stride: the sample at rank r is r.
    let samples: Vec<i64> = (0..100).map(|i| (i * 37) % 100 + 1).collect();
    assert_eq!(
        Summary::of(&samples),
        Some(Summary {
            count: 100,
            median: 50,
            p90: 90,
            p99: 99,
            max: 100
        })
    );
}

#[test]
fn given_a_count_that_is_not_a_multiple_of_a_hundred_then_the_rank_is_rounded_up() {
    // n = 7: ranks ceil(3.5) = 4, ceil(6.3) = 7, ceil(6.93) = 7.
    let summary = Summary::of(&[70, 10, 60, 20, 50, 30, 40]).expect("a summary");
    assert_eq!((summary.median, summary.p90, summary.p99), (40, 70, 70));
    // n = 11: ranks ceil(5.5) = 6, ceil(9.9) = 10, ceil(10.89) = 11.
    let samples: Vec<i64> = (1..=11).rev().collect();
    let summary = Summary::of(&samples).expect("a summary");
    assert_eq!((summary.median, summary.p90, summary.p99), (6, 10, 11));
    // n = 200: ranks 100, 180 and 198, each exact.
    let samples: Vec<i64> = (1..=200).collect();
    let summary = Summary::of(&samples).expect("a summary");
    assert_eq!((summary.median, summary.p90, summary.p99), (100, 180, 198));
}

#[test]
fn given_samples_below_zero_then_they_are_ordered_as_numbers() {
    let summary = Summary::of(&[-5, 3, -20, 1]).expect("a summary");
    assert_eq!(
        summary,
        Summary {
            count: 4,
            median: -5,
            p90: 3,
            p99: 3,
            max: 3
        }
    );
}

#[test]
fn given_a_duration_then_its_nanoseconds_are_exact() {
    assert_eq!(nanos(Duration::from_micros(1_500)), 1_500_000);
    assert_eq!(nanos(Duration::new(3, 7)), 3_000_000_007);
    assert_eq!(nanos(Duration::MAX), i64::MAX);
}

#[test]
fn given_two_instants_then_the_signed_time_between_them_has_the_sign_of_their_order() {
    let earlier = Instant::now();
    let later = earlier + Duration::from_micros(250);
    assert_eq!(signed_nanos(earlier, later), 250_000);
    assert_eq!(signed_nanos(later, earlier), -250_000);
    assert_eq!(signed_nanos(later, later), 0);
}
