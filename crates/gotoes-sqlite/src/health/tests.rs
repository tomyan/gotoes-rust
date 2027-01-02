//! The store's report of failed erasure runs through health (`MAPPING.md`,
//! Area Q, the trait row), each run made as the erasure loop makes it
//! (`EraseExpired::erase_expired`) on a clock the test moves. Go has no
//! `SQLite` store; the rule is the PostgreSQL store's, whose tests are
//! Go's
//! `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`
//! (`postgresstore/reader_error_test.go`) and the tests of
//! `postgresstore/health_erasure_test.go`, ported in `gotoes-postgres`
//! (`health/tests/erasure_tests.rs`); these cases follow them on this
//! store.

use std::time::Duration;

use gotoes::{
    Clock, ErasureConfig, Health, HealthCondition, HealthReason, HealthReporter, HealthState,
};
use gotoes_localstore::EraseExpired;
use gotoes_testkit::ManualClock;
use time::OffsetDateTime;
use time::macros::datetime;

use crate::fixture_tests::{Blocking, quote};
use crate::{Error, OpenOptions, SqliteStore};

mod rule_tests;
mod served_tests;

/// Go's zero time, the health's `since` before its state changes.
const ZERO_TIME: OffsetDateTime = datetime!(0001-01-01 00:00 UTC);

/// How long past its expiry an event becomes erasable:
/// `gotoes::expired_erasure::MARGIN`.
const MARGIN: Duration = Duration::from_mins(5);

/// A store on `clock` holding `quote-1`, which expires at the clock's
/// time, and a trigger that refuses its delete, so that each erasure run
/// fails once the event is due.
fn failing_store(clock: &ManualClock) -> SqliteStore<ManualClock> {
    let store = OpenOptions::new()
        .clock(clock.clone())
        .open_in_memory()
        .expect("a store");
    let expiring = quote("quote-1", "acme").with_erasure(ErasureConfig::at(clock.now()));
    store.add_event_now(expiring).expect("appended");
    store
        .database()
        .execute_batch(
            "CREATE TRIGGER held BEFORE DELETE ON events \
             BEGIN SELECT RAISE(ABORT, 'held'); END",
        )
        .expect("a trigger");
    store
}

/// One run of the erasure at the clock's time, as the loop makes it.
fn run(store: &SqliteStore<ManualClock>, clock: &ManualClock) {
    store.shared().erase_expired(clock.now());
}

/// The health `erasure_overdue` gives: the reason's `since` and detail,
/// and the state's change at `changed`.
fn overdue(since: OffsetDateTime, detail: &str, changed: OffsetDateTime) -> Health {
    let reason = HealthReason::new(HealthCondition::ErasureOverdue, since, detail.to_owned());
    Health::new(HealthState::Degraded, vec![reason], changed)
}

// Go: `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`,
// "over the threshold, twice" and "over the threshold, first time";
// `TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds`
// (`health_erasure_test.go`), the condition at the second run; and
// `recordErasureRun` keeps the detail of the run that set it.
#[test]
fn given_two_failed_runs_each_over_an_hour_overdue_then_erasure_overdue_is_set_and_kept() {
    let clock = ManualClock::default();
    let store = failing_store(&clock);
    clock.advance(MARGIN + Duration::from_mins(61));
    let first = clock.now();

    run(&store, &clock);
    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), ZERO_TIME)
    );
    clock.advance(Duration::from_mins(1));
    let second = clock.now();
    run(&store, &clock);

    let detail = "the oldest row due for erasure was overdue by 1h2m0s at a failed run, \
                  and by 1h1m0s at the failed run before it";
    assert_eq!(store.health(), overdue(first, detail, second));
    clock.advance(Duration::from_mins(1));
    run(&store, &clock);
    assert_eq!(store.health(), overdue(first, detail, second));
}

// Go: `TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds`,
// "until a run succeeds".
#[test]
fn given_erasure_overdue_when_a_run_succeeds_then_it_clears_at_that_run() {
    let clock = ManualClock::default();
    let store = failing_store(&clock);
    clock.advance(MARGIN + Duration::from_mins(90));
    run(&store, &clock);
    clock.advance(Duration::from_mins(1));
    run(&store, &clock);
    assert_eq!(store.health().state, HealthState::Degraded);
    store
        .database()
        .execute_batch("DROP TRIGGER held")
        .expect("dropped");
    clock.advance(Duration::from_mins(1));
    let cleared = clock.now();

    run(&store, &clock);

    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), cleared)
    );
}

// The problem ends at a run that succeeds: the next failed run is a new
// problem's first, whose previous age is zero.
#[test]
fn given_a_run_that_succeeds_between_failed_runs_then_the_next_failed_run_starts_a_new_problem() {
    let clock = ManualClock::default();
    let store = failing_store(&clock);
    clock.advance(MARGIN + Duration::from_mins(90));
    run(&store, &clock);
    store
        .database()
        .execute_batch("DROP TRIGGER held")
        .expect("dropped");
    let later = quote("quote-2", "swift").with_erasure(ErasureConfig::at(clock.now()));
    store.add_event_now(later).expect("appended");
    clock.advance(Duration::from_mins(1));
    run(&store, &clock);
    store
        .database()
        .execute_batch(
            "CREATE TRIGGER held BEFORE DELETE ON events \
             BEGIN SELECT RAISE(ABORT, 'held'); END",
        )
        .expect("a trigger");

    clock.advance(MARGIN + Duration::from_mins(61));
    run(&store, &clock);

    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), ZERO_TIME)
    );
}

/// Makes the expiry of `quote-1` unreadable, so that both the run and the
/// measure of the oldest event due fail.
fn spoil_expiry(store: &SqliteStore<ManualClock>) {
    store
        .database()
        .execute_batch("UPDATE events SET expires_nanos = 'not nanoseconds'")
        .expect("an update");
}

// Go: `TestDefaultOnReaderError_GivenAFailedErasureRun_ThenItLogsAtErrorOnlyWhenItAndThePreviousRunFoundARowOverAnHourOverdue`,
// "unknown, failing for over the threshold" and "unknown, failing for the
// threshold".
#[test]
fn given_runs_that_cannot_measure_then_erasure_overdue_is_set_once_they_have_failed_over_an_hour() {
    let clock = ManualClock::new(datetime!(2027-01-01 09:30:15.5 +02:00));
    let store = failing_store(&clock);
    spoil_expiry(&store);
    clock.advance(MARGIN + Duration::from_secs(1));
    let first = clock.now();
    run(&store, &clock);
    clock.advance(Duration::from_hours(1));
    run(&store, &clock);
    assert_eq!(store.health().state, HealthState::Ok, "at exactly one hour");
    clock.advance(Duration::from_secs(1));
    let set = clock.now();

    run(&store, &clock);

    let detail = "the oldest row due for erasure could not be measured, and erasure runs \
                  have failed since 2027-01-01T09:35:16+02:00";
    assert_eq!(store.health(), overdue(first, detail, set));
}

// Go's health stops tracking at `Close`; the rows clear the condition at
// `close`, at its time, so that `health` is `Ok` once it has returned.
#[test]
fn given_erasure_overdue_when_the_store_is_closed_then_it_clears_at_close() {
    let clock = ManualClock::default();
    let store = failing_store(&clock);
    clock.advance(MARGIN + Duration::from_mins(90));
    run(&store, &clock);
    clock.advance(Duration::from_mins(1));
    run(&store, &clock);
    assert_eq!(store.health().state, HealthState::Degraded);
    clock.advance(Duration::from_secs(7));
    let closed = clock.now();

    store.close();

    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), closed)
    );
    clock.advance(Duration::from_mins(1));
    store.close();
    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), closed)
    );
}

#[test]
fn given_a_failed_run_not_yet_alerting_when_the_store_is_closed_then_the_state_is_unchanged() {
    let clock = ManualClock::default();
    let store = failing_store(&clock);
    clock.advance(MARGIN + Duration::from_mins(90));
    run(&store, &clock);

    store.close();

    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), ZERO_TIME)
    );
}

// Go: `erasureOverdue`, from the moment the oldest event due became
// erasable, and zero when no event is due.
#[test]
fn given_events_due_and_not_when_the_age_is_measured_then_it_is_the_oldest_s_or_zero() {
    let clock = ManualClock::default();
    let store = failing_store(&clock);
    let later = quote("quote-2", "swift")
        .with_erasure(ErasureConfig::at(clock.now() + Duration::from_mins(30)));
    store.add_event_now(later).expect("appended");
    let database = store.database();

    let before = super::overdue(&database.connection, clock.now() + MARGIN);
    let within_the_margin = super::overdue(
        &database.connection,
        clock.now() + MARGIN - Duration::from_secs(1),
    );
    let under_a_second = super::overdue(
        &database.connection,
        clock.now() + MARGIN + Duration::from_millis(500),
    );
    let due = super::overdue(
        &database.connection,
        clock.now() + MARGIN + Duration::from_secs(90),
    );
    let both_due = super::overdue(
        &database.connection,
        clock.now() + MARGIN + Duration::from_mins(40),
    );

    assert_eq!(before, Ok(Duration::ZERO));
    assert_eq!(within_the_margin, Ok(Duration::ZERO), "not yet erasable");
    assert_eq!(
        under_a_second,
        Ok(Duration::from_millis(500)),
        "due by less than a second"
    );
    assert_eq!(due, Ok(Duration::from_secs(90)));
    assert_eq!(both_due, Ok(Duration::from_mins(40)), "the oldest's age");
}

// A due expiry that is not a time, in a row the store did not write, is a
// storage error whose detail names it, as the Durable Object store's
// alarm names it: both read it through `common::sql::earliest_expiry`
// (factoring finding 191).
#[test]
fn given_a_due_expiry_that_is_not_a_time_when_the_age_is_measured_then_it_is_a_storage_error_naming_it()
 {
    let clock = ManualClock::default();
    let store = failing_store(&clock);
    let database = store.database();
    database
        .execute_batch("UPDATE events SET expires_nanos = 1000000000")
        .expect("changed");

    let measured = super::overdue(
        &database.connection,
        clock.now() + MARGIN + Duration::from_secs(90),
    );

    assert_eq!(
        measured,
        Err(Error::Storage {
            detail: format!(
                "the earliest expiry is not a time: the time {}.1000000000 at 0 is out of range",
                clock.now().unix_timestamp()
            ),
        })
    );
}

/// Sets `erasure_overdue` on `store`: two failed runs, each finding
/// `quote-1` due for over an hour.
fn set_overdue(store: &SqliteStore<ManualClock>, clock: &ManualClock) {
    clock.advance(MARGIN + Duration::from_mins(90));
    run(store, clock);
    clock.advance(Duration::from_mins(1));
    run(store, clock);
    assert_eq!(store.health().state, HealthState::Degraded);
}

// Every handle is the same store: a clone reports the same health, and
// `close` through a clone clears it for every handle (slice SQ3's
// adversary, round 1, survivor 2).
#[test]
fn given_erasure_overdue_then_a_clone_reports_it_and_its_close_clears_it_for_all() {
    let clock = ManualClock::default();
    let store = failing_store(&clock);
    set_overdue(&store, &clock);
    let clone = store.clone();

    assert_eq!(clone.health(), store.health());
    clone.close();

    assert_eq!(store.health().state, HealthState::Ok);
    assert_eq!(store.health().since, clock.now());
}

/// A store on a file at `path` with `clock`, holding `quote-1`, which
/// expires at the clock's time, and a trigger that refuses its delete, so
/// that each erasure run fails once the event is due.
fn held_file_store(
    clock: &ManualClock,
    path: &crate::open::tests::temp_path::TempPath,
) -> SqliteStore<ManualClock> {
    let store = OpenOptions::new()
        .clock(clock.clone())
        .open(&path.0)
        .expect("a store");
    let expiring = quote("quote-1", "acme").with_erasure(ErasureConfig::at(clock.now()));
    store.add_event_now(expiring).expect("appended");
    store
        .database()
        .execute_batch(
            "CREATE TRIGGER held BEFORE DELETE ON events \
             BEGIN SELECT RAISE(ABORT, 'held'); END",
        )
        .expect("a trigger");
    store
}

/// Deletes every event of `store`, as another writer would, and takes the
/// file's write lock on another connection, and sets the store's
/// connection to wait for no lock (slice T27), so that the next run fails
/// at once and then measures no event due. The lock is held until the
/// connection returned is dropped.
fn nothing_due_and_locked(
    store: &SqliteStore<ManualClock>,
    path: &crate::open::tests::temp_path::TempPath,
) -> rusqlite::Connection {
    store
        .database()
        .execute_batch("DROP TRIGGER held; DELETE FROM events")
        .expect("erased by another writer");
    let other = rusqlite::Connection::open(&path.0).expect("another connection");
    other
        .execute_batch("BEGIN IMMEDIATE")
        .expect("the write lock");
    store
        .database()
        .busy_timeout(Duration::ZERO)
        .expect("the store's connection waits for no lock");
    other
}

// Go: `TestHealth_GivenErasureOverdue_WhenAnotherStoreErasesAndTheNextRunIsRefused_ThenErasureIsNoLongerOverdueAndTheRefusalHolds`
// (`health_erasure_test.go`): a failed run that finds nothing due measures
// zero, and clears the condition. Here the row is deleted on the file, and
// the run fails because another connection holds the write lock. The
// test sets the store's connection to wait for no lock, so that the run
// fails at once where the store's own busy timeout would wait 1 s first;
// the run fails in the same way either way (slice T27).
#[test]
fn given_erasure_overdue_when_a_failed_run_finds_nothing_due_then_it_clears_at_that_run() {
    let clock = ManualClock::default();
    let path = crate::open::tests::temp_path::TempPath::new("erasure-nothing-due");
    let store = held_file_store(&clock, &path);
    set_overdue(&store, &clock);
    let other = nothing_due_and_locked(&store, &path);
    clock.advance(Duration::from_mins(1));
    let cleared = clock.now();

    run(&store, &clock);

    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), cleared)
    );
    drop(other);
}

// As above, once the problem has lasted over an hour: the age measured is
// zero, not "could not be measured", so the condition clears as in Go,
// where the rule for an unmeasured age (failing for over an hour) would
// keep it (slice SQ3's adversary, round 2, survivor 1; `TIDY.md`,
// "2027-01-01, slice SQ3", item 11).
#[test]
fn given_erasure_overdue_for_over_an_hour_when_a_failed_run_finds_nothing_due_then_it_clears() {
    let clock = ManualClock::default();
    let path = crate::open::tests::temp_path::TempPath::new("erasure-nothing-due-hour");
    let store = held_file_store(&clock, &path);
    set_overdue(&store, &clock);
    let other = nothing_due_and_locked(&store, &path);
    clock.advance(Duration::from_hours(1));
    let cleared = clock.now();

    run(&store, &clock);

    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), cleared)
    );
    drop(other);
}

// A problem over an hour old whose first run measured an age under the
// alert: a failed run that finds nothing due measures zero, so the
// condition is not set (survivor 1 above, the other way round).
#[test]
fn given_a_problem_over_an_hour_old_when_a_failed_run_finds_nothing_due_then_erasure_overdue_is_not_set()
 {
    let clock = ManualClock::default();
    let path = crate::open::tests::temp_path::TempPath::new("erasure-nothing-due-unset");
    let store = held_file_store(&clock, &path);
    clock.advance(MARGIN + Duration::from_mins(1));
    run(&store, &clock);
    let other = nothing_due_and_locked(&store, &path);
    clock.advance(Duration::from_mins(61));

    run(&store, &clock);

    assert_eq!(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), ZERO_TIME)
    );
    drop(other);
}
