//! The waits between attempts: from 100 ms, doubled each time, to at most
//! 5 s, the waits between reconnects of `PROTOCOL.md` section 7; and the
//! retry deadline, after which no attempt starts.

use std::time::Duration;

use super::may_start;
use crate::reconnect_waits::{
    FIRST_WAIT as FIRST_RETRY_DELAY, LONGEST_WAIT as LONGEST_RETRY_DELAY, next_wait as next_delay,
};

#[test]
fn given_each_wait_then_the_next_is_twice_it_up_to_5_s() {
    assert_eq!(FIRST_RETRY_DELAY, Duration::from_millis(100));
    assert_eq!(LONGEST_RETRY_DELAY, Duration::from_secs(5));
    let mut delay = FIRST_RETRY_DELAY;
    let mut waits = Vec::new();
    for _ in 0..8 {
        waits.push(delay.as_millis());
        delay = next_delay(delay);
    }
    assert_eq!(waits, [100, 200, 400, 800, 1600, 3200, 5000, 5000]);
}

#[test]
fn given_a_wait_just_under_half_the_last_then_the_next_is_twice_it() {
    let below = Duration::from_millis(2499);
    assert_eq!(next_delay(below), Duration::from_millis(4998));
    assert_eq!(next_delay(Duration::from_millis(2500)), LONGEST_RETRY_DELAY);
    assert_eq!(next_delay(Duration::MAX), LONGEST_RETRY_DELAY);
}

#[test]
fn given_an_attempt_that_would_start_at_the_retry_deadline_then_it_may_and_after_it_it_may_not() {
    let ms = Duration::from_millis;
    assert!(may_start(ms(150), ms(100), ms(250)));
    assert!(!may_start(ms(151), ms(100), ms(250)));
    assert!(may_start(ms(0), ms(100), ms(100)));
    assert!(!may_start(ms(0), ms(100), ms(99)));
    assert!(!may_start(
        Duration::MAX,
        ms(100),
        Duration::MAX.saturating_sub(ms(1))
    ));
    assert!(may_start(Duration::MAX, ms(100), Duration::MAX));
}
