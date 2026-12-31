//! Tests of the erasure margin at the ends of the years `OffsetDateTime`
//! holds, which Go's `time.Time` does not share and the reference file
//! therefore cannot cover, and of the margin as the Go tests state it.

use time::{Duration, OffsetDateTime, PrimitiveDateTime, UtcOffset};

use super::erasable_before;

fn earliest() -> OffsetDateTime {
    PrimitiveDateTime::MIN.assume_utc()
}

fn latest() -> OffsetDateTime {
    PrimitiveDateTime::MAX.assume_utc()
}

// Go: TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_ThenOnlyThoseExpiredBeforeTheMarginAreRemoved
// (memorystore/erase_expired_test.go), as far as the shared rule goes: of
// events that expired ten minutes ago, four minutes ago and an hour from
// now, only the first is before the instant the run erases up to. The
// postgresstore tests state the same margin (erasure_run_test.go,
// appendExpired: "expired ten minutes ago, past the five-minute margin").
#[test]
fn given_events_expired_before_and_within_the_margin_and_unexpired_then_only_the_first_is_erasable()
{
    let now = OffsetDateTime::from_unix_timestamp(1_795_947_330).expect("in range");
    let bound = erasable_before(now);

    assert!(now - Duration::minutes(10) < bound);
    assert!(now - Duration::minutes(4) >= bound);
    assert!(now + Duration::hours(1) >= bound);
}

// Go: TestEraseExpiredEvents_GivenAnExpiredEventExpressedInANonUTCLocation_WhenReadAndErased_ThenBothUseTheSameInstant
// (postgresstore/erasure_test.go) erases an event whose expiry is written
// in a zone nine hours from UTC, which needs a database. The part of it
// that is a rule here: a time's zone does not change the instant, and the
// instant the statement is given is in UTC.
#[test]
fn given_a_clock_in_another_zone_then_the_result_is_in_utc() {
    let now = OffsetDateTime::from_unix_timestamp(1_795_947_330)
        .expect("in range")
        .to_offset(UtcOffset::from_hms(9, 0, 0).expect("an offset"));

    let bound = erasable_before(now);

    assert_eq!(bound.offset(), UtcOffset::UTC);
    assert_eq!(bound.unix_timestamp(), 1_795_947_030);
}

#[test]
fn given_the_earliest_time_plus_the_margin_then_the_result_is_the_earliest_time() {
    let bound = erasable_before(earliest() + Duration::minutes(5));

    assert_eq!(bound, earliest());
    assert_eq!(bound.offset(), UtcOffset::UTC);
}

#[test]
fn given_a_time_less_than_the_margin_after_the_earliest_then_the_result_is_the_earliest_time() {
    for now in [
        earliest(),
        earliest() + Duration::minutes(5) - Duration::nanoseconds(1),
        PrimitiveDateTime::MIN.assume_offset(UtcOffset::from_hms(14, 0, 0).expect("an offset")),
    ] {
        let bound = erasable_before(now);

        assert_eq!(bound, earliest(), "now {now}");
        assert_eq!(bound.offset(), UtcOffset::UTC);
    }
}

#[test]
fn given_the_latest_time_then_the_result_is_the_margin_before_it() {
    assert_eq!(erasable_before(latest()), latest() - Duration::minutes(5));
}

#[test]
fn given_a_time_whose_utc_form_is_past_the_latest_by_more_than_the_margin_then_the_result_is_the_latest_time()
 {
    let now =
        PrimitiveDateTime::MAX.assume_offset(UtcOffset::from_hms(-1, 0, 0).expect("an offset"));

    let bound = erasable_before(now);

    assert_eq!(bound, latest());
    assert_eq!(bound.offset(), UtcOffset::UTC);
}

#[test]
fn given_a_time_whose_utc_form_is_past_the_latest_by_less_than_the_margin_then_the_result_is_exact()
{
    let now =
        PrimitiveDateTime::MAX.assume_offset(UtcOffset::from_hms(0, -1, 0).expect("an offset"));

    let bound = erasable_before(now);

    assert_eq!(bound, latest() - Duration::minutes(4));
    assert_eq!(bound.offset(), UtcOffset::UTC);
}

#[test]
fn given_a_time_near_the_earliest_at_an_offset_west_of_utc_then_the_result_is_exact() {
    let now = (PrimitiveDateTime::MIN + Duration::minutes(2))
        .assume_offset(UtcOffset::from_hms(-1, 0, 0).expect("an offset"));

    let bound = erasable_before(now);

    assert_eq!(bound, earliest() + Duration::minutes(57));
    assert_eq!(bound.offset(), UtcOffset::UTC);
}

#[test]
fn given_a_clock_whose_offset_has_seconds_then_the_result_is_the_exact_instant() {
    let now = OffsetDateTime::from_unix_timestamp(1_795_947_330)
        .expect("in range")
        .to_offset(UtcOffset::from_hms(0, 0, 30).expect("an offset"));

    let bound = erasable_before(now);

    assert_eq!(bound.unix_timestamp_nanos(), 1_795_947_030_000_000_000);
    assert_eq!(bound.offset(), UtcOffset::UTC);
}

/// Quote metadata whose erasure expires at `at`.
fn expiring_at(at: OffsetDateTime) -> crate::EventMetadata {
    let mut metadata = crate::fixture_tests::quote_event();
    metadata.erasure = Some(crate::ErasureConfig::at(at));
    metadata
}

// Go: memorystore's `erasable` (erase_expired.go), `ExpiresAt.Before`:
// strictly before the instant, so an expiry exactly the margin before
// `now` is kept. The run of erase_expired_test.go that removes only the
// event expired ten minutes ago states the same cases.
#[test]
fn given_an_expiry_then_the_event_is_erasable_only_once_more_than_the_margin_has_passed() {
    let now = OffsetDateTime::from_unix_timestamp(1_795_947_330).expect("in range");

    assert!(expiring_at(now - Duration::minutes(10)).is_erasable(now));
    assert!(expiring_at(now - Duration::minutes(5) - Duration::nanoseconds(1)).is_erasable(now));
    assert!(!expiring_at(now - Duration::minutes(5)).is_erasable(now));
    assert!(!expiring_at(now - Duration::minutes(4)).is_erasable(now));
    assert!(!expiring_at(now + Duration::hours(1)).is_erasable(now));
}

#[test]
fn given_an_expiry_within_the_margin_then_the_event_is_expired_and_not_erasable() {
    let now = OffsetDateTime::from_unix_timestamp(1_795_947_330).expect("in range");
    let metadata = expiring_at(now - Duration::minutes(4));

    assert!(metadata.is_expired(now));
    assert!(!metadata.is_erasable(now));
}

#[test]
fn given_no_erasure_or_an_erasure_without_a_time_then_the_event_is_not_erasable() {
    let now = OffsetDateTime::from_unix_timestamp(1_795_947_330).expect("in range");
    let mut metadata = crate::fixture_tests::quote_event();

    metadata.erasure = None;
    assert!(!metadata.is_erasable(now));
    metadata.erasure = Some(crate::ErasureConfig::default());
    assert!(!metadata.is_erasable(now));
}

// Go: `ExpiredErasureMargin = 5 * time.Minute` and
// `ExpiredErasureInterval = time.Minute` (internal/store/erase_expired.go).
// PostgreSQL's golden test compares both with the values Go recorded.
#[test]
fn given_gos_constants_then_the_margin_is_five_minutes_and_the_interval_one() {
    assert_eq!(super::MARGIN, std::time::Duration::from_mins(5));
    assert_eq!(super::INTERVAL, std::time::Duration::from_mins(1));
}
