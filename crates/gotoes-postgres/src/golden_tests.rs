//! The reference table `golden/postgres_records.json`, shared by the tests
//! of this crate. It holds what the Go package `postgresstore` builds and
//! reads for gap markers and checkpoints, and is written by
//! `golden/gen/postgres_records_gen_test.go.txt`, by hand: its header gives
//! the commands. `scripts/gen-golden` does not write it.

use std::collections::BTreeMap;

use serde::Deserialize;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

const GOLDEN: &str = include_str!("../../../golden/postgres_records.json");

/// The whole table.
#[derive(Deserialize)]
pub(crate) struct Golden {
    pub(crate) constants: BTreeMap<String, String>,
    pub(crate) checkpoint_insert: BTreeMap<String, String>,
    pub(crate) quote_literal: Vec<TextCase>,
    pub(crate) go_quote: Vec<TextCase>,
    pub(crate) json_string: Vec<TextCase>,
    pub(crate) gap_markers: Vec<MarkerCase>,
    pub(crate) checkpoints: Vec<CheckpointCase>,
    pub(crate) checkpoint_loads: Vec<LoadCase>,
    pub(crate) internal_rows: Vec<RowCase>,
}

/// A string and the text Go writes for it.
#[derive(Deserialize)]
pub(crate) struct TextCase {
    pub(crate) input: String,
    pub(crate) output: String,
}

/// A time as calendar fields in its own zone.
#[derive(Clone, Deserialize)]
pub(crate) struct Instant {
    year: i32,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    nanosecond: u32,
    offset_seconds: i32,
}

impl Instant {
    /// The time the fields name.
    pub(crate) fn time(&self) -> OffsetDateTime {
        let month = Month::try_from(self.month).expect("a month");
        let date = Date::from_calendar_date(self.year, month, self.day).expect("a date");
        let time = Time::from_hms_nano(self.hour, self.minute, self.second, self.nanosecond)
            .expect("a time of day");
        let offset = UtcOffset::from_whole_seconds(self.offset_seconds).expect("an offset");
        PrimitiveDateTime::new(date, time).assume_offset(offset)
    }
}

/// A gap marker row and its no-wait fill message, or the error Go returns.
#[derive(Deserialize)]
pub(crate) struct MarkerCase {
    pub(crate) kind: String,
    pub(crate) table: String,
    pub(crate) seq: i64,
    pub(crate) processor: String,
    pub(crate) now: Instant,
    pub(crate) ulid: String,
    #[serde(default)]
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) aggregate_id: String,
    #[serde(default)]
    pub(crate) created: String,
    #[serde(default)]
    pub(crate) data: String,
    #[serde(default)]
    pub(crate) message: String,
    pub(crate) error: Option<String>,
}

/// A checkpoint's id and payload, or the error Go returns for the payload.
#[derive(Deserialize)]
pub(crate) struct CheckpointCase {
    pub(crate) watermark: i64,
    pub(crate) now: Instant,
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) data: String,
    pub(crate) error: Option<String>,
}

/// A stored checkpoint row and what Go's read makes of it.
#[derive(Clone, Deserialize)]
pub(crate) struct LoadCase {
    pub(crate) name: String,
    pub(crate) id: String,
    pub(crate) seq: i64,
    pub(crate) table: String,
    pub(crate) data: String,
    pub(crate) watermark: Option<i64>,
    pub(crate) time: Option<Instant>,
    pub(crate) node_id: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) error_before_cause: Option<String>,
}

/// A row's metadata and whether Go's `isInternalRow` says it is internal.
#[derive(Deserialize)]
pub(crate) struct RowCase {
    pub(crate) owner: String,
    pub(crate) namespace: String,
    pub(crate) aggregate_type: String,
    pub(crate) aggregate_id: String,
    pub(crate) schema_type: String,
    pub(crate) internal: bool,
}

/// Checkpoint payloads Go decodes and this port refuses: their time is one
/// of the four kinds Go accepts outside RFC 3339, which the `gotoes` crate
/// refuses too (`MAPPING.md`, "times in JSON: decoding").
pub(crate) const REFUSED_THOUGH_GO_ACCEPTS: [&str; 4] = [
    "time with a comma before the fraction",
    "time with a one-digit hour",
    "time with an offset of 60 minutes",
    "time with an offset of 24 hours",
];

/// Reads the table, checking that it holds the number of cases the
/// generator writes, so that a truncated file fails every test.
pub(crate) fn golden() -> Golden {
    let golden: Golden = serde_json::from_str(GOLDEN).expect("the golden table decodes");
    let counts = [
        golden.quote_literal.len(),
        golden.go_quote.len(),
        golden.json_string.len(),
        golden.gap_markers.len(),
        golden.checkpoints.len(),
        golden.checkpoint_loads.len(),
        golden.internal_rows.len(),
    ];
    assert_eq!(counts, [41, 41, 41, 110, 38, 142, 2712]);
    golden
}
