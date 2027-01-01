//! Runs of the erasure with quotes whose alarm is at or past the latest
//! time workerd takes (founder decision 116): the alarm is set at the
//! latest time, a run there erases only what is due and sets it there
//! again, and an application's earlier alarm is kept. Not in Go, whose
//! stores erase on a fixed interval. The fakes are those of `run_tests`.

use gotoes_testkit::{ManualClock, ready_now};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

use super::{Quotes, Refuse, Stored, run, store, store_on};
use crate::alarm::{self, AlarmStorage};

/// The latest time workerd takes for an alarm (`alarm::LATEST`).
fn latest() -> OffsetDateTime {
    alarm::time_of(alarm::LATEST).expect("a time")
}

/// A quote that expires at the end of 9999, whose erasable time is after
/// the latest alarm time.
const FOREVER: Stored = Stored {
    seq: 9,
    expires: datetime!(9999-12-31 23:50 UTC),
};

#[test]
fn given_a_quote_erasable_after_the_latest_alarm_time_when_run_then_it_is_kept_and_the_alarm_set_at_the_latest()
 {
    let (store, alarm, set) = store(Quotes::new(vec![FOREVER], Refuse::Nothing));

    let next = ready_now(run(&store, &alarm));

    let erasable = alarm::alarm_at(FOREVER.expires).and_then(alarm::time_of);
    assert_eq!(next, Ok(erasable));
    assert_eq!(set.at(), Some(alarm::LATEST));
    assert_eq!(store.database().stored(), [FOREVER]);
}

// The alarm set at the latest time fires: the quote due then is erased,
// the one erasable after it is kept, and the alarm is set at the latest
// time again, not refused.
#[test]
fn given_the_alarm_at_the_latest_time_fired_when_run_then_only_the_due_quote_is_erased_and_it_is_set_there_again()
 {
    let due = Stored {
        seq: 1,
        expires: latest() - Duration::minutes(10),
    };
    let clock = ManualClock::new(latest());
    let (store, alarm, set) = store_on(Quotes::new(vec![due, FOREVER], Refuse::Nothing), clock);
    ready_now(alarm.ask(alarm::LATEST + 1)).expect("the alarm set");
    assert_eq!(set.at(), Some(alarm::LATEST));
    set.delete();

    let next = ready_now(run(&store, &alarm));

    assert!(matches!(next, Ok(Some(_))), "{next:?}");
    assert_eq!(store.database().stored(), [FOREVER]);
    assert_eq!(set.at(), Some(alarm::LATEST));
}

// Before the latest time, a quote due before it names the alarm; once it
// is erased, the alarm moves forward to the latest time.
#[test]
fn given_a_quote_due_before_the_latest_time_when_its_alarm_fires_then_the_next_is_the_latest() {
    let soon = Stored {
        seq: 1,
        expires: latest() - Duration::minutes(40),
    };
    let clock = ManualClock::new(latest() - Duration::hours(1));
    let (store, alarm, set) = store_on(
        Quotes::new(vec![soon, FOREVER], Refuse::Nothing),
        clock.clone(),
    );

    ready_now(run(&store, &alarm)).expect("the first run");
    let soon_at = alarm::alarm_at(soon.expires).expect("an alarm");
    assert_eq!(set.at(), Some(soon_at));
    assert_eq!(store.database().stored(), [soon, FOREVER]);
    set.delete();
    clock.advance_to(alarm::time_of(soon_at).expect("a time"));

    ready_now(run(&store, &alarm)).expect("the second run");

    assert_eq!(store.database().stored(), [FOREVER]);
    assert_eq!(set.at(), Some(alarm::LATEST));
}

// After a run that leaves the alarm at the latest time, the application
// sets its own earlier alarm; a quote expiring in 3000, whose alarm is
// also past the latest time, leaves the application's alarm alone
// (`reviews/DO4/adversary.md`, round 1, A5).
#[test]
fn given_the_alarm_at_the_latest_time_and_an_earlier_own_alarm_when_a_quote_past_it_asks_then_the_own_is_kept()
 {
    let (store, alarm, set) = store(Quotes::new(vec![FOREVER], Refuse::Nothing));
    ready_now(run(&store, &alarm)).expect("the run");
    assert_eq!(set.at(), Some(alarm::LATEST));
    let own = alarm::LATEST - 1000;
    ready_now(AlarmStorage::set(&set, own)).expect("the application's alarm");

    let at = alarm::alarm_at(datetime!(3000-01-01 00:00 UTC)).expect("an alarm");
    ready_now(alarm.ask(at)).expect("the ask");

    assert_eq!(set.at(), Some(own));
}
