//! The request limits of `PROTOCOL.md` section 11 (founder decision 31).
//! Go has no such limits; the values are the section's.

use std::num::NonZeroUsize;
use std::time::Duration;

use super::RequestLimits;
use crate::NonZeroDuration;

fn count(value: usize) -> NonZeroUsize {
    NonZeroUsize::new(value).expect("a test's count is not zero")
}

fn duration(value: Duration) -> NonZeroDuration {
    NonZeroDuration::new(value).expect("a test's duration is not zero")
}

#[test]
fn given_section_11_then_each_default_is_the_number_written_there() {
    assert_eq!(RequestLimits::DEFAULT_MAX_BODY_BYTES.get(), 16_777_216);
    assert_eq!(RequestLimits::DEFAULT_MAX_BATCH_EVENTS.get(), 1_000);
    assert_eq!(
        RequestLimits::DEFAULT_MAX_WAIT_TIMEOUT.get(),
        Duration::from_mins(1)
    );
    let limits = RequestLimits::default();
    assert_eq!(limits.max_body_bytes.get(), 16_777_216);
    assert_eq!(limits.max_batch_events.get(), 1_000);
    assert_eq!(limits.max_wait_timeout.get(), Duration::from_mins(1));
}

#[test]
fn given_each_setter_then_it_changes_its_limit_and_no_other() {
    let defaults = RequestLimits::default();
    for value in [1, 2, 999, 1_001, 16_777_215, usize::MAX] {
        let body = defaults.with_max_body_bytes(count(value));
        assert_eq!(
            (
                body.max_body_bytes.get(),
                body.max_batch_events,
                body.max_wait_timeout
            ),
            (value, defaults.max_batch_events, defaults.max_wait_timeout)
        );
        let batch = defaults.with_max_batch_events(count(value));
        assert_eq!(
            (
                batch.max_body_bytes,
                batch.max_batch_events.get(),
                batch.max_wait_timeout
            ),
            (defaults.max_body_bytes, value, defaults.max_wait_timeout)
        );
    }
    for value in [
        Duration::from_nanos(1),
        Duration::from_secs(59),
        Duration::MAX,
    ] {
        let wait = defaults.with_max_wait_timeout(duration(value));
        assert_eq!(
            (
                wait.max_body_bytes,
                wait.max_batch_events,
                wait.max_wait_timeout.get()
            ),
            (defaults.max_body_bytes, defaults.max_batch_events, value)
        );
    }
}
