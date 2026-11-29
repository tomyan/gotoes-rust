//! Tests for the protocol's numbers (`PROTOCOL.md` sections 2, 9 and 11).

use std::time::Duration;

use super::{
    DEFAULT_WAIT_TIMEOUT_MS, FRAME_WRITE_TIMEOUT, HEARTBEAT_INTERVAL, MAX_BATCH_EVENTS,
    MAX_FILTER_VALUES, MAX_LIVE_CONNECTION, MAX_QUERY_FILTERS, MAX_REQUEST_BODY_BYTES,
    MAX_SEQUENCE, MAX_WAIT_TIMEOUT_MS, wait_timeout_ms,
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
    assert_eq!(DEFAULT_WAIT_TIMEOUT_MS, 5_000);
    assert_eq!(MAX_WAIT_TIMEOUT_MS, 60_000);
    assert_eq!(MAX_LIVE_CONNECTION, Duration::from_mins(5));
    assert_eq!(HEARTBEAT_INTERVAL, Duration::from_secs(15));
    assert_eq!(FRAME_WRITE_TIMEOUT, Duration::from_secs(15));
}

#[test]
fn given_a_wait_then_the_time_limit_is_the_default_when_absent_and_capped() {
    assert_eq!(wait_timeout_ms(None), 5_000);
    for (requested, wanted) in [
        (0, 0),
        (1, 1),
        (4_999, 4_999),
        (5_000, 5_000),
        (5_001, 5_001),
        (59_999, 59_999),
        (60_000, 60_000),
        (60_001, 60_000),
        (u64::MAX, 60_000),
    ] {
        assert_eq!(wait_timeout_ms(Some(requested)), wanted, "{requested}");
    }
}
