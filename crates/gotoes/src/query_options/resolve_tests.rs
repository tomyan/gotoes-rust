//! More tests for `resolve_time_start`: values at the edge of the years the
//! time type holds, and that resolving changes only the time selectors.

use std::time::Duration;

use time::macros::datetime;
use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

use super::tests::with;
use super::{QueryOptions, QueryOptionsError};

const QUERY_START: OffsetDateTime = datetime!(2026-07-19 12:00 +2);

fn resolved_from_time(time: OffsetDateTime) -> OffsetDateTime {
    let options = with(|options| options.from_time = Some(time));
    options
        .resolve_time_start(QUERY_START)
        .from_time
        .expect("from_time is kept")
}

#[test]
fn given_a_time_in_the_last_or_first_year_held_whose_utc_form_is_in_range_then_it_is_converted() {
    let last_year = resolved_from_time(datetime!(9999-01-01 0:00 +1));
    assert_eq!(last_year, datetime!(9998-12-31 23:00 UTC));
    assert_eq!(last_year.offset(), UtcOffset::UTC);
    let first_year = resolved_from_time(datetime!(-9999-06-01 0:00 -1));
    assert_eq!(first_year, datetime!(-9999-06-01 1:00 UTC));
    assert_eq!(first_year.offset(), UtcOffset::UTC);
}

#[test]
fn given_an_interval_of_centuries_whose_start_is_in_range_then_the_exact_time_is_given() {
    for years in [300_u32, 11_000] {
        let days = u64::from(years) * 365;
        let options = with(|options| options.from_interval = Some(Duration::from_hours(days * 24)));
        let resolved = options.resolve_time_start(QUERY_START);
        let expected =
            datetime!(2026-07-19 10:00 UTC) - time::Duration::days(i64::from(years) * 365);
        assert_eq!(resolved.from_time, Some(expected), "{years} years");
    }
}

#[test]
fn given_a_query_start_before_the_earliest_time_in_utc_then_an_interval_resolves_to_the_earliest() {
    let options = with(|options| options.from_interval = Some(Duration::from_secs(1)));
    let resolved = options.resolve_time_start(datetime!(-9999-01-01 0:00 +1));
    assert_eq!(
        resolved.from_time,
        Some(PrimitiveDateTime::MIN.assume_utc())
    );
}

/// Options with every field set that is not a time selector.
fn every_other_field() -> QueryOptions {
    QueryOptions {
        since_sequence: Some(4),
        from_now: true,
        from_latest_schema_type: Some("quote_received".to_owned()),
        stream: true,
        latest_n: Some(3),
        to_sequence: Some(90),
        from_primary: true,
        at_least_sequence: Some(7),
        ..QueryOptions::default()
    }
}

#[test]
fn given_every_other_field_set_when_an_interval_is_resolved_then_only_the_time_selectors_change() {
    let options = QueryOptions {
        from_interval: Some(Duration::from_mins(45)),
        ..every_other_field()
    };
    let expected = QueryOptions {
        from_time: Some(datetime!(2026-07-19 9:15 UTC)),
        ..every_other_field()
    };
    assert_eq!(options.resolve_time_start(QUERY_START), expected);
}

#[test]
fn given_every_other_field_set_when_from_time_is_resolved_then_only_from_time_changes() {
    let options = QueryOptions {
        from_time: Some(datetime!(2026-07-19 5:30 -7)),
        ..every_other_field()
    };
    let resolved = options.resolve_time_start(QUERY_START);
    let expected = QueryOptions {
        from_time: Some(datetime!(2026-07-19 12:30 UTC)),
        ..every_other_field()
    };
    assert_eq!(resolved, expected);
    assert_eq!(
        resolved.from_time.map(OffsetDateTime::offset),
        Some(UtcOffset::UTC)
    );
}

#[test]
fn given_a_query_start_after_the_latest_time_in_utc_then_the_interval_is_taken_off_before_clamping()
{
    let options = with(|options| options.from_interval = Some(Duration::from_hours(1)));
    let resolved = options.resolve_time_start(datetime!(9999-12-31 23:59:59 -1));
    assert_eq!(resolved.from_time, Some(datetime!(9999-12-31 23:59:59 UTC)));
}

#[test]
fn given_an_interval_whose_result_is_just_out_of_range_then_it_is_the_nearest_time_held() {
    let second = with(|options| options.from_interval = Some(Duration::from_secs(1)));
    let after_latest = second
        .clone()
        .resolve_time_start(datetime!(9999-12-31 23:59:59 -1));
    assert_eq!(
        after_latest.from_time,
        Some(PrimitiveDateTime::MAX.assume_utc())
    );
    let before_earliest = second.resolve_time_start(datetime!(-9999-01-01 0:30 +1));
    assert_eq!(
        before_earliest.from_time,
        Some(PrimitiveDateTime::MIN.assume_utc())
    );
}

#[test]
fn given_a_start_whose_local_time_less_the_interval_is_out_of_range_but_whose_utc_result_is_not_then_it_is_exact()
 {
    let hour = with(|options| options.from_interval = Some(Duration::from_hours(1)));
    let resolved = hour.resolve_time_start(datetime!(-9999-01-01 0:30 -1));
    assert_eq!(resolved.from_time, Some(datetime!(-9999-01-01 0:30 UTC)));
}

#[test]
fn given_a_query_start_with_nanoseconds_when_an_interval_is_resolved_then_they_are_kept() {
    let options = with(|options| options.from_interval = Some(Duration::from_mins(45)));
    let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00:00.123456789 +2));
    assert_eq!(
        resolved.from_time,
        Some(datetime!(2026-07-19 9:15:00.123456789 UTC))
    );
}

#[test]
fn given_a_from_time_with_nanoseconds_when_resolved_then_they_are_kept() {
    let resolved = resolved_from_time(datetime!(2026-07-19 5:30:00.987654321 -7));
    assert_eq!(resolved, datetime!(2026-07-19 12:30:00.987654321 UTC));
}

#[test]
fn given_an_interval_with_nanoseconds_when_resolved_then_they_are_taken_off_exactly() {
    let options = with(|options| options.from_interval = Some(Duration::new(1, 1)));
    let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00 +2));
    assert_eq!(
        resolved.from_time,
        Some(datetime!(2026-07-19 9:59:58.999999999 UTC))
    );
}

// A validation case, kept here because the validation test file is at the
// size limit: Go counts start selectors, and latest_n is not one of them.
#[test]
fn given_latest_n_of_zero_alone_then_it_is_accepted_historical_and_live() {
    for stream in [false, true] {
        let options = QueryOptions {
            latest_n: Some(0),
            stream,
            ..QueryOptions::default()
        };
        assert_eq!(options.validate(), Ok(()), "stream {stream}");
    }
}

// Zero is a value, not "not set", for every option that holds a number.
#[test]
fn given_an_interval_of_zero_when_resolved_then_the_start_is_the_query_start() {
    let options = with(|options| options.from_interval = Some(Duration::ZERO));
    let resolved = options.resolve_time_start(QUERY_START);
    assert_eq!(resolved.from_time, Some(datetime!(2026-07-19 10:00 UTC)));
    assert_eq!(resolved.from_interval, None);
}

#[test]
fn given_an_at_least_sequence_of_zero_on_a_live_query_then_it_is_refused() {
    let options = QueryOptions {
        at_least_sequence: Some(0),
        stream: true,
        ..QueryOptions::default()
    };
    assert_eq!(
        options.validate(),
        Err(QueryOptionsError::AtLeastSequenceOnLiveQuery)
    );
}

#[test]
fn given_zero_or_negative_sequences_when_the_target_is_asked_then_they_count_as_values() {
    let target = |at_least, to| {
        QueryOptions {
            at_least_sequence: at_least,
            to_sequence: to,
            ..QueryOptions::default()
        }
        .at_least_target()
    };
    assert_eq!(target(Some(0), None), Some(0));
    assert_eq!(target(Some(5), Some(0)), Some(0));
    assert_eq!(target(Some(0), Some(5)), Some(0));
    assert_eq!(target(Some(5), Some(-5)), Some(-5));
    assert_eq!(target(None, Some(0)), None);
}

#[test]
fn given_a_from_time_at_the_unix_epoch_when_resolved_then_it_is_converted_to_utc() {
    let resolved = resolved_from_time(datetime!(1970-01-01 1:00 +1));
    assert_eq!(resolved, OffsetDateTime::UNIX_EPOCH);
    assert_eq!(resolved.offset(), UtcOffset::UTC);
}
