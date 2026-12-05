//! The private rules of erasure: the margin at the ends of the years
//! `OffsetDateTime` holds, and the order in which an empty scope is named.
//! The cases of the margin are those of `gotoes-postgres`'s copy
//! (`erasure/expiry_tests.rs`), which this copy shares until both move to
//! `gotoes`.

use time::{Duration, OffsetDateTime, PrimitiveDateTime, UtcOffset};

use super::{AggregateScope, EraseScopeError, check_erase_scope, erasable_before};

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

#[test]
fn given_each_empty_part_then_the_refusal_is_gos_text() {
    let cases = [
        (EraseScopeError::OwnerRequired, "erase owner is required"),
        (
            EraseScopeError::NamespaceRequired,
            "erase namespace is required",
        ),
        (
            EraseScopeError::AggregateTypeRequired,
            "erase aggregate type is required",
        ),
        (
            EraseScopeError::AggregateIdRequired,
            "erase aggregate ID is required",
        ),
    ];
    for (refusal, text) in cases {
        assert_eq!(refusal.to_string(), text);
        assert!(std::error::Error::source(&refusal).is_none());
    }
}

#[test]
fn given_a_scope_with_every_part_then_it_is_accepted() {
    let scope = AggregateScope {
        owner: "team:demo",
        namespace: "quotes",
        aggregate_type: "delivery",
        aggregate_id: "delivery-1",
    };

    assert_eq!(check_erase_scope(scope), Ok(()));
}
