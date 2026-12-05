//! The retry delay and the record of a problem against Go, case by case.
//! `golden/postgres_reader_error.json` records, under `retry_delays`, what
//! Go's `readerRetryDelay` returns for each attempt, and under `runs`, what
//! `readerProblem.record` returns for each failed attempt of a run of
//! failures and successes, with the delay the problem's owner then sets.

use crate::reader_failure::golden_tests::{
    Event, NOT_DUE, after, cause, fields, golden, nanoseconds, step_with, timestamp, watermark,
};
use crate::reader_problem::{
    FailedAttempt, READER_RETRY_FIRST, READER_RETRY_MAX, ReaderProblem, Retry, reader_retry_delay,
};
use crate::table_name::tests::table_name;
use crate::{Next, ReaderFailure};

// Go: readerRetryDelay, called by the generator.
#[test]
fn given_every_attempt_of_the_table_then_the_delay_is_gos() {
    let delays = golden().retry_delays;
    let (mut below, mut held, mut above) = (0, 0, 0);
    for (attempt, delay) in &delays {
        // Go's attempt is an int. An attempt below zero, which the Rust
        // count cannot hold, has in Go the delay of attempt 0, and one
        // above the Rust count's largest has the delay of the largest.
        let nearest = if let Ok(attempt) = u32::try_from(*attempt) {
            held += 1;
            attempt
        } else if *attempt < 0 {
            below += 1;
            0
        } else {
            above += 1;
            u32::MAX
        };
        assert_eq!(
            reader_retry_delay(nearest),
            nanoseconds(*delay),
            "after attempt {attempt}"
        );
    }
    assert_eq!((below, held, above), (3, 47, 1));
}

// Go: readerRetryFirst and readerRetryMax, read by the generator.
#[test]
fn given_the_bounds_then_they_are_gos() {
    let constants = golden().constants;
    assert_eq!(
        READER_RETRY_FIRST,
        nanoseconds(constants["reader_retry_first_ns"])
    );
    assert_eq!(
        READER_RETRY_MAX,
        nanoseconds(constants["reader_retry_max_ns"])
    );
}

/// The failed attempt of a run's event, on the generator's table.
fn attempt(event: &Event) -> FailedAttempt {
    FailedAttempt {
        table_name: table_name("quote_events"),
        cause: cause(&event.err),
        watermark: watermark(event.watermark),
        step: step_with(&event.step, NOT_DUE),
        retry: Retry::BackOff,
    }
}

// Go: readerProblem.record and readerRetryDelay of its back-off count,
// called by the generator's zzRun.
#[test]
fn given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it() {
    let runs = golden().runs;
    let (mut failures, mut successes) = (0, 0);
    for run in &runs {
        let mut problem = ReaderProblem::default();
        for (index, event) in run.events.iter().enumerate() {
            if event.succeed {
                problem.end();
                successes += 1;
                continue;
            }
            let recorded = problem.record(
                attempt(event),
                timestamp(after(event.after_ns)),
                event.progressed,
            );
            let expected = event
                .recorded
                .as_ref()
                .expect("a failed attempt has a record");

            assert_eq!(
                fields(&recorded),
                fields(&with_back_off(expected.to_rust(), event.retry_delay_ns)),
                "{}, event {index}",
                run.name
            );
            assert_eq!(
                problem.retry_delay(),
                nanoseconds(event.retry_delay_ns),
                "{}, event {index}",
                run.name
            );
            failures += 1;
        }
    }
    assert_eq!(
        (runs.len(), failures, successes),
        (5, 30 + 30 + 30 + 6 + 5, 1 + 3)
    );
}

/// Go's record of an attempt, which leaves `RetryIn` zero, with the delay
/// its owner then sets from the back-off count: the generator writes that
/// delay beside the record.
fn with_back_off(mut recorded: ReaderFailure, delay_ns: i64) -> ReaderFailure {
    assert_eq!(recorded.next, Next::RetryIn(nanoseconds(0)));
    recorded.next = Next::RetryIn(nanoseconds(delay_ns));
    recorded
}
