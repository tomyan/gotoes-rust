//! The retry delay and the record of a problem. Go checks the delay in
//! `postgresstore/reader_error_test.go`; it checks the record of a problem
//! only through a store on a database
//! (`postgresstore/shared_reader_retry_test.go`), so the tests of
//! `ReaderProblem` here name the Go test whose assertion about the counts
//! they make without one.

use std::error::Error as _;
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use time::OffsetDateTime;
use time::macros::datetime;

use crate::reader_failure::golden_tests::{Fields, cause, fields, timestamp, watermark};
use crate::reader_problem::{
    FailedAttempt, READER_RETRY_FIRST, READER_RETRY_MAX, ReaderProblem, Retry, reader_retry_delay,
};
use crate::table_name::tests::table_name;
use crate::timestamp::Timestamp;
use crate::{ErasureOverdue, ErasureReport, Next, ReaderFailure, ReaderStep};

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
        table_name: table_name("carrier_quote_events"),
        ..quote_read_failure()
    };

    let recorded = ReaderProblem::default().record(attempt, timestamp(START), false);

    assert_eq!(recorded.table, table_name("carrier_quote_events"));
}

fn quote_read_failure() -> FailedAttempt {
    FailedAttempt {
        table_name: table_name("quote_events"),
        cause: cause("read quotes above sequence 7: connection refused"),
        watermark: watermark(7),
        step: ReaderStep::Read,
        retry: Retry::BackOff,
    }
}

fn attempt(count: u32) -> NonZeroU32 {
    NonZeroU32::new(count).expect("not zero")
}

fn fail(problem: &mut ReaderProblem, after: Duration, progressed: bool) -> ReaderFailure {
    problem.record(quote_read_failure(), timestamp(START + after), progressed)
}

// Go: readerProblem.record returns the attempt's ReaderError, and the
// reader then sets RetryIn to readerRetryDelay(problem.backOff)
// (shared_reader_failure.go, handleReadFailure); here the attempt says so
// with Retry::BackOff.
#[test]
fn given_a_first_failure_then_the_error_carries_the_attempt_and_the_problem_began_then() {
    let mut problem = ReaderProblem::default();

    let recorded = fail(&mut problem, 3 * SECOND, false);

    let expected: Fields = (
        table_name("quote_events"),
        "read quotes above sequence 7: connection refused".to_owned(),
        None,
        watermark(7),
        START + 3 * SECOND,
        START + 3 * SECOND,
        Duration::ZERO,
        attempt(1),
        ReaderStep::Read,
        Next::RetryIn(SECOND),
    );
    assert_eq!(fields(&recorded), expected);
    assert_eq!(problem.retry_delay(), SECOND);
}

// Go: eraseExpiredAndReport sets RetryIn to the erasure interval and the
// three erasure fields after record (shared_reader_erasure.go); and
// stopIfUnrecoverable sets Unrecoverable (shared_reader_failure.go). Here
// the attempt carries them, and they are returned as given, whatever the
// back-off.
#[test]
fn given_an_attempt_with_its_next_and_its_measurement_then_the_error_carries_them_as_given() {
    let mut problem = ReaderProblem::default();
    fail(&mut problem, Duration::ZERO, false);
    let report = ErasureReport {
        overdue: ErasureOverdue::By(90 * MINUTE),
        previous: Some(ErasureOverdue::Unknown),
    };
    let erase = FailedAttempt {
        step: ReaderStep::Erase(report),
        retry: Retry::Then(Next::RetryIn(MINUTE)),
        ..quote_read_failure()
    };
    let stop = FailedAttempt {
        retry: Retry::Then(Next::Stopped),
        ..quote_read_failure()
    };

    let erased = problem.record(erase, timestamp(START + SECOND), false);
    let stopped = problem.record(stop, timestamp(START + 2 * SECOND), false);

    assert_eq!(erased.step, ReaderStep::Erase(report));
    assert_eq!(erased.next, Next::RetryIn(MINUTE));
    assert_eq!((erased.attempt, erased.since), (attempt(2), START));
    assert_eq!(stopped.next, Next::Stopped);
    assert_eq!((stopped.attempt, stopped.since), (attempt(3), START));
    assert_eq!(problem.retry_delay(), 4 * SECOND);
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
            recorded.attempt.get(),
            recorded.since,
            recorded.at,
            recorded.next,
            problem.retry_delay(),
        ));
    }

    assert_eq!(
        seen,
        [
            (1, START, START, Next::RetryIn(SECOND), SECOND),
            (
                2,
                START,
                START + SECOND,
                Next::RetryIn(2 * SECOND),
                2 * SECOND
            ),
            (
                3,
                START,
                START + 3 * SECOND,
                Next::RetryIn(4 * SECOND),
                4 * SECOND
            ),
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

    let progressed_delay = problem.retry_delay();
    let next = fail(&mut problem, 21 * SECOND, false);

    assert_eq!(
        (progressed.attempt.get(), progressed.since, progressed.next),
        (5, START, Next::RetryIn(SECOND))
    );
    assert_eq!(progressed_delay, SECOND);
    assert_eq!(
        (next.attempt.get(), next.since, next.next),
        (6, START, Next::RetryIn(2 * SECOND))
    );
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
    assert_eq!(
        (recorded.attempt.get(), recorded.since),
        (1, START + 90 * SECOND)
    );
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
        table_name: table_name("quote_events"),
        cause: cause("fill gap at sequence 9: refused"),
        watermark: watermark(8),
        step: ReaderStep::Fill,
        retry: Retry::BackOff,
    };

    let recorded = problem.record(fill.clone(), timestamp(START + SECOND), false);

    assert_eq!((recorded.attempt.get(), recorded.since), (2, START));
    assert_eq!(recorded.step, fill.step);
    assert_eq!(recorded.cause.to_string(), fill.cause.to_string());
    let held = recorded.cause.source().expect("the cause's error");
    let given = fill.cause.source().expect("the cause's error");
    assert!(std::ptr::addr_eq(held, given), "the same error value");
    assert_eq!(recorded.watermark, fill.watermark);
    assert_eq!(recorded.table, fill.table_name);
}

// Founder decision 29: Go's `time.Now()` carries a wall-clock and a
// monotonic reading; `Timestamp::read` reads both of the clock it is given.
#[test]
fn now_reads_the_wall_clock_and_the_monotonic_clock_at_once() {
    let (wall_before, monotonic_before) = (OffsetDateTime::now_utc(), Instant::now());

    let now = Timestamp::read(&gotoes::SystemClock);

    let (wall_after, monotonic_after) = (OffsetDateTime::now_utc(), Instant::now());
    assert!(wall_before <= now.wall && now.wall <= wall_after, "{now:?}");
    assert!(monotonic_before <= now.monotonic && now.monotonic <= monotonic_after);
    assert_eq!(now.wall.offset(), time::UtcOffset::UTC);
}

// Founder decision 29 and `TIDY.md` "2026-12-07, slice E6" item 16: both
// readings are the given clock's, so a monotonic reading taken from the
// system's clock instead, which the started store's health and back-offs
// would then measure on, is refused. The clock is moved first, so that
// neither of its readings is the system's.
#[test]
fn given_a_manual_clock_then_both_readings_are_the_clocks_own() {
    let clock = gotoes_testkit::ManualClock::default();
    clock.advance(Duration::from_secs(90));

    let now = Timestamp::read(&clock);

    assert_eq!(now.wall, gotoes::Clock::now(&clock));
    assert_eq!(now.monotonic, gotoes::Clock::instant(&clock));
}

// Founder decision 29: the problem's start and each attempt's end are
// kept on both clocks, so its age is the monotonic time between them
// whatever the wall clock says.
#[test]
fn given_a_wall_clock_set_back_between_attempts_then_the_age_is_the_monotonic_time_since_the_first()
{
    let mut problem = ReaderProblem::default();
    let first = timestamp(START);
    let set_back = Timestamp {
        wall: START - Duration::from_hours(1),
        monotonic: first.monotonic + 6 * MINUTE,
    };

    let recorded_first = problem.record(quote_read_failure(), first, false);
    let recorded = problem.record(quote_read_failure(), set_back, false);

    assert_eq!(recorded_first.age(), Duration::ZERO);
    assert_eq!((recorded.since, recorded.at), (START, set_back.wall));
    assert_eq!(recorded.age(), 6 * MINUTE);
}
