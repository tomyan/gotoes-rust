//! The retry delay and the record of a problem. Go checks the delay in
//! `postgresstore/reader_error_test.go`; it checks the record of a problem
//! only through a store on a database
//! (`postgresstore/shared_reader_retry_test.go`), so the tests of
//! `ReaderProblem` here name the Go test whose assertion about the counts
//! they make without one.

use std::time::Duration;

use time::OffsetDateTime;
use time::macros::datetime;

use crate::reader_failure::{
    FailedAttempt, READER_RETRY_FIRST, READER_RETRY_MAX, ReaderProblem, reader_retry_delay,
};
use gotoes_postgres::{ReaderError, ReaderErrorCause, ReaderStep};

const SECOND: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_mins(1);
const START: OffsetDateTime = datetime!(2026-10-13 12:00:00 UTC);

// Go: TestReaderRetryDelay_DoublesFromOneSecondToAMinute
#[test]
fn given_an_attempt_then_the_delay_doubles_from_one_second_to_a_minute() {
    let cases = [
        (1, SECOND),
        (2, 2 * SECOND),
        (3, 4 * SECOND),
        (6, 32 * SECOND),
        (7, MINUTE),
        (8, MINUTE),
        (1000, MINUTE),
    ];
    for (attempt, want) in cases {
        assert_eq!(reader_retry_delay(attempt), want, "after attempt {attempt}");
    }
}

// Go: readerRetryFirst and readerRetryMax (reader_error.go).
#[test]
fn given_the_bounds_then_they_are_one_second_and_one_minute() {
    assert_eq!(READER_RETRY_FIRST, SECOND);
    assert_eq!(READER_RETRY_MAX, MINUTE);
    // Before any attempt Go's loop does not run: the first delay.
    assert_eq!(reader_retry_delay(0), SECOND);
    assert_eq!(reader_retry_delay(u32::MAX), MINUTE);
}

// Go: readerRetryDelay(0) is readerRetryFirst, so a problem with no failed
// attempt, new or ended, has the first delay.
#[test]
fn given_no_failed_attempt_then_the_delay_is_the_first() {
    let mut problem = ReaderProblem::default();
    assert_eq!(problem.retry_delay(), READER_RETRY_FIRST);
    fail(&mut problem, SECOND, false);
    fail(&mut problem, 2 * SECOND, false);
    problem.end();
    assert_eq!(problem.retry_delay(), READER_RETRY_FIRST);
}

// Go: readerProblem.record reads the table from the store it is given.
#[test]
fn given_an_attempt_on_another_table_then_the_error_names_that_table() {
    let attempt = FailedAttempt {
        table: "carrier_quote_events".to_owned(),
        ..quote_read_failure()
    };

    let recorded = ReaderProblem::default().record(attempt, START, false);

    assert_eq!(recorded.table, "carrier_quote_events");
}

fn quote_read_failure() -> FailedAttempt {
    FailedAttempt {
        table: "quote_events".to_owned(),
        err: ReaderErrorCause {
            text: "read quotes above sequence 7: connection refused".to_owned(),
            sqlstate: Some("08006".to_owned()),
        },
        watermark: 7,
        step: ReaderStep::Read,
    }
}

fn fail(problem: &mut ReaderProblem, after: Duration, progressed: bool) -> ReaderError {
    problem.record(quote_read_failure(), START + after, progressed)
}

// Go: readerProblem.record returns the attempt's ReaderError without
// RetryIn, the erasure fields or Unrecoverable, which its callers set.
#[test]
fn given_a_first_failure_then_the_error_carries_the_attempt_and_the_problem_began_then() {
    let mut problem = ReaderProblem::default();

    let recorded = fail(&mut problem, 3 * SECOND, false);

    let expected = ReaderError {
        table: "quote_events".to_owned(),
        err: ReaderErrorCause {
            text: "read quotes above sequence 7: connection refused".to_owned(),
            sqlstate: Some("08006".to_owned()),
        },
        watermark: 7,
        since: START + 3 * SECOND,
        at: START + 3 * SECOND,
        attempt: 1,
        retry_in: Duration::ZERO,
        step: ReaderStep::Read,
        erasure_overdue: Duration::ZERO,
        erasure_overdue_unknown: false,
        erasure_overdue_previous: Duration::ZERO,
        unrecoverable: false,
    };
    assert_eq!(recorded, expected);
    assert_eq!(problem.retry_delay(), SECOND);
}

// Go: TestSharedReader_GivenItsQueriesFail_ThenOnReaderErrorSeesEachAttemptWithOneStartTimeAndTheBackOffBetweenThem
// (the counts: attempts 1 and 2, one Since, RetryIn 1 s and 2 s). The third
// attempt here is not in the Go test; readerRetryDelay gives its 4 s.
#[test]
fn given_failures_in_a_row_then_each_has_the_first_ones_time_the_next_count_and_a_doubled_delay() {
    let mut problem = ReaderProblem::default();
    let mut seen = Vec::new();
    for after in [0, 1, 3] {
        let recorded = fail(&mut problem, after * SECOND, false);
        seen.push((
            recorded.attempt,
            recorded.since,
            recorded.at,
            problem.retry_delay(),
        ));
    }

    assert_eq!(
        seen,
        [
            (1, START, START, SECOND),
            (2, START, START + SECOND, 2 * SECOND),
            (3, START, START + 3 * SECOND, 4 * SECOND),
        ]
    );
}

// Go: TestSharedReader_GivenAFailedFill_WhenTheRetryTakesRowsThenFailsAtAnotherFill_ThenTheProblemGoesOnAndTheBackOffStartsAgain
// (the counts: the attempt count and Since go on, RetryIn is 1 s again).
#[test]
fn given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again() {
    let mut problem = ReaderProblem::default();
    for after in 0..4 {
        fail(&mut problem, after * SECOND, false);
    }
    assert_eq!(problem.retry_delay(), 8 * SECOND);

    let progressed = fail(&mut problem, 20 * SECOND, true);

    assert_eq!((progressed.attempt, progressed.since), (5, START));
    assert_eq!(problem.retry_delay(), SECOND);
    let next = fail(&mut problem, 21 * SECOND, false);
    assert_eq!((next.attempt, next.since), (6, START));
    assert_eq!(problem.retry_delay(), 2 * SECOND);
}

// Go: the owner ends a problem by setting it to its zero value on the
// success that ends it (shared_reader.go, "reads = readerProblem{}").
#[test]
fn given_the_problem_ended_then_the_next_failure_begins_a_new_one() {
    let mut problem = ReaderProblem::default();
    for after in 0..3 {
        fail(&mut problem, after * SECOND, false);
    }

    problem.end();

    assert_eq!(problem, ReaderProblem::default());
    let recorded = fail(&mut problem, 90 * SECOND, false);
    assert_eq!((recorded.attempt, recorded.since), (1, START + 90 * SECOND));
    assert_eq!(problem.retry_delay(), SECOND);
}

// Go: TestSharedReader_GivenAFailedRead_WhenTheRetryTakesRowsThenFailsAtAFill_ThenTheDeliveryProblemGoesOn
// and TestSharedReader_GivenAFailedRead_WhenTheNextReadFailsWithAnotherCause_ThenTheProblemGoesOnWithThatCause
// (the counts: the second attempt, at another step, with another cause and
// a moved watermark, is attempt 2 of the same problem and carries its own
// step, cause and watermark).
#[test]
fn given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them() {
    let mut problem = ReaderProblem::default();
    fail(&mut problem, Duration::ZERO, false);
    let fill = FailedAttempt {
        table: "quote_events".to_owned(),
        err: ReaderErrorCause {
            text: "fill gap at sequence 9: refused".to_owned(),
            sqlstate: Some("25006".to_owned()),
        },
        watermark: 8,
        step: ReaderStep::Fill,
    };

    let recorded = problem.record(fill.clone(), START + SECOND, false);

    assert_eq!((recorded.attempt, recorded.since), (2, START));
    assert_eq!(recorded.step, fill.step);
    assert_eq!(recorded.err, fill.err);
    assert_eq!(recorded.watermark, fill.watermark);
    assert_eq!(recorded.table, fill.table);
}
