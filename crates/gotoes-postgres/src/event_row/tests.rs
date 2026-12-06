//! Tests of reading a `timestamptz` in the binary format.

use time::macros::datetime;
use tokio_postgres::types::{FromSql, Type};

use super::PgTimestamp;

#[test]
fn given_microseconds_from_2000_then_the_time_is_that_long_after_it_in_utc() {
    assert_eq!(
        PgTimestamp::from_microseconds(0).map(|time| time.0),
        Some(datetime!(2000-01-01 00:00:00 UTC))
    );
    assert_eq!(
        PgTimestamp::from_microseconds(-1).map(|time| time.0),
        Some(datetime!(1999-12-31 23:59:59.999999 UTC))
    );
    let raw = 849_778_200_250_000_i64.to_be_bytes();
    let read = PgTimestamp::from_sql(&Type::TIMESTAMPTZ, &raw).expect("a time");
    assert_eq!(read.0, datetime!(2026-12-05 09:30:00.25 UTC));
}

#[test]
fn given_infinity_then_the_value_is_refused() {
    assert_eq!(PgTimestamp::from_microseconds(i64::MAX), None);
    assert_eq!(PgTimestamp::from_microseconds(i64::MIN), None);
    let raw = i64::MAX.to_be_bytes();
    assert!(PgTimestamp::from_sql(&Type::TIMESTAMPTZ, &raw).is_err());
    assert!(PgTimestamp::accepts(&Type::TIMESTAMPTZ));
    assert!(!PgTimestamp::accepts(&Type::TIMESTAMP));
}
