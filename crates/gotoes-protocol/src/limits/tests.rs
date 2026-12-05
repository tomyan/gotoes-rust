//! Tests for the protocol's numbers (`PROTOCOL.md` sections 2, 9 and 11).

use std::time::Duration;

use super::{
    DEFAULT_WAIT_TIMEOUT, HEARTBEAT_INTERVAL, MAX_BATCH_EVENTS, MAX_FILTER_VALUES,
    MAX_QUERY_FILTERS, MAX_REQUEST_BODY_BYTES, MAX_SEQUENCE, MAX_WAIT_TIMEOUT, wait_timeout,
};

#[test]
fn given_sections_2_and_11_then_each_constant_is_the_number_written_there() {
    assert_eq!(MAX_SEQUENCE, 9_007_199_254_740_991);
    assert_eq!(MAX_REQUEST_BODY_BYTES, 16_777_216);
    assert_eq!(MAX_BATCH_EVENTS, 1_000);
    assert_eq!(MAX_QUERY_FILTERS, 64);
    assert_eq!(MAX_FILTER_VALUES, 100);
}

#[test]
fn given_sections_9_and_11_then_each_time_limit_is_the_number_written_there() {
    assert_eq!(DEFAULT_WAIT_TIMEOUT.as_millis(), 5_000);
    assert_eq!(MAX_WAIT_TIMEOUT.as_millis(), 60_000);
    assert_eq!(HEARTBEAT_INTERVAL, Duration::from_secs(15));
}

#[test]
fn given_a_wait_then_the_time_limit_is_the_default_when_absent_and_capped() {
    assert_eq!(wait_timeout(None).as_millis(), 5_000);
    let nano = Duration::from_nanos(1);
    let cap = Duration::from_mins(1);
    let below_cap = Duration::from_nanos(59_999_999_999);
    for (requested, wanted) in [
        (Duration::ZERO, Duration::ZERO),
        (nano, nano),
        (Duration::from_millis(1), Duration::from_millis(1)),
        (Duration::from_millis(4_999), Duration::from_millis(4_999)),
        (Duration::from_secs(5), Duration::from_secs(5)),
        (Duration::from_millis(5_001), Duration::from_millis(5_001)),
        (Duration::from_millis(59_999), Duration::from_millis(59_999)),
        (below_cap, below_cap),
        (cap, cap),
        (Duration::from_nanos(60_000_000_001), cap),
        (Duration::from_millis(60_001), cap),
        (Duration::from_millis(u64::MAX), cap),
        (Duration::MAX, cap),
    ] {
        assert_eq!(wait_timeout(Some(requested)), wanted, "{requested:?}");
    }
}
