//! The numbers of `PROTOCOL.md`, section 7, each against the sentence that
//! states it.

use std::time::Duration;

use super::{
    HEARTBEAT_INTERVALS_UNTIL_CLOSED, HEARTBEAT_MS_HEADER, RECONNECT_WAIT_FACTOR,
    RECONNECT_WAIT_INITIAL, RECONNECT_WAIT_MAX,
};

#[test]
fn given_the_heartbeat_header_then_its_name_is_the_documents() {
    // "the server states its interval in the `GoToES-Heartbeat-Ms` response header"
    assert_eq!(HEARTBEAT_MS_HEADER, "GoToES-Heartbeat-Ms");
}

#[test]
fn given_a_silent_connection_then_three_heartbeat_intervals_close_it() {
    // "It must treat a connection with no frame for three heartbeat intervals as closed"
    assert_eq!(HEARTBEAT_INTERVALS_UNTIL_CLOSED, 3);
}

#[test]
fn given_the_reconnect_waits_then_they_start_at_100_ms_and_double_to_5_s() {
    // "Between attempts it waits, starting at 100 ms and doubling to at most 5 s."
    assert_eq!(RECONNECT_WAIT_INITIAL, Duration::from_millis(100));
    assert_eq!(RECONNECT_WAIT_FACTOR, 2);
    assert_eq!(RECONNECT_WAIT_MAX, Duration::from_secs(5));
}
