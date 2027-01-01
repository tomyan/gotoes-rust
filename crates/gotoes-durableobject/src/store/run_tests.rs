//! One run of the erasure and the alarm set after it (`run`, which
//! `run_alarm` calls with the object's storage): the next alarm is read
//! after the erasure, a refused erasure is an error and rolled back, and a
//! failed run sets the alarm one `INTERVAL` on after reading it afresh.
//! Not in Go, whose stores erase on a fixed interval. The database is a
//! fake that keeps rows of quotes with an expiry and answers the
//! statements the erasure runs; the alarm's storage is a fake that answers
//! each call at once.
//! These are the wrong implementations N16, N2, N4 and N17 of
//! `reviews/DO3/adversary.md`, round 2 (`TIDY.md`, "2027-01-01, slice
//! DO3", item 14), V3 to V5 of `reviews/T26/adversary.md`, round 1, and
//! R3 of its round 2 (`TIDY.md`, "2027-01-01, slice T26", item 5).

use std::sync::{Arc, Mutex, PoisonError};

use gotoes_localstore::Lifecycle;
use gotoes_testkit::{ManualClock, ready_now};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

use super::{EARLIEST_EXPIRY, run};
use crate::Error;
use crate::alarm::{self, Alarm, AlarmStorage};
use crate::common::{Database, Row, Settings, Store, Value};

/// The time of every run.
const NOW: OffsetDateTime = datetime!(2027-03-03 12:00 UTC);

/// The names of the columns a read of events selects, in order.
const COLUMNS: [&str; 17] = [
    "seq",
    "owner",
    "namespace",
    "aggregate_type",
    "aggregate_id",
    "id",
    "schema_type",
    "created_seconds",
    "created_nanos",
    "created_offset",
    "erasure",
    "expires_seconds",
    "expires_nanos",
    "expires_offset",
    "actor",
    "agent",
    "data",
];

/// A stored quote: its sequence and expiry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stored {
    seq: i64,
    expires: OffsetDateTime,
}

/// What the fake database refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refuse {
    Nothing,
    /// Every `DELETE`, as a `BEFORE DELETE` trigger that raises would.
    Delete,
    /// The query of the earliest expiry.
    EarliestExpiry,
}

/// A database of quotes, each with an expiry.
struct Quotes {
    rows: Mutex<Vec<Stored>>,
    refuse: Refuse,
}

impl Quotes {
    fn new(rows: Vec<Stored>, refuse: Refuse) -> Self {
        Self {
            rows: Mutex::new(rows),
            refuse,
        }
    }

    /// The quotes stored.
    fn stored(&self) -> Vec<Stored> {
        self.rows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The row of the events table for `stored`.
    fn row(stored: Stored) -> Row {
        let names: Arc<[String]> = COLUMNS.map(str::to_owned).into();
        let created = datetime!(2027-03-01 09:00 UTC);
        let values = vec![
            Value::Integer(stored.seq),
            Value::from("carrier:acme"),
            Value::from("quotes"),
            Value::from("delivery"),
            Value::from("delivery-1"),
            Value::Text(format!("quote-{}", stored.seq)),
            Value::from("quote_received_v1"),
            Value::Integer(created.unix_timestamp()),
            Value::Integer(0),
            Value::Integer(0),
            Value::Integer(1),
            Value::Integer(stored.expires.unix_timestamp()),
            Value::Integer(i64::from(stored.expires.nanosecond())),
            Value::Integer(0),
            Value::from("dispatcher"),
            Value::Null,
            Value::from("{\"price\":\"12.50\"}"),
        ];
        Row::new(values.into_iter().map(Ok).collect(), names)
    }

    /// The seconds and nanoseconds of `stored`'s expiry, as stored.
    fn expiry(stored: &Stored) -> (i64, i64) {
        (
            stored.expires.unix_timestamp(),
            i64::from(stored.expires.nanosecond()),
        )
    }

    /// The answer to the query of the earliest expiry.
    fn earliest_expiry(&self) -> Result<Vec<Row>, Error> {
        if self.refuse == Refuse::EarliestExpiry {
            return Err(Error::Storage {
                detail: "read refused".to_owned(),
            });
        }
        let names: Arc<[String]> = ["expires_seconds", "expires_nanos"]
            .map(str::to_owned)
            .into();
        let earliest = self.stored().iter().map(Self::expiry).min();
        Ok(earliest
            .map(|(seconds, nanos)| {
                Row::new(
                    vec![Ok(Value::Integer(seconds)), Ok(Value::Integer(nanos))],
                    names,
                )
            })
            .into_iter()
            .collect())
    }
}

impl Database for Quotes {
    fn execute(&self, sql: &str, parameters: &[Value]) -> Result<(), Error> {
        assert_eq!(sql, "DELETE FROM gotoes_events WHERE seq = ?1");
        if self.refuse == Refuse::Delete {
            return Err(Error::Storage {
                detail: "delete refused".to_owned(),
            });
        }
        let [Value::Integer(seq)] = parameters else {
            panic!("the deleted sequence: {parameters:?}");
        };
        self.rows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|stored| stored.seq != *seq);
        Ok(())
    }

    fn query(&self, sql: &str, parameters: &[Value]) -> Result<Vec<Row>, Error> {
        if sql == EARLIEST_EXPIRY {
            return self.earliest_expiry();
        }
        assert!(
            sql.contains("(expires_seconds, expires_nanos) < (?1, ?2)"),
            "the query of the due events: {sql}"
        );
        let [Value::Integer(seconds), Value::Integer(nanos)] = parameters else {
            panic!("the due query's bound: {parameters:?}");
        };
        Ok(self
            .stored()
            .into_iter()
            .filter(|stored| Self::expiry(stored) < (*seconds, *nanos))
            .map(Self::row)
            .collect())
    }

    /// Rolls the rows back when `body` fails.
    fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error> {
        let before = self.stored();
        let answer = body(self);
        if answer.is_err() {
            *self.rows.lock().unwrap_or_else(PoisonError::into_inner) = before;
        }
        answer
    }
}

/// The object's alarm as a fake storage holds it: answered at once, each
/// set refused while `refusing` holds.
#[derive(Default)]
struct AlarmSet {
    at: Mutex<Option<i64>>,
    refusing: std::sync::atomic::AtomicBool,
}

impl AlarmSet {
    fn at(&self) -> Option<i64> {
        *self.at.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Refuses every later set, as the platform refuses a time it does not
    /// take.
    fn refuse(&self) {
        self.refusing
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Deletes the alarm, as the platform does once it has fired.
    fn delete(&self) {
        *self.at.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl AlarmStorage for Arc<AlarmSet> {
    async fn get(&self) -> Result<Option<i64>, Error> {
        Ok(self.at())
    }

    /// Refuses a time outside those workerd takes, as workerd does: 1 to
    /// 9 223 372 036 854 ms since 1970 (`crate::alarm::LATEST`'s source).
    async fn set(&self, at: i64) -> Result<(), Error> {
        let refusing = self.refusing.load(std::sync::atomic::Ordering::SeqCst);
        if refusing || !(1..=9_223_372_036_854).contains(&at) {
            return Err(Error::Storage {
                detail: "alarm refused".to_owned(),
            });
        }
        *self.at.lock().unwrap_or_else(PoisonError::into_inner) = Some(at);
        Ok(())
    }
}

/// A store on `quotes` at [`NOW`], the alarm on a new fake storage, and
/// that storage.
fn store(
    quotes: Quotes,
) -> (
    Store<Quotes, ManualClock>,
    Alarm<Arc<AlarmSet>>,
    Arc<AlarmSet>,
) {
    store_on(quotes, ManualClock::new(NOW))
}

/// A store on `quotes` with `clock`, the alarm on a new fake storage, and
/// that storage.
fn store_on(
    quotes: Quotes,
    clock: ManualClock,
) -> (
    Store<Quotes, ManualClock>,
    Alarm<Arc<AlarmSet>>,
    Arc<AlarmSet>,
) {
    let settings = Settings {
        clock,
        markers: Arc::new(|| Ok(1)),
        lifecycle: Lifecycle::live_only(),
        last_seq: 1 << 53,
    };
    let set = Arc::new(AlarmSet::default());
    (
        Store::new(quotes, settings),
        Alarm::new(Arc::clone(&set)),
        set,
    )
}

/// A quote erasable at [`NOW`] (past its expiry and the margin), and one
/// that expires an hour after it.
fn due_and_later() -> (Stored, Stored) {
    (
        Stored {
            seq: 1,
            expires: NOW - Duration::minutes(10),
        },
        Stored {
            seq: 2,
            expires: NOW + Duration::hours(1),
        },
    )
}

#[test]
fn given_a_due_quote_and_a_later_one_when_run_then_the_next_alarm_is_the_later_ones() {
    let (due, later) = due_and_later();
    let (store, alarm, set) = store(Quotes::new(vec![due, later], Refuse::Nothing));

    let next = ready_now(run(&store, &alarm));

    let at = alarm::alarm_at(later.expires).expect("an alarm");
    assert_eq!(next, Ok(alarm::time_of(at)));
    assert_eq!(set.at(), Some(at));
    assert_eq!(store.database().stored(), [later]);
}

#[test]
fn given_only_a_due_quote_when_run_then_no_next_alarm_is_returned_or_set() {
    let (due, _) = due_and_later();
    let (store, alarm, set) = store(Quotes::new(vec![due], Refuse::Nothing));

    let next = ready_now(run(&store, &alarm));

    assert_eq!(next, Ok(None));
    assert_eq!(set.at(), None);
    assert_eq!(store.database().stored(), []);
}

#[test]
fn given_a_refused_delete_when_run_then_it_fails_nothing_is_erased_and_the_alarm_is_retried() {
    let (due, later) = due_and_later();
    let (store, alarm, set) = store(Quotes::new(vec![due, later], Refuse::Delete));

    let next = ready_now(run(&store, &alarm));

    assert_eq!(
        next,
        Err(Error::Storage {
            detail: "delete refused".to_owned()
        })
    );
    assert_eq!(store.database().stored(), [due, later]);
    assert_eq!(set.at(), alarm::retry_at(NOW));
}

#[test]
fn given_the_fired_alarm_gone_and_a_refused_read_when_run_then_the_alarm_is_retried() {
    let (due, later) = due_and_later();
    let (store, alarm, set) = store(Quotes::new(vec![due, later], Refuse::EarliestExpiry));
    let fired = alarm::alarm_at(NOW - Duration::minutes(6)).expect("an alarm");
    ready_now(alarm.ask(fired)).expect("the alarm set");
    assert_eq!(set.at(), Some(fired));
    set.delete();

    let next = ready_now(run(&store, &alarm));

    assert_eq!(
        next,
        Err(Error::Storage {
            detail: "read refused".to_owned()
        })
    );
    assert_eq!(store.database().stored(), [later]);
    assert_eq!(set.at(), alarm::retry_at(NOW));
}

#[test]
fn given_the_fired_alarm_gone_when_run_then_the_next_alarm_is_set_after_reading_it_again() {
    let (due, later) = due_and_later();
    let (store, alarm, set) = store(Quotes::new(vec![due, later], Refuse::Nothing));
    let fired = alarm::alarm_at(NOW - Duration::minutes(6)).expect("an alarm");
    ready_now(alarm.ask(fired)).expect("the alarm set");
    set.delete();

    let next = ready_now(run(&store, &alarm));

    let at = alarm::alarm_at(later.expires).expect("an alarm");
    assert_eq!(next, Ok(alarm::time_of(at)));
    assert_eq!(set.at(), Some(at));
}

#[test]
fn given_a_refused_alarm_when_run_then_the_refusal_is_returned_and_the_due_quote_is_erased() {
    let (due, later) = due_and_later();
    let (store, alarm, set) = store(Quotes::new(vec![due, later], Refuse::Nothing));
    set.refuse();

    let next = ready_now(run(&store, &alarm));

    assert_eq!(
        next,
        Err(Error::Storage {
            detail: "alarm refused".to_owned()
        })
    );
    assert_eq!(store.database().stored(), [later]);
    assert_eq!(set.at(), None);
}

#[test]
fn given_a_failed_run_and_a_refused_retry_then_the_runs_error_is_returned() {
    for (refuse, detail) in [
        (Refuse::Delete, "delete refused"),
        (Refuse::EarliestExpiry, "read refused"),
    ] {
        let (due, later) = due_and_later();
        let (store, alarm, set) = store(Quotes::new(vec![due, later], refuse));
        set.refuse();

        let next = ready_now(run(&store, &alarm));

        assert_eq!(
            next,
            Err(Error::Storage {
                detail: detail.to_owned()
            })
        );
        assert_eq!(set.at(), None);
    }
}

#[test]
fn given_a_run_that_leaves_no_expiry_when_a_later_quote_asks_then_its_alarm_is_set() {
    let (due, later) = due_and_later();
    let (store, alarm, set) = store(Quotes::new(vec![due], Refuse::Nothing));
    let fired = alarm::alarm_at(NOW - Duration::minutes(6)).expect("an alarm");
    ready_now(alarm.ask(fired)).expect("the alarm set");
    set.delete();
    assert_eq!(ready_now(run(&store, &alarm)), Ok(None));
    let asked = alarm::alarm_at(later.expires).expect("an alarm");

    ready_now(alarm.ask(asked)).expect("the later quote's alarm");

    // The run forgot the fired alarm's time, so the later quote's alarm is
    // set, not taken as covered by an alarm that is gone.
    assert_eq!(set.at(), Some(asked));
}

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
