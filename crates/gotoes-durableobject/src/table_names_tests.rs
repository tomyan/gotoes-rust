//! Every statement the shared SQL code (`crates/gotoes-sqlite/src/common/`)
//! and this crate run names tables and indexes only with the prefix
//! `gotoes_` that this crate's `table!` gives (`MAPPING.md`, Area O, "Table
//! names"): a statement written with a bare `events`, or a mistake in the
//! crate's `table!`, is refused here natively, where otherwise only the
//! workers stage would find it (factoring finding 189). Not in Go, which
//! has no Durable Object store. The database is a fake that records each
//! statement and answers every query with no rows.

use std::sync::{Mutex, PoisonError};

use gotoes::{
    EraseScope, ErasureConfig, Event, EventKey, EventMetadata, Filter, Owners, QueryOptions, Start,
};
use gotoes_testkit::seq;
use serde_json::value::RawValue;
use time::macros::datetime;

use crate::Error;
use crate::common::sql::read::EARLIEST_EXPIRY;
use crate::common::sql::{self, Candidates, Conditions};
use crate::common::{Database, Row, Value, prepare};

/// The time of every read.
const NOW: time::OffsetDateTime = datetime!(2027-03-03 12:00 UTC);

/// A database that records every statement and answers with no rows.
#[derive(Default)]
struct Recorder {
    statements: Mutex<Vec<String>>,
}

impl Recorder {
    fn record(&self, sql: &str) {
        self.statements
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(sql.to_owned());
    }

    fn statements(&self) -> Vec<String> {
        self.statements
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Database for Recorder {
    fn execute(&self, sql: &str, _parameters: &[Value]) -> Result<(), Error> {
        self.record(sql);
        Ok(())
    }

    fn query(&self, sql: &str, _parameters: &[Value]) -> Result<Vec<Row>, Error> {
        self.record(sql);
        if sql.starts_with("PRAGMA table_info(") {
            return Ok(every_column());
        }
        Ok(Vec::new())
    }

    fn transaction<T>(&mut self, body: impl FnOnce(&Self) -> Result<T, Error>) -> Result<T, Error> {
        body(self)
    }
}

/// The answer of `PRAGMA table_info` for any table: every column the store
/// uses of any of its tables, so that the open's check of the columns
/// passes and the statements after it, the indexes among them, run. A
/// column the store comes to use and this list lacks stops the check, and
/// the test's count of statements falls.
fn every_column() -> Vec<Row> {
    const COLUMNS: [&str; 21] = [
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
        "only",
        "last_seq",
        "seed",
        "version",
    ];
    let names: std::sync::Arc<[String]> = ["cid".to_owned(), "name".to_owned()].into();
    COLUMNS
        .into_iter()
        .zip(0..)
        .map(|(column, cid)| {
            Row::new(
                vec![Ok(Value::Integer(cid)), Ok(column.into())],
                names.clone(),
            )
        })
        .collect()
}

/// The words after which SQL names a table or an index.
const NAMING: [&str; 6] = ["FROM", "INTO", "UPDATE", "TABLE", "INDEX", "ON"];

/// The names `sql` gives tables and indexes: the word after each of
/// [`NAMING`], past `IF NOT EXISTS`. A subquery's `(` is not a name.
fn names(sql: &str) -> Vec<String> {
    let words: Vec<&str> = sql
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|word| !word.is_empty())
        .collect();
    let mut names = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if let Some(table) = word.strip_prefix("table_info(") {
            names.push(table.trim_end_matches(')').to_owned());
            continue;
        }
        if !NAMING.contains(word) {
            continue;
        }
        let rest = &words[index + 1..];
        let rest = rest
            .strip_prefix(&["IF", "NOT", "EXISTS"][..])
            .unwrap_or(rest);
        if let Some(name) = rest.first() {
            let name: String = name
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                names.push(name);
            }
        }
    }
    names
}

/// `json_each`, the table-valued function a filter's list is read with,
/// is not a table of the store.
fn is_the_stores(name: &str) -> bool {
    name.starts_with("gotoes_") || name == "json_each"
}

/// The key of the quote at sequence 1.
fn key() -> EventKey {
    EventKey {
        owner: "carrier:acme".to_owned(),
        namespace: "quotes".to_owned(),
        aggregate_type: "delivery".to_owned(),
        aggregate_id: "delivery-1".to_owned(),
        id: "quote-1".to_owned(),
    }
}

/// A quote at sequence 1 that expires.
fn quote() -> Event {
    let expires = datetime!(2027-03-04 12:00 UTC);
    let metadata = EventMetadata::new(seq(1), key(), NOW, "quote_received_v1")
        .with_erasure(ErasureConfig::at(expires));
    Event {
        metadata,
        data: RawValue::from_string("{\"price\":\"12.50\"}".to_owned()).expect("JSON"),
    }
}

/// Runs every shared statement, and this crate's own, on `database`.
fn run_every_statement(database: &mut Recorder) {
    let _ = prepare(database, None);
    let _ = prepare(database, Some(seq(120)));
    let _ = sql::create_tables(database);
    let _ = sql::check_version_table(database);
    let _ = sql::check_tables(database);
    let _ = sql::version(database);
    let _ = sql::insert_version(database);
    let _ = sql::counter(database);
    let _ = sql::insert_counter(database, None);
    let _ = sql::holds_events(database);
    let _ = sql::highest(database);
    let event = quote();
    let _ = sql::insert(database, std::slice::from_ref(&event));
    let _ = sql::stored_by_key(database, &key());
    let _ = sql::delete(database, seq(1));
    let scope =
        EraseScope::new("carrier:acme", "quotes", "delivery", "delivery-1").expect("a scope");
    let _ = sql::delete_aggregate(database, &scope);
    let _ = sql::event(database, seq(1));
    let _ = sql::due(database, NOW, |_| ());
    let _ = database.query(EARLIEST_EXPIRY, &[]);
    reads(database);
}

/// The reads of a query with every filter field and bound, and of one
/// with no filter.
fn reads(database: &Recorder) {
    let filter = Filter::default()
        .with_owners(Owners::Only(vec!["carrier:acme".to_owned()]))
        .with_namespace("quotes")
        .with_schema_types(["quote_received_v1"])
        .with_aggregate_type("delivery")
        .with_aggregate_ids(["delivery-1"]);
    let mut options = QueryOptions::default();
    options.start = Start::Time(NOW);
    options.to_seq = Some(seq(9));
    for filters in [vec![filter], Vec::new()] {
        let conditions = Conditions::new(filters, &options);
        let candidates = Candidates {
            conditions: &conditions,
            after: Some(seq(1)),
            now: NOW,
        };
        let _ = sql::oldest(database, &candidates, Some(5), |_| ());
        let _ = sql::newest(database, &candidates, 5, |_| ());
        let _ = sql::boundary(database, &candidates, "quote_received_v1", |_| ());
    }
}

#[test]
fn given_every_statement_then_each_names_tables_only_with_the_gotoes_prefix() {
    let mut database = Recorder::default();

    run_every_statement(&mut database);

    let statements = database.statements();
    assert!(statements.len() >= 25, "{statements:#?}");
    for statement in &statements {
        let names = names(statement);
        assert!(!names.is_empty(), "{statement}");
        for name in names {
            assert!(is_the_stores(&name), "{name} in {statement}");
        }
    }
}

#[test]
fn given_a_table_without_the_prefix_then_it_is_found() {
    assert_eq!(
        names("SELECT seq FROM events WHERE seq IN (SELECT value FROM json_each(?1))"),
        ["events", "json_each"]
    );
    assert_eq!(
        names("CREATE INDEX IF NOT EXISTS gotoes_events_by_expiry ON events (expires_seconds)"),
        ["gotoes_events_by_expiry", "events"]
    );
    assert_eq!(names("PRAGMA table_info(events)"), ["events"]);
    assert!(!is_the_stores("events"));
    assert!(!is_the_stores("sequence_counter"));
    assert!(is_the_stores("gotoes_events"));
}
