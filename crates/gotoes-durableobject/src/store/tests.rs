//! The earliest expiry among the stored events, from which `run_alarm`
//! sets the next alarm. Not in Go, whose stores erase on a fixed interval.
//! The database is a fake that answers the one query with the rows given.

use std::sync::{Arc, Mutex};

use time::macros::datetime;

use super::earliest_expiry;
use crate::Error;
use crate::common::sql::read::EARLIEST_EXPIRY;
use crate::common::{Database, Row, Value};

/// A database that answers every query with `rows` and records the
/// statements asked of it.
struct Answering {
    rows: Vec<Row>,
    asked: Mutex<Vec<String>>,
}

impl Answering {
    /// The database whose every answer is `rows`, each the two columns of
    /// the query.
    fn new(rows: Vec<Vec<Value>>) -> Self {
        let names: Arc<[String]> = ["expires_seconds", "expires_nanos"]
            .map(str::to_owned)
            .into();
        Self {
            rows: rows
                .into_iter()
                .map(|values| Row::new(values.into_iter().map(Ok).collect(), Arc::clone(&names)))
                .collect(),
            asked: Mutex::new(Vec::new()),
        }
    }
}

impl Database for Answering {
    fn execute(&self, sql: &str, _parameters: &[Value]) -> Result<(), Error> {
        panic!("no statement is run: {sql}");
    }

    fn query(&self, sql: &str, parameters: &[Value]) -> Result<Vec<Row>, Error> {
        assert!(parameters.is_empty());
        self.asked.lock().expect("the record").push(sql.to_owned());
        Ok(self.rows.clone())
    }

    fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error> {
        body(self)
    }
}

#[test]
fn given_the_query_then_it_selects_the_earliest_expiry_of_the_stores_events() {
    assert_eq!(
        EARLIEST_EXPIRY,
        "SELECT expires_seconds, expires_nanos FROM gotoes_events \
         WHERE expires_seconds IS NOT NULL ORDER BY expires_seconds, expires_nanos LIMIT 1"
    );
    let database = Answering::new(Vec::new());

    assert_eq!(earliest_expiry(&database), Ok(None));
    assert_eq!(
        *database.asked.lock().expect("the record"),
        [EARLIEST_EXPIRY]
    );
}

#[test]
fn given_an_expiry_then_it_is_the_seconds_and_nanoseconds_stored() {
    let expires = datetime!(2027-03-03 12:00:00.123_456_789 UTC);
    let seconds = expires.unix_timestamp();
    let database = Answering::new(vec![vec![
        Value::Integer(seconds),
        Value::Integer(123_456_789),
    ]]);

    assert_eq!(earliest_expiry(&database), Ok(Some(expires)));
}

#[test]
fn given_an_expiry_before_1970_then_its_nanoseconds_are_added_to_its_seconds() {
    let expires = datetime!(1969-12-31 23:59:58.250 UTC);
    let database = Answering::new(vec![vec![Value::Integer(-2), Value::Integer(250_000_000)]]);

    assert_eq!(earliest_expiry(&database), Ok(Some(expires)));
}

#[test]
fn given_an_expiry_outside_the_times_held_then_it_is_a_storage_error() {
    let database = Answering::new(vec![vec![Value::Integer(i64::MAX), Value::Integer(0)]]);

    assert!(
        matches!(earliest_expiry(&database), Err(Error::Storage { detail }) if detail.starts_with("the earliest expiry is not a time")),
    );
}

// A stored time is decoded as every other read decodes one (`row::at`):
// nanoseconds outside a second are refused, not added to the seconds
// (`TIDY.md`, "2027-01-01, slice T26", new entry 2).
#[test]
fn given_nanoseconds_outside_a_second_then_it_is_a_storage_error_naming_the_time() {
    for nanos in [-1, 1_000_000_000] {
        let database = Answering::new(vec![vec![
            Value::Integer(1_800_000_000),
            Value::Integer(nanos),
        ]]);

        assert_eq!(
            earliest_expiry(&database),
            Err(Error::Storage {
                detail: format!(
                    "the earliest expiry is not a time: the time 1800000000.{nanos} at 0 is out of range"
                ),
            }),
        );
    }
}
