//! Reads `golden/postgres_reader_error.json`, which
//! `golden/gen/postgres_reader_error_gen_test.go.txt` writes from the Go
//! code, and builds the Rust values its cases name. It holds no test of
//! its own; the table tests use it.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use gotoes::Seq;
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use tokio_postgres::error::SqlState;

use crate::reader_problem::Timestamp;
use crate::table_name::tests::table_name;
use crate::{
    ErasureOverdue, ErasureReport, Next, ReaderFailure, ReaderFailureCause, ReaderStep, TableName,
};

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

/// The wall time the tests' monotonic clock starts at: every time the
/// tests give is after it.
const CLOCK_START: OffsetDateTime = time::macros::datetime!(2000-01-01 00:00:00 UTC);

/// The monotonic reading at [`CLOCK_START`].
static CLOCK_START_INSTANT: LazyLock<Instant> = LazyLock::new(Instant::now);

/// The monotonic reading the tests pair with `wall`: as far after one
/// fixed reading as `wall` is after [`CLOCK_START`], so that two readings
/// are as far apart as their wall times, as on a clock nobody set.
pub(crate) fn instant_of(wall: OffsetDateTime) -> Instant {
    let since_start = Duration::try_from(wall - CLOCK_START).expect("the time is after 2000");
    *CLOCK_START_INSTANT + since_start
}

/// `wall` with its monotonic reading from [`instant_of`].
pub(crate) fn timestamp(wall: OffsetDateTime) -> Timestamp {
    Timestamp {
        wall,
        monotonic: instant_of(wall),
    }
}

/// A watermark as Go writes it: 0 is `None`. Below 0 has no Rust form.
pub(crate) fn watermark(go: i64) -> Option<Seq> {
    (go != 0).then(|| Seq::try_from(go).expect("a watermark of 0 or more"))
}

/// The steps with no data, and the erase step with `report`, in Go's
/// order.
pub(crate) fn steps(report: ErasureReport) -> [ReaderStep; 4] {
    [
        ReaderStep::Read,
        ReaderStep::Fill,
        ReaderStep::Checkpoint,
        ReaderStep::Erase(report),
    ]
}

/// A report of a run that found no row due, the first of its problem.
pub(crate) const NOT_DUE: ErasureReport = ErasureReport {
    overdue: ErasureOverdue::NotDue,
    previous: None,
};

/// The step Go writes as `name`; the erase step carries `report`.
pub(crate) fn step_with(name: &str, report: ErasureReport) -> ReaderStep {
    let mut matching = steps(report)
        .into_iter()
        .filter(|step| step.as_str() == name);
    let found = matching.next();
    assert!(matching.next().is_none(), "two steps are named {name:?}");
    found.unwrap_or_else(|| panic!("no step is named {name:?}"))
}

/// The erasure report Go's three fields stand for: `unknown` for an
/// overdue age that could not be measured, zero for none due; a previous
/// age of zero is taken as no previous run, which the default log writes
/// as Go writes zero.
pub(crate) fn report(overdue_ns: i64, previous_ns: i64, unknown: bool) -> ErasureReport {
    let measured = |age_ns: i64| {
        if age_ns == 0 {
            ErasureOverdue::NotDue
        } else {
            ErasureOverdue::By(nanoseconds(age_ns))
        }
    };
    ErasureReport {
        overdue: if unknown {
            ErasureOverdue::Unknown
        } else {
            measured(overdue_ns)
        },
        previous: (previous_ns != 0).then(|| measured(previous_ns)),
    }
}

/// What Go's `RetryIn` and `Unrecoverable` stand for.
pub(crate) fn next(retry_in_ns: i64, unrecoverable: bool) -> Next {
    if unrecoverable {
        Next::Stopped
    } else {
        Next::RetryIn(nanoseconds(retry_in_ns))
    }
}

/// A cause with the text Go's error has and no PostgreSQL error in it, as
/// the generator's `errors.New` values have none.
pub(crate) fn cause(text: &str) -> ReaderFailureCause {
    ReaderFailureCause::new(text.to_owned(), std::io::Error::other(text.to_owned()))
}

/// Every field of a reader error, with the cause as its text and SQLSTATE,
/// so that two can be compared: the cause holds error values, which cannot
/// be compared.
pub(crate) type Fields = (
    TableName,
    String,
    Option<SqlState>,
    Option<Seq>,
    OffsetDateTime,
    OffsetDateTime,
    Duration,
    NonZeroU32,
    ReaderStep,
    Next,
);

pub(crate) fn fields(reader_error: &ReaderFailure) -> Fields {
    let ReaderFailure {
        table,
        cause,
        watermark,
        since,
        at,
        attempt,
        step,
        next,
        ..
    } = reader_error;
    (
        table.clone(),
        cause.to_string(),
        cause.sqlstate().cloned(),
        *watermark,
        *since,
        *at,
        reader_error.age(),
        *attempt,
        *step,
        *next,
    )
}

impl GoReaderError {
    pub(crate) fn to_rust(&self) -> ReaderFailure {
        self.to_rust_with_watermark(watermark(self.watermark))
    }

    /// The value with `watermark` in place of Go's, for a Go watermark
    /// below 0, which has no Rust form.
    pub(crate) fn to_rust_with_watermark(&self, watermark: Option<Seq>) -> ReaderFailure {
        let report = report(
            self.erasure_overdue_ns,
            self.erasure_overdue_previous_ns,
            self.erasure_overdue_unknown,
        );
        ReaderFailure {
            table: table_name(&self.table),
            cause: cause(&self.err),
            watermark,
            since: moment(&self.since),
            at: moment(&self.at),
            attempt: NonZeroU32::new(self.attempt).expect("Go counts attempts from 1"),
            step: step_with(&self.step, report),
            next: next(self.retry_in_ns, self.unrecoverable),
            since_instant: instant_of(moment(&self.since)),
            at_instant: instant_of(moment(&self.at)),
        }
    }
}
