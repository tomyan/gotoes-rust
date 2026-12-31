//! An event as a row of the events table: each field of its metadata in a
//! column of its own, so that it reads back exactly as it was appended
//! (`TIDY.md`, "2026-12-30, slice SQ1", items 9 and 10). An empty agent is
//! the text `''` and no agent is `NULL`; an erasure without a time is
//! `erasure` 1 with no expiry; a time is its seconds since 1970-01-01
//! 00:00 UTC, the nanoseconds of the second and its offset from UTC in
//! seconds, so that every time `OffsetDateTime` holds is stored, whatever
//! its year or offset, and an expiry is compared in SQL by its instant.

use gotoes::{ErasureConfig, Event, EventKey, EventMetadata, Origin, Seq};
use serde_json::value::RawValue;
use time::{OffsetDateTime, UtcOffset};

use super::storage;
use crate::Error;
use crate::common::database::{Columns, Row, Value};

/// The columns a read selects, in the order [`read`] takes them.
pub(crate) const COLUMNS: &str = "seq, owner, namespace, aggregate_type, aggregate_id, id, \
     schema_type, created_seconds, created_nanos, created_offset, erasure, expires_seconds, \
     expires_nanos, expires_offset, actor, agent, data";

/// A time as it is stored: seconds since 1970-01-01 00:00 UTC, the
/// nanoseconds of the second, and the offset from UTC in seconds.
pub(super) type Time = (i64, i64, i64);

/// The columns of a row as `SQLite` gives them, before they are checked.
pub(super) struct Stored {
    seq: i64,
    key: EventKey,
    schema_type: String,
    created: Time,
    erasure: bool,
    expires: (Option<i64>, Option<i64>, Option<i64>),
    origin: Origin,
    data: String,
}

/// The values `event` is written with, in the order of the insert's
/// parameters.
pub(super) fn written(event: &Event) -> Vec<Value> {
    let metadata = &event.metadata;
    let expiry = metadata
        .erasure
        .as_ref()
        .and_then(|erasure| erasure.expires_at)
        .map(time);
    let (created_seconds, created_nanos, created_offset) = time(metadata.created);
    vec![
        Value::Integer(metadata.seq.get()),
        text(&metadata.owner),
        text(&metadata.namespace),
        text(&metadata.aggregate_type),
        text(&metadata.aggregate_id),
        text(&metadata.id),
        text(&metadata.schema_type),
        Value::Integer(created_seconds),
        Value::Integer(created_nanos),
        Value::Integer(created_offset),
        Value::Integer(i64::from(metadata.erasure.is_some())),
        expiry.map_or(Value::Null, |(seconds, _, _)| Value::Integer(seconds)),
        expiry.map_or(Value::Null, |(_, nanos, _)| Value::Integer(nanos)),
        expiry.map_or(Value::Null, |(_, _, offset)| Value::Integer(offset)),
        text(&metadata.origin.actor),
        metadata.origin.agent.as_deref().map_or(Value::Null, text),
        text(event.data.get()),
    ]
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

/// `at` as it is stored. Every value fits: the seconds of the years
/// `OffsetDateTime` holds are within ±2^39, a nanosecond is below 10^9, and
/// an offset within ±26 hours.
pub(crate) fn time(at: OffsetDateTime) -> Time {
    (
        at.unix_timestamp(),
        i64::from(at.nanosecond()),
        i64::from(at.offset().whole_seconds()),
    )
}

/// The columns of `row`, selected as [`COLUMNS`] lists them. A column of
/// another type than the store writes fails here.
pub(super) fn read(row: Row) -> Result<Stored, Error> {
    let mut row = Columns::new(row);
    Ok(Stored {
        seq: row.integer()?,
        key: EventKey {
            owner: row.text()?,
            namespace: row.text()?,
            aggregate_type: row.text()?,
            aggregate_id: row.text()?,
            id: row.text()?,
        },
        schema_type: row.text()?,
        created: (row.integer()?, row.integer()?, row.integer()?),
        erasure: row.boolean()?,
        expires: (
            row.optional_integer()?,
            row.optional_integer()?,
            row.optional_integer()?,
        ),
        origin: Origin {
            actor: row.text()?,
            agent: row.optional_text()?,
        },
        data: row.text()?,
    })
}

/// The event `stored` holds: [`Error::Storage`] when a sequence, time or
/// offset is out of range, an expiry is stored in part or without an
/// erasure, or the data is not JSON.
pub(super) fn decode(stored: Stored) -> Result<Event, Error> {
    let seq = Seq::try_from(stored.seq).map_err(storage)?;
    let created = at(stored.created)?;
    let mut metadata =
        EventMetadata::new(seq, stored.key, created, stored.schema_type).with_origin(stored.origin);
    if stored.erasure {
        metadata = metadata.with_erasure(erasure(stored.expires)?);
    } else if stored.expires != (None, None, None) {
        return Err(storage("an expiry stored without an erasure"));
    }
    let data = RawValue::from_string(stored.data).map_err(storage)?;
    Ok(Event { metadata, data })
}

/// The erasure of an expiry stored as `expires`: all three columns, or
/// none for an erasure without a time.
fn erasure(expires: (Option<i64>, Option<i64>, Option<i64>)) -> Result<ErasureConfig, Error> {
    match expires {
        (None, None, None) => Ok(ErasureConfig::default()),
        (Some(seconds), Some(nanos), Some(offset)) => {
            Ok(ErasureConfig::at(at((seconds, nanos, offset))?))
        }
        _ => Err(storage("an expiry stored in part")),
    }
}

/// The time stored as `stored`: its date and time of day in its offset
/// are those of the instant moved by the offset, so a time whose instant
/// is outside the range `OffsetDateTime` holds in UTC is read back too.
pub(super) fn at(stored: Time) -> Result<OffsetDateTime, Error> {
    let (seconds, nanos, offset) = stored;
    let out_of_range = || {
        storage(format!(
            "the time {seconds}.{nanos} at {offset} is out of range"
        ))
    };
    let offset = i32::try_from(offset)
        .ok()
        .and_then(|offset| UtcOffset::from_whole_seconds(offset).ok())
        .ok_or_else(out_of_range)?;
    let local = seconds
        .checked_add(i64::from(offset.whole_seconds()))
        .and_then(|local| OffsetDateTime::from_unix_timestamp(local).ok())
        .and_then(|local| local.replace_nanosecond(u32::try_from(nanos).ok()?).ok())
        .ok_or_else(out_of_range)?;
    Ok(time::PrimitiveDateTime::new(local.date(), local.time()).assume_offset(offset))
}
