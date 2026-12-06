//! An event read from a row of [`crate::query_sql::EVENT_COLUMNS`]. Go:
//! `scanEvent` and `scanStored` (`postgresstore/event_scan.go`) at commit
//! d9c89c7, with the payload kept as its stored JSON: a store holds the
//! JSON and decodes nothing (`PLAN.md` section 4).

use std::error::Error as StdError;

use gotoes::{ErasureConfig, Event, EventKey, EventMetadata, Origin, Seq};
use serde_json::value::RawValue;
use time::OffsetDateTime;
use tokio_postgres::Row;
use tokio_postgres::types::{FromSql, Type};

use crate::append::JsonbText;

#[cfg(test)]
mod tests;

/// A `timestamptz` value read in the binary format: microseconds since
/// 2000-01-01 00:00:00 UTC. `infinity` and `-infinity`, which no time
/// holds, are refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PgTimestamp(pub(crate) OffsetDateTime);

/// Seconds from 1970-01-01 to 2000-01-01, `PostgreSQL`'s epoch.
const POSTGRES_EPOCH_UNIX_SECONDS: i128 = 946_684_800;

impl PgTimestamp {
    /// The time `microseconds` after `PostgreSQL`'s epoch, in UTC; `None`
    /// past the years a time holds, where `infinity` (`i64::MAX`) and
    /// `-infinity` (`i64::MIN`) are.
    pub(crate) fn from_microseconds(microseconds: i64) -> Option<Self> {
        let nanoseconds =
            (POSTGRES_EPOCH_UNIX_SECONDS * 1_000_000 + i128::from(microseconds)) * 1_000;
        OffsetDateTime::from_unix_timestamp_nanos(nanoseconds)
            .ok()
            .map(Self)
    }
}

impl<'a> FromSql<'a> for PgTimestamp {
    fn from_sql(_: &Type, raw: &'a [u8]) -> Result<Self, Box<dyn StdError + Sync + Send>> {
        let microseconds = i64::from_sql(&Type::INT8, raw)?;
        Self::from_microseconds(microseconds)
            .ok_or_else(|| format!("timestamp {microseconds} µs from 2000 is not a time").into())
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::TIMESTAMPTZ
    }
}

/// The event in `row`, whose columns are `EVENT_COLUMNS` in order:
/// `created` and the expiry in UTC, the payload the stored JSON text, an
/// empty agent as none. A sequence below 1, which an identity column that
/// starts at 1 never holds, does not scan.
pub(crate) fn event_of_row(row: &Row) -> Result<Event, Box<dyn StdError + Sync + Send>> {
    let seq = Seq::try_from(row.try_get::<_, i64>(0)?)?;
    let key = EventKey {
        id: row.try_get(1)?,
        owner: row.try_get(2)?,
        aggregate_type: row.try_get(5)?,
        aggregate_id: row.try_get(6)?,
        namespace: row.try_get(7)?,
    };
    let created = row.try_get::<_, PgTimestamp>(3)?.0;
    let origin =
        Origin::new(row.try_get::<_, String>(10)?).with_agent(row.try_get::<_, String>(11)?);
    let mut metadata =
        EventMetadata::new(seq, key, created, row.try_get::<_, String>(4)?).with_origin(origin);
    if let Some(expires_at) = row.try_get::<_, Option<PgTimestamp>>(9)? {
        metadata = metadata.with_erasure(ErasureConfig::at(expires_at.0));
    }
    let data = String::from_utf8(row.try_get::<_, JsonbText>(8)?.0)?;
    Ok(Event {
        metadata,
        data: RawValue::from_string(data)?,
    })
}
