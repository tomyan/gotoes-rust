//! Tests for the protocol's numbers (`PROTOCOL.md` sections 2 and 9).

use std::time::Duration;

use super::{DEFAULT_WAIT_TIMEOUT, MAX_SEQUENCE, wait_timeout};

#[test]
fn given_section_2_then_the_highest_sequence_is_the_number_written_there() {
    assert_eq!(MAX_SEQUENCE, 9_007_199_254_740_991);
}

#[test]
fn given_section_9_then_the_wait_s_default_is_the_number_written_there() {
    assert_eq!(DEFAULT_WAIT_TIMEOUT.as_millis(), 5_000);
}

#[test]
fn given_a_wait_then_the_time_limit_is_the_default_when_absent_and_capped() {
    let cap = Duration::from_mins(1);
    assert_eq!(wait_timeout(None, cap).as_millis(), 5_000);
    let nano = Duration::from_nanos(1);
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
        assert_eq!(wait_timeout(Some(requested), cap), wanted, "{requested:?}");
    }
}

#[test]
fn given_a_cap_below_the_default_then_the_default_is_lowered_to_it() {
    for cap in [
        Duration::from_nanos(1),
        Duration::from_millis(4_999),
        Duration::from_secs(2),
    ] {
        assert_eq!(wait_timeout(None, cap), cap, "{cap:?}");
        assert_eq!(wait_timeout(Some(Duration::from_secs(6)), cap), cap);
        assert_eq!(wait_timeout(Some(Duration::ZERO), cap), Duration::ZERO);
    }
}

#[test]
fn given_a_cap_at_or_above_the_default_then_only_a_higher_request_is_lowered() {
    for cap in [
        Duration::from_secs(5),
        Duration::from_mins(10),
        Duration::MAX,
    ] {
        assert_eq!(wait_timeout(None, cap), DEFAULT_WAIT_TIMEOUT, "{cap:?}");
        let requested = Duration::from_secs(4);
        assert_eq!(wait_timeout(Some(requested), cap), requested);
    }
    let cap = Duration::from_mins(10);
    assert_eq!(
        wait_timeout(Some(Duration::from_mins(9)), cap),
        Duration::from_mins(9)
    );
    assert_eq!(wait_timeout(Some(Duration::from_mins(11)), cap), cap);
}
