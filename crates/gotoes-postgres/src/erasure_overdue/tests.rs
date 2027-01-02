//! Go's `erasure_overdue` rule at its bounds, and its detail's text with a
//! duration and a time in Go's layouts, on plain values. Go:
//! `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`
//! (`postgresstore/reader_error_test.go`), whose level at Error is
//! `erasureOverdueAlerting` (`health_evaluate.go`), `describeErasureOverdue`
//! (`health_details.go`), `time.Duration.String` and `time.RFC3339`. The
//! two stores' tests check the same rule and text on their own runs
//! (`gotoes-postgres`'s `reader_failure_log/tests.rs` and
//! `health/tests/erasure_tests.rs`, `gotoes-sqlite`'s `health/tests.rs`).

use std::time::Duration;

use time::macros::datetime;

use super::{ERASURE_OVERDUE_ALERT, alerting, detail, format_rfc3339, go_seconds};

const HOUR: Duration = Duration::from_hours(1);

/// Go's cases of a run that measured an age, by name: this run's age, the
/// previous run's, how long the problem has lasted, and whether the run
/// alerts.
fn measured_cases() -> [(&'static str, Duration, Duration, Duration, bool); 6] {
    let (over, under) = (
        ERASURE_OVERDUE_ALERT + Duration::from_secs(1),
        ERASURE_OVERDUE_ALERT,
    );
    let zero = Duration::ZERO;
    [
        ("no row due", zero, zero, 2 * HOUR, false),
        ("due for the threshold, twice", under, under, zero, false),
        ("over the threshold, first time", over, zero, zero, false),
        (
            "over the threshold, previous run under it",
            over,
            under,
            zero,
            false,
        ),
        (
            "under the threshold, previous run over it",
            under,
            over,
            zero,
            false,
        ),
        ("over the threshold, twice", over, over, zero, true),
    ]
}

// Go: `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`.
#[test]
fn given_a_failed_run_then_it_alerts_only_when_it_and_the_previous_run_found_a_row_over_an_hour_overdue()
 {
    assert_eq!(ERASURE_OVERDUE_ALERT, HOUR);
    for (name, overdue, previous, lasted, alerts) in measured_cases() {
        assert_eq!(alerting(Some(overdue), previous, lasted), alerts, "{name}");
    }
    let over = ERASURE_OVERDUE_ALERT + Duration::from_secs(1);
    let threshold = ERASURE_OVERDUE_ALERT;
    assert!(
        !alerting(None, over, threshold),
        "unknown, failing for the threshold"
    );
    assert!(
        alerting(None, Duration::ZERO, over),
        "unknown, failing for over the threshold"
    );
}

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
        (
            datetime!(2027-01-01 09:30:15 -00:30),
            "2027-01-01T09:30:15-00:30",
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
    let written = detail(
        Some(Duration::from_hours(2)),
        Duration::from_mins(90),
        datetime!(2027-01-01 09:30 UTC),
    );

    assert_eq!(
        written,
        "the oldest row due for erasure was overdue by 2h0m0s at a failed run, \
         and by 1h30m0s at the failed run before it"
    );
}

// Go: `describeErasureOverdue` writes, for a run that could not measure,
// since when the runs have failed, in `time.RFC3339`.
#[test]
fn given_no_age_then_the_detail_names_since_when_the_runs_have_failed() {
    let written = detail(
        None,
        Duration::from_hours(2),
        datetime!(2027-01-01 09:30 +02:00),
    );

    assert_eq!(
        written,
        "the oldest row due for erasure could not be measured, \
         and erasure runs have failed since 2027-01-01T09:30:00+02:00"
    );
}
