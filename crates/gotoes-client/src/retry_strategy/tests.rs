//! The retry strategy's default and its `with_` method. New in slice Q2:
//! Go's client has no retry strategy.

use super::RetryStrategy;

#[test]
fn given_the_default_then_it_does_not_top_up() {
    assert!(!RetryStrategy::default().top_up_to_n);
}

#[test]
fn given_with_top_up_to_n_then_it_sets_the_field_either_way() {
    let topped = RetryStrategy::default().with_top_up_to_n(true);
    assert!(topped.top_up_to_n);
    assert_eq!(topped.with_top_up_to_n(false), RetryStrategy::default());
}
