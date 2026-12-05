//! The values bound to the statement's parameters, and lib/pq's text for a
//! time.

use time::macros::datetime;
use time::{OffsetDateTime, PrimitiveDateTime};

use super::quote_event;
use crate::append::parameters::{parameter_values, pq_timestamp};
use crate::append::prepared::prepare_batch;
use crate::append_statement_sql::{AppendColumn, AppendParameter, append_statement_text};
use crate::table_name::tests::table_name;

// No Go test: lib/pq's FormatTimestamp (encode.go, v1.10.9), run on each
// time by `golden/gen/pq_format_timestamp.go.txt`, wrote each text. The
// store sends only UTC times, as Go does; the other offsets, the years
// before 1 and the leap day of a year before 1 are lib/pq's rules as
// written, its sign of an offset under a minute and its 29 February moved
// to 1 March included.
#[test]
fn given_utc_times_then_each_is_written_as_lib_pq_writes_it() {
    let cases = [
        (datetime!(2026-12-02 10:11:12 UTC), "2026-12-02 10:11:12Z"),
        (
            datetime!(2026-12-02 10:11:12.123456789 UTC),
            "2026-12-02 10:11:12.123456789Z",
        ),
        (
            datetime!(2026-12-02 10:11:12.12 UTC),
            "2026-12-02 10:11:12.12Z",
        ),
        (
            datetime!(2026-12-02 10:11:12.000000001 UTC),
            "2026-12-02 10:11:12.000000001Z",
        ),
        (datetime!(0001-01-01 00:00:00 UTC), "0001-01-01 00:00:00Z"),
        (
            datetime!(9999-12-31 23:59:59.999999999 UTC),
            "9999-12-31 23:59:59.999999999Z",
        ),
        (
            datetime!(0000-03-04 05:06:07 UTC),
            "0001-03-04 05:06:07Z BC",
        ),
        (
            datetime!(0000-02-29 05:06:07 UTC),
            "0001-03-01 05:06:07Z BC",
        ),
        (
            datetime!(-0004-02-29 00:00:00.0000005 UTC),
            "0005-03-01 00:00:00.0000005Z BC",
        ),
        (
            datetime!(-9999-01-01 00:00:00 UTC),
            "10000-01-01 00:00:00Z BC",
        ),
    ];
    for (time, text) in cases {
        assert_eq!(pq_timestamp(time), text, "{time}");
    }
}

// No Go test: from the same program. Only 29 February of a year before 1
// moves; the 29th of another month and another day of February do not.
#[test]
fn given_other_days_of_a_year_before_1_then_each_is_written_as_lib_pq_writes_it() {
    let cases = [
        (
            datetime!(0000-03-29 05:06:07 UTC),
            "0001-03-29 05:06:07Z BC",
        ),
        (
            datetime!(0000-02-28 05:06:07 UTC),
            "0001-02-28 05:06:07Z BC",
        ),
    ];
    for (time, text) in cases {
        assert_eq!(pq_timestamp(time), text, "{time}");
    }
}

/// `date`'s wall-clock time at an offset of `seconds` east of UTC.
fn at(date: OffsetDateTime, seconds: i32) -> OffsetDateTime {
    let offset = time::UtcOffset::from_whole_seconds(seconds).expect("an offset");
    PrimitiveDateTime::new(date.date(), date.time()).assume_offset(offset)
}

// No Go test: the offsets of the cases above, from the same program.
#[test]
fn given_times_at_other_offsets_then_each_is_written_as_lib_pq_writes_it() {
    let cases = [
        (
            at(datetime!(2026-12-02 10:11:12 UTC), 3600),
            "2026-12-02 10:11:12+01:00",
        ),
        (
            at(datetime!(2026-12-02 10:11:12 UTC), -(5 * 3600 + 30 * 60)),
            "2026-12-02 10:11:12-05:30",
        ),
        (
            at(datetime!(2026-12-02 10:11:12 UTC), 3600 + 5),
            "2026-12-02 10:11:12+01:00:05",
        ),
        (
            at(datetime!(2026-12-02 10:11:12 UTC), -(3600 + 5)),
            "2026-12-02 10:11:12-01:00:05",
        ),
        (
            at(datetime!(2026-12-02 10:11:12 UTC), -30),
            "2026-12-02 10:11:12+00:00:30",
        ),
        (
            at(datetime!(2026-12-02 10:11:12 UTC), 30),
            "2026-12-02 10:11:12+00:00:30",
        ),
        (
            at(datetime!(2026-12-02 10:11:12 UTC), 25 * 3600 + 59 * 60 + 59),
            "2026-12-02 10:11:12+25:59:59",
        ),
        (
            at(datetime!(2026-12-01 09:11:12 UTC), -25 * 3600),
            "2026-12-01 09:11:12-25:00",
        ),
    ];
    for (time, text) in cases {
        assert_eq!(pq_timestamp(time), text, "{time}");
    }
}

// No Go test: Go's builder collects the values in the order of the
// placeholders it writes, and slice P3 checked that order against Go's.
// Each value here is the one the description of its parameter names, for
// a batch whose events differ in every column and have markers.
#[test]
fn given_a_batch_then_each_value_is_the_one_its_parameter_describes() {
    // Given
    let mut first = quote_event("quote-1", r#"{"price":"12.50"}"#, &[]);
    first.erasure_expires_at = Some(datetime!(2030-01-02 03:04:05 UTC));
    first.origin.actor = "user:1".to_owned();
    first.origin.agent = Some("device:1".to_owned());
    let mut second = quote_event(
        "quote-2",
        r#"{"accepted":1111111111111111,"of":"2222222222222222"}"#,
        &[(1_111_111_111_111_111, 0), (2_222_222_222_222_222, 0)],
    );
    second.key.owner = "shipper-2".to_owned();
    second.key.namespace = "quotes-2".to_owned();
    second.key.aggregate_type = "quote-2".to_owned();
    second.key.aggregate_id = "carrier-2".to_owned();
    second.schema_type = "quote_accepted_v1".to_owned();
    second.origin.actor = "user:2".to_owned();
    let events = [first, second];
    let batch = prepare_batch(&events).expect("prepare");
    let created = datetime!(2026-12-02 10:11:12.5 +01:00);

    // When
    let values = parameter_values(&batch, created);

    // Then
    let text = append_statement_text(&table_name("quotes"), "seq", &[vec![], vec![0, 0]]);
    assert_eq!(values.len(), text.parameters.len());
    for (value, parameter) in values.iter().zip(&text.parameters) {
        let expected = match *parameter {
            AppendParameter::Created => Some("2026-12-02 10:11:12.5+01:00".to_owned()),
            AppendParameter::Marker { event, marker } => {
                Some(events[event].markers[marker].marker.to_string())
            }
            AppendParameter::Column { column, event } => column_value(&events[event], column),
        };
        assert_eq!(value, &expected, "{parameter:?}");
    }
    assert_eq!(values[18], None, "the second event's expiry is NULL");
    assert_eq!(
        values[20],
        Some(String::new()),
        "the second event's agent is empty"
    );
}

fn column_value(event: &crate::append::PreparedEvent, column: AppendColumn) -> Option<String> {
    let key = &event.key;
    match column {
        AppendColumn::Id => Some(key.id.clone()),
        AppendColumn::Owner => Some(key.owner.clone()),
        AppendColumn::SchemaType => Some(event.schema_type.clone()),
        AppendColumn::AggregateType => Some(key.aggregate_type.clone()),
        AppendColumn::AggregateId => Some(key.aggregate_id.clone()),
        AppendColumn::Namespace => Some(key.namespace.clone()),
        AppendColumn::Data => Some(event.data.clone()),
        AppendColumn::ErasureExpiresAt => event.erasure_expires_at.map(pq_timestamp),
        AppendColumn::OriginActor => Some(event.origin.actor.clone()),
        AppendColumn::OriginAgent => Some(event.origin.agent.clone().unwrap_or_default()),
    }
}
