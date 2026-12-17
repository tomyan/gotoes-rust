//! More tests for `resolve_time_start`: values at the edge of the years the
//! time type holds, and that resolving changes only a start by time.

use std::time::Duration;

use time::macros::datetime;
use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

use super::tests::seq;
use super::{Delivery, HistoricalRead, QueryOptions, Start};

const QUERY_START: OffsetDateTime = datetime!(2026-07-19 12:00 +2);

/// The start `start` resolves to at `query_start`.
fn resolved_at(start: Start, query_start: OffsetDateTime) -> Start {
    QueryOptions::default()
        .with_start(start)
        .resolve_time_start(query_start)
        .start
}

/// The time a start by `interval` resolves to at `query_start`.
fn interval_at(interval: Duration, query_start: OffsetDateTime) -> Start {
    resolved_at(Start::Interval(interval), query_start)
}

/// The time a start at `time` resolves to.
fn resolved_time(time: OffsetDateTime) -> OffsetDateTime {
    match resolved_at(Start::Time(time), QUERY_START) {
        Start::Time(resolved) => resolved,
        other => panic!("a start by time resolves to a time, not {other:?}"),
    }
}

#[test]
fn given_a_time_in_the_last_or_first_year_held_whose_utc_form_is_in_range_then_it_is_converted() {
    let last_year = resolved_time(datetime!(9999-01-01 0:00 +1));
    assert_eq!(last_year, datetime!(9998-12-31 23:00 UTC));
    assert_eq!(last_year.offset(), UtcOffset::UTC);
    let first_year = resolved_time(datetime!(-9999-06-01 0:00 -1));
    assert_eq!(first_year, datetime!(-9999-06-01 1:00 UTC));
    assert_eq!(first_year.offset(), UtcOffset::UTC);
}

#[test]
fn given_an_interval_of_centuries_whose_start_is_in_range_then_the_exact_time_is_given() {
    for years in [300_u32, 11_000] {
        let days = u64::from(years) * 365;
        let resolved = interval_at(Duration::from_hours(days * 24), QUERY_START);
        let expected =
            datetime!(2026-07-19 10:00 UTC) - time::Duration::days(i64::from(years) * 365);
        assert_eq!(resolved, Start::Time(expected), "{years} years");
    }
}

#[test]
fn given_a_query_start_before_the_earliest_time_in_utc_then_an_interval_resolves_to_the_earliest() {
    let resolved = interval_at(Duration::from_secs(1), datetime!(-9999-01-01 0:00 +1));
    assert_eq!(resolved, Start::Time(PrimitiveDateTime::MIN.assume_utc()));
}

/// Options with every field set that is not the start.
fn every_other_field(start: Start) -> QueryOptions {
    QueryOptions::default()
        .with_start(start)
        .with_delivery(Delivery::Historical(HistoricalRead {
            from_primary: true,
            at_least: Some(seq(7)),
        }))
        .with_to_seq(seq(90))
        .with_limit(std::num::NonZeroU32::new(5).expect("5 is not zero"))
}

#[test]
fn given_every_other_field_set_when_an_interval_is_resolved_then_only_the_start_changes() {
    let options = every_other_field(Start::Interval(Duration::from_mins(45)));
    let expected = every_other_field(Start::Time(datetime!(2026-07-19 9:15 UTC)));
    assert_eq!(options.resolve_time_start(QUERY_START), expected);
}

#[test]
fn given_every_other_field_set_when_a_time_is_resolved_then_only_the_start_changes() {
    let options = every_other_field(Start::Time(datetime!(2026-07-19 5:30 -7)));
    let resolved = options.resolve_time_start(QUERY_START);
    let expected = every_other_field(Start::Time(datetime!(2026-07-19 12:30 UTC)));
    assert_eq!(resolved, expected);
    let Start::Time(time) = resolved.start else {
        panic!("the start stays a time");
    };
    assert_eq!(time.offset(), UtcOffset::UTC);
}

#[test]
fn given_a_live_query_when_an_interval_is_resolved_then_it_stays_live() {
    let options = QueryOptions::default()
        .with_start(Start::Interval(Duration::from_mins(45)))
        .with_delivery(Delivery::Live);
    let resolved = options.resolve_time_start(QUERY_START);
    assert_eq!(resolved.delivery, Delivery::Live);
    assert_eq!(resolved.start, Start::Time(datetime!(2026-07-19 9:15 UTC)));
}

#[test]
fn given_a_query_start_after_the_latest_time_in_utc_then_the_interval_is_taken_off_before_clamping()
{
    let resolved = interval_at(Duration::from_hours(1), datetime!(9999-12-31 23:59:59 -1));
    assert_eq!(resolved, Start::Time(datetime!(9999-12-31 23:59:59 UTC)));
}

#[test]
fn given_an_interval_whose_result_is_just_out_of_range_then_it_is_the_nearest_time_held() {
    let second = Duration::from_secs(1);
    let after_latest = interval_at(second, datetime!(9999-12-31 23:59:59 -1));
    assert_eq!(
        after_latest,
        Start::Time(PrimitiveDateTime::MAX.assume_utc())
    );
    let before_earliest = interval_at(second, datetime!(-9999-01-01 0:30 +1));
    assert_eq!(
        before_earliest,
        Start::Time(PrimitiveDateTime::MIN.assume_utc())
    );
}

#[test]
fn given_a_start_whose_local_time_less_the_interval_is_out_of_range_but_whose_utc_result_is_not_then_it_is_exact()
 {
    let resolved = interval_at(Duration::from_hours(1), datetime!(-9999-01-01 0:30 -1));
    assert_eq!(resolved, Start::Time(datetime!(-9999-01-01 0:30 UTC)));
}

#[test]
fn given_a_query_start_with_nanoseconds_when_an_interval_is_resolved_then_they_are_kept() {
    let resolved = interval_at(
        Duration::from_mins(45),
        datetime!(2026-07-19 12:00:00.123456789 +2),
    );
    assert_eq!(
        resolved,
        Start::Time(datetime!(2026-07-19 9:15:00.123456789 UTC))
    );
}

#[test]
fn given_a_time_with_nanoseconds_when_resolved_then_they_are_kept() {
    let resolved = resolved_time(datetime!(2026-07-19 5:30:00.987654321 -7));
    assert_eq!(resolved, datetime!(2026-07-19 12:30:00.987654321 UTC));
}

#[test]
fn given_an_interval_with_nanoseconds_when_resolved_then_they_are_taken_off_exactly() {
    let resolved = interval_at(Duration::new(1, 1), QUERY_START);
    assert_eq!(
        resolved,
        Start::Time(datetime!(2026-07-19 9:59:58.999999999 UTC))
    );
}

// Zero is a value, not "not set".
#[test]
fn given_an_interval_of_zero_when_resolved_then_the_start_is_the_query_start() {
    let resolved = interval_at(Duration::ZERO, QUERY_START);
    assert_eq!(resolved, Start::Time(datetime!(2026-07-19 10:00 UTC)));
}

#[test]
fn given_a_time_at_the_unix_epoch_when_resolved_then_it_is_converted_to_utc() {
    let resolved = resolved_time(datetime!(1970-01-01 1:00 +1));
    assert_eq!(resolved, OffsetDateTime::UNIX_EPOCH);
    assert_eq!(resolved.offset(), UtcOffset::UTC);
}

#[test]
fn given_an_interval_with_a_fraction_of_a_second_when_resolved_then_the_fraction_is_kept() {
    let resolved = interval_at(Duration::from_millis(1500), QUERY_START);
    assert_eq!(resolved, Start::Time(datetime!(2026-07-19 9:59:58.5 UTC)));
}

#[test]
fn given_an_interval_reaching_before_the_earliest_time_when_resolved_then_it_is_the_earliest() {
    let earliest = PrimitiveDateTime::MIN.assume_utc();
    for interval in [Duration::from_hours(20_000 * 366 * 24), Duration::MAX] {
        let resolved = interval_at(interval, QUERY_START);
        assert_eq!(resolved, Start::Time(earliest), "interval {interval:?}");
    }
}

#[test]
fn given_a_time_whose_utc_form_is_out_of_range_when_resolved_then_it_is_the_nearest_time_held() {
    let after_latest = datetime!(9999-12-31 23:59:59 -1);
    assert_eq!(
        resolved_time(after_latest),
        PrimitiveDateTime::MAX.assume_utc()
    );
    let before_earliest = datetime!(-9999-01-01 0:00 +1);
    assert_eq!(
        resolved_time(before_earliest),
        PrimitiveDateTime::MIN.assume_utc()
    );
}
