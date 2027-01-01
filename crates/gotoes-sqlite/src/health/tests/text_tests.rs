//! The detail's text: a duration and a time in Go's layouts. Go: Go's
//! `time.Duration.String` and `time.RFC3339`, the cases of the PostgreSQL
//! store's port (`gotoes-postgres`, `health/tests/erasure_tests.rs` and
//! `go_time/tests.rs`).

use std::time::Duration;

use time::macros::datetime;

use super::super::text::{erasure_overdue, format_rfc3339, go_seconds};

// Go: `d.Round(time.Second).String()`: halves away from zero, and the
// larger units only when they are not zero.
#[test]
fn given_durations_then_they_are_written_as_go_writes_them_rounded_to_the_second() {
    let cases = [
        (Duration::ZERO, "0s"),
        (Duration::from_millis(499), "0s"),
        (Duration::from_millis(500), "1s"),
        (Duration::from_secs(45), "45s"),
        (Duration::from_secs(65), "1m5s"),
        (Duration::from_millis(3_599_600), "1h0m0s"),
        (Duration::from_mins(115), "1h55m0s"),
        (Duration::from_hours(26) + Duration::from_secs(7), "26h0m7s"),
    ];
    for (duration, text) in cases {
        assert_eq!(go_seconds(duration), text, "{duration:?}");
    }
}

// Go's `time.RFC3339`: to the second, the fraction dropped, `Z` for UTC.
#[test]
fn given_times_then_they_are_written_in_go_s_rfc3339_layout() {
    let cases = [
        (
            datetime!(2027-01-01 09:30:15.999 UTC),
            "2027-01-01T09:30:15Z",
        ),
        (
            datetime!(2027-01-01 09:30:15 +02:00),
            "2027-01-01T09:30:15+02:00",
        ),
        (
            datetime!(2027-01-01 09:30:15 -05:30),
            "2027-01-01T09:30:15-05:30",
        ),
        (datetime!(0001-01-01 00:00 UTC), "0001-01-01T00:00:00Z"),
    ];
    for (time, text) in cases {
        assert_eq!(format_rfc3339(time), text);
    }
}

// Go: `describeErasureOverdue` writes this run's age, then the run's
// before it.
#[test]
fn given_two_ages_then_the_detail_names_each_in_its_place() {
    let detail = erasure_overdue(
        Some(Duration::from_hours(2)),
        Duration::from_mins(90),
        datetime!(2027-01-01 09:30 UTC),
    );

    assert_eq!(
        detail,
        "the oldest row due for erasure was overdue by 2h0m0s at a failed run, \
         and by 1h30m0s at the failed run before it"
    );
}
