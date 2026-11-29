//! Reads `golden/postgres_reader_error.json`, which
//! `golden/gen/postgres_reader_error_gen_test.go.txt` writes from the Go
//! code, and builds the Rust values its cases name. It holds no test of
//! its own; the table tests use it.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use gotoes_postgres::{ReaderError, ReaderErrorCause, ReaderStep};

const GOLDEN: &str = include_str!("../../../../golden/postgres_reader_error.json");

/// The whole file.
#[derive(Deserialize)]
pub(crate) struct Golden {
    pub(crate) constants: BTreeMap<String, i64>,
    pub(crate) steps: BTreeMap<String, String>,
    pub(crate) levels: Levels,
    pub(crate) records: Vec<Record>,
    /// Attempt and the delay in nanoseconds.
    pub(crate) retry_delays: Vec<(i64, i64)>,
    pub(crate) runs: Vec<Run>,
}

/// One row of the table of levels: step, unrecoverable, how long the
/// problem has lasted, overdue, previous overdue, overdue unknown, level,
/// index into `messages`, index into `attribute_keys`.
pub(crate) type LevelCase = (String, bool, i64, i64, i64, bool, String, usize, usize);

#[derive(Deserialize)]
pub(crate) struct Levels {
    pub(crate) messages: Vec<String>,
    pub(crate) attribute_keys: Vec<String>,
    pub(crate) cases: Vec<LevelCase>,
}

/// A Go `ReaderError`, as the generator writes one.
#[derive(Deserialize, Debug)]
pub(crate) struct GoReaderError {
    pub(crate) table: String,
    pub(crate) err: String,
    pub(crate) watermark: i64,
    pub(crate) since: String,
    pub(crate) at: String,
    pub(crate) attempt: u32,
    pub(crate) retry_in_ns: i64,
    pub(crate) step: String,
    pub(crate) erasure_overdue_ns: i64,
    pub(crate) erasure_overdue_unknown: bool,
    pub(crate) erasure_overdue_previous_ns: i64,
    pub(crate) unrecoverable: bool,
}

#[derive(Deserialize)]
pub(crate) struct Record {
    pub(crate) name: String,
    pub(crate) input: GoReaderError,
    pub(crate) level: String,
    pub(crate) message: String,
    pub(crate) attributes: Vec<Attribute>,
}

#[derive(Deserialize)]
pub(crate) struct Attribute {
    pub(crate) key: String,
    pub(crate) kind: String,
    pub(crate) value: serde_json::Value,
}

#[derive(Deserialize)]
pub(crate) struct Run {
    pub(crate) name: String,
    pub(crate) events: Vec<Event>,
}

/// One event of a run: a failed attempt, or the success that ends the
/// problem.
#[derive(Deserialize)]
pub(crate) struct Event {
    pub(crate) succeed: bool,
    pub(crate) after_ns: i64,
    pub(crate) progressed: bool,
    pub(crate) step: String,
    pub(crate) err: String,
    pub(crate) watermark: i64,
    pub(crate) recorded: Option<GoReaderError>,
    pub(crate) retry_delay_ns: i64,
}

pub(crate) fn golden() -> Golden {
    serde_json::from_str(GOLDEN).expect("golden/postgres_reader_error.json decodes")
}

/// The `since` of every case the generator builds itself (`zzSince`).
pub(crate) fn since() -> OffsetDateTime {
    time::macros::datetime!(2026-10-13 12:00:00 UTC)
}

pub(crate) fn nanoseconds(count: i64) -> Duration {
    Duration::from_nanos(u64::try_from(count).expect("the duration is not negative"))
}

/// `since()` moved by `count` nanoseconds, which may be negative.
pub(crate) fn after(count: i64) -> OffsetDateTime {
    since() + time::Duration::nanoseconds(count)
}

pub(crate) fn moment(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text, &Rfc3339).expect("the time is RFC 3339")
}

/// The step Go writes as `name`.
pub(crate) fn step(name: &str) -> ReaderStep {
    let all = [
        ReaderStep::Read,
        ReaderStep::Fill,
        ReaderStep::Checkpoint,
        ReaderStep::Erase,
    ];
    let mut matching = all.into_iter().filter(|step| step.as_str() == name);
    let found = matching.next();
    assert!(matching.next().is_none(), "two steps are named {name:?}");
    found.unwrap_or_else(|| panic!("no step is named {name:?}"))
}

/// A cause with the text Go's error has and no PostgreSQL error in it, as
/// the generator's `errors.New` values have none.
pub(crate) fn cause(text: &str) -> ReaderErrorCause {
    ReaderErrorCause {
        text: text.to_owned(),
        sqlstate: None,
    }
}

impl GoReaderError {
    pub(crate) fn to_rust(&self) -> ReaderError {
        ReaderError {
            table: self.table.clone(),
            err: cause(&self.err),
            watermark: self.watermark,
            since: moment(&self.since),
            at: moment(&self.at),
            attempt: self.attempt,
            retry_in: nanoseconds(self.retry_in_ns),
            step: step(&self.step),
            erasure_overdue: nanoseconds(self.erasure_overdue_ns),
            erasure_overdue_unknown: self.erasure_overdue_unknown,
            erasure_overdue_previous: nanoseconds(self.erasure_overdue_previous_ns),
            unrecoverable: self.unrecoverable,
        }
    }
}
