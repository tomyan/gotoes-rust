//! The alarm's times: the first whole millisecond an expired event is
//! erasable, the retry after a failed erasure, and the time an alarm
//! names. Not in Go, whose stores erase on a fixed interval.

use gotoes::{ErasureConfig, EventKey, EventMetadata, Seq};
use time::macros::datetime;
use time::{Duration, OffsetDateTime, PrimitiveDateTime, UtcOffset};

use super::{alarm_at, retry_at, time_of};

/// The milliseconds since 1970 of `at`, a whole millisecond.
fn millis(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).expect("a millisecond")
}

/// Metadata of an event that expires at `expires`.
fn expiring(expires: OffsetDateTime) -> EventMetadata {
    let key = EventKey {
        owner: "carrier:acme".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: "quote-1".to_owned(),
    };
    let seq = Seq::try_from(1).expect("a sequence");
    let mut metadata = EventMetadata::new(seq, key, expires, "quote_received_v1");
    metadata.erasure = Some(ErasureConfig::at(expires));
    metadata
}

#[test]
fn given_an_expiry_on_a_millisecond_then_the_alarm_is_the_next_millisecond_after_the_margin() {
    let expires = datetime!(2027-03-03 12:00 UTC);

    let at = alarm_at(expires).expect("an alarm");

    assert_eq!(at, millis(datetime!(2027-03-03 12:05:00.001 UTC)));
}

#[test]
fn given_an_expiry_inside_a_millisecond_then_the_alarm_is_the_next_whole_millisecond() {
    let expires = datetime!(2027-03-03 12:00:00.000000250 UTC);

    let at = alarm_at(expires).expect("an alarm");

    assert_eq!(at, millis(datetime!(2027-03-03 12:05:00.001 UTC)));
}

#[test]
fn given_an_expiry_in_another_offset_then_the_alarm_is_the_same_instant() {
    let offset = UtcOffset::from_hms(5, 30, 0).expect("an offset");
    let expires = datetime!(2027-03-03 12:00 UTC).to_offset(offset);

    assert_eq!(alarm_at(expires), alarm_at(datetime!(2027-03-03 12:00 UTC)));
}

#[test]
fn given_an_expiry_before_1970_then_the_alarm_rounds_towards_the_future() {
    let expires = datetime!(1969-12-31 23:50:00.0000005 UTC);

    let at = alarm_at(expires).expect("an alarm");

    assert_eq!(at, millis(datetime!(1969-12-31 23:55:00.001 UTC)));
}

// The alarm is the first millisecond at which the event is erasable, and
// the millisecond before it is not.
#[test]
fn given_the_alarm_time_then_the_event_is_erasable_then_and_not_a_millisecond_before() {
    for expires in [
        datetime!(2027-03-03 12:00 UTC),
        datetime!(2027-03-03 12:00:00.000999999 UTC),
        datetime!(2027-03-03 12:00:00.999 UTC),
    ] {
        let metadata = expiring(expires);
        let at = time_of(alarm_at(expires).expect("an alarm")).expect("a time");

        assert!(metadata.is_erasable(at), "{expires}");
        assert!(
            !metadata.is_erasable(at - Duration::MILLISECOND),
            "{expires}"
        );
    }
}

#[test]
fn given_an_expiry_whose_due_time_is_past_the_latest_time_then_there_is_no_alarm() {
    let latest = PrimitiveDateTime::MAX.assume_utc();

    assert_eq!(alarm_at(latest), None);
    assert_eq!(alarm_at(latest - Duration::minutes(4)), None);
    assert!(alarm_at(latest - Duration::minutes(6)).is_some());
}

#[test]
fn given_a_failed_run_then_the_retry_is_one_interval_later_rounded_up() {
    let on_millisecond = datetime!(2027-03-03 12:00:00.002 UTC);
    let inside = datetime!(2027-03-03 12:00:00.002000001 UTC);

    assert_eq!(
        retry_at(on_millisecond),
        Some(millis(datetime!(2027-03-03 12:01:00.002 UTC)))
    );
    assert_eq!(
        retry_at(inside),
        Some(millis(datetime!(2027-03-03 12:01:00.003 UTC)))
    );
}

#[test]
fn given_a_failed_run_before_1970_then_the_retry_is_rounded_up_too() {
    let on_millisecond = datetime!(1969-12-31 23:58:00.001 UTC);
    let inside = datetime!(1969-12-31 23:58:00.0000005 UTC);

    assert_eq!(
        retry_at(on_millisecond),
        Some(millis(datetime!(1969-12-31 23:59:00.001 UTC)))
    );
    assert_eq!(
        retry_at(inside),
        Some(millis(datetime!(1969-12-31 23:59:00.001 UTC)))
    );
}

#[test]
fn given_a_retry_past_the_latest_time_then_there_is_none() {
    let latest = PrimitiveDateTime::MAX.assume_utc();

    assert_eq!(retry_at(latest), None);
    assert!(retry_at(latest - Duration::minutes(2)).is_some());
}

#[test]
fn given_milliseconds_then_their_time_is_the_instant_they_name() {
    let at = datetime!(2027-03-03 12:05:00.001 UTC);

    assert_eq!(time_of(millis(at)), Some(at));
    assert_eq!(time_of(i64::MAX), None);
}
