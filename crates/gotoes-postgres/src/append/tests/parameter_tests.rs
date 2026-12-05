//! The values bound to the statement's parameters, and lib/pq's text for a
//! time.

use time::macros::datetime;
use time::{OffsetDateTime, PrimitiveDateTime};

use super::quote_event;
use crate::append::parameters::{parameter_values, pq_timestamp};
use crate::append::prepared::prepare_batch;
use crate::append_statement_sql::append_statement_text;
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
    let text = append_statement_text(&table_name("quotes"), "seq", &[vec![], vec![0, 0]]);
    let values = parameter_values(&text.parameters, &batch, created);

    // Then
    let expected: Vec<Option<String>> = BATCH_VALUES
        .into_iter()
        .map(|value| value.map(str::to_owned))
        .collect();
    assert_eq!(values, expected);
}

/// The values of the batch of
/// `given_a_batch_then_each_value_is_the_one_its_parameter_describes`, in
/// the order of the statement's parameters: the creation time, the first
/// event's ten columns, the second's ten and its two markers.
const BATCH_VALUES: [Option<&str>; 23] = [
    Some("2026-12-02 10:11:12.5+01:00"),
    Some("quote-1"),
    Some("shipper-1"),
    Some("quote_requested_v1"),
    Some("quote"),
    Some("quote-1"),
    Some("quotes"),
    Some(r#"{"price":"12.50"}"#),
    Some("2030-01-02 03:04:05Z"),
    Some("user:1"),
    Some("device:1"),
    Some("quote-2"),
    Some("shipper-2"),
    Some("quote_accepted_v1"),
    Some("quote-2"),
    Some("carrier-2"),
    Some("quotes-2"),
    Some(r#"{"accepted":1111111111111111,"of":"2222222222222222"}"#),
    None,
    Some("user:2"),
    Some(""),
    Some("1111111111111111"),
    Some("2222222222222222"),
];
