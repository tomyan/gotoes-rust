//! Wire times: which strings are one, and what a time is written as.

use std::time::Duration;

use time::{OffsetDateTime, PrimitiveDateTime, UtcOffset};

use super::{format, parse};

/// 2026-11-29T10:15:30Z, the time of the example in `PROTOCOL.md`, section 2.
fn example_second() -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(1_795_947_330).expect("a time the crate holds")
}

fn offset(hours: i8) -> UtcOffset {
    UtcOffset::from_hms(hours, 0, 0).expect("an offset the crate holds")
}

#[test]
fn given_the_documents_example_when_parsed_then_it_is_that_instant_in_utc() {
    let parsed = parse("2026-11-29T10:15:30.123456789Z").expect("the example is a wire time");
    assert_eq!(parsed, example_second() + Duration::from_nanos(123_456_789));
    assert_eq!(parsed.offset(), UtcOffset::UTC);
}

#[test]
fn given_one_to_nine_fraction_digits_when_parsed_then_each_is_kept() {
    let digits = "123456789";
    for count in 1..=9 {
        let text = format!("2026-11-29T10:15:30.{}Z", &digits[..count]);
        let padded = format!("{:0<9}", &digits[..count]);
        let nanoseconds: u64 = padded.parse().expect("digits");
        assert_eq!(
            parse(&text),
            Some(example_second() + Duration::from_nanos(nanoseconds)),
            "{text}"
        );
    }
    assert_eq!(parse("2026-11-29T10:15:30Z"), Some(example_second()));
}

/// Text that is not a wire time, and why.
const NOT_WIRE_TIMES: &[(&str, &str)] = &[
    ("", "empty"),
    ("2026-11-29", "a date"),
    ("2026-11-29T10:15:30", "no zone"),
    ("2026-11-29T10:15:30+00:00", "a numeric offset of zero"),
    ("2026-11-29T10:15:30-00:00", "a negative offset of zero"),
    ("2026-11-29T11:15:30+01:00", "another offset"),
    (
        "2026-11-29T10:15:30.5+01:00",
        "a fraction and another offset",
    ),
    ("2026-11-29T10:15:30z", "lower-case z"),
    ("2026-11-29t10:15:30Z", "lower-case t"),
    ("2026-11-29 10:15:30Z", "a space for T"),
    ("2026-11-29T10:15:30.Z", "a point and no digit"),
    ("2026-11-29T10:15:30.1234567890Z", "ten fraction digits"),
    ("2026-11-29T10:15:30.12345678901Z", "eleven fraction digits"),
    (
        "2026-11-29T10:15:30.123456789012Z",
        "twelve fraction digits",
    ),
    (
        "2026-11-29T10:15:30.12345678901234567890Z",
        "twenty fraction digits",
    ),
    ("2026-11-29T10:15:30,5Z", "a comma before the fraction"),
    ("2026-11-29T10:15:30.5xZ", "a letter in the fraction"),
    ("2026-11-29T10:15:30.+5Z", "a sign in the fraction"),
    ("2026-11-29T10:15:60Z", "a 60th second"),
    ("2016-12-31T23:59:60Z", "a leap second"),
    ("2026-11-29T10:60:00Z", "a 60th minute"),
    ("2026-11-29T24:00:00Z", "hour 24"),
    ("2026-02-30T00:00:00Z", "a day the month does not have"),
    ("2026-13-01T00:00:00Z", "month 13"),
    ("2026-00-10T00:00:00Z", "month 0"),
    ("2026-11-29T1:15:30Z", "a one-digit hour"),
    ("26-11-29T10:15:30Z", "a two-digit year"),
    ("2026-11-29T10:15:30ZZ", "two zones"),
    ("2026-11-29T10:15:30Z ", "a space after"),
    (" 2026-11-29T10:15:30Z", "a space before"),
    ("2026/11/29T10:15:30Z", "slashes in the date"),
    ("2026-11-29T10.15.30Z", "points in the time of day"),
    ("x026-11-29T10:15:30Z", "a letter in the year"),
    ("2026-11-29T10:15:3xZ", "a letter in the seconds"),
    (
        "2026-11-29T10:15:30é",
        "a character of two bytes for the zone",
    ),
    (
        "2026-11-29T10:15:3é",
        "a character boundary inside the shape",
    ),
];

#[test]
fn given_text_that_is_not_a_wire_time_when_parsed_then_it_is_refused() {
    for &(text, why) in NOT_WIRE_TIMES {
        assert_eq!(parse(text), None, "{why}: {text:?}");
    }
}

#[test]
fn given_a_time_in_utc_when_formatted_then_it_is_as_go_writes_it() {
    let cases = [
        (0, "2026-11-29T10:15:30Z"),
        (500_000_000, "2026-11-29T10:15:30.5Z"),
        (120_000_000, "2026-11-29T10:15:30.12Z"),
        (123_456_789, "2026-11-29T10:15:30.123456789Z"),
        (1, "2026-11-29T10:15:30.000000001Z"),
    ];
    for (nanoseconds, text) in cases {
        let time = example_second() + Duration::from_nanos(nanoseconds);
        assert_eq!(format(time).as_deref(), Some(text));
        assert_eq!(parse(text), Some(time), "what is written is read back");
    }
}

#[test]
fn given_a_time_at_another_offset_when_formatted_then_it_is_the_instant_in_utc() {
    let local = example_second().to_offset(offset(1));
    assert_eq!(local.hour(), 11, "the test's time is 11:15 at +01:00");
    assert_eq!(format(local).as_deref(), Some("2026-11-29T10:15:30Z"));
    let west = example_second().to_offset(offset(-8));
    assert_eq!(format(west).as_deref(), Some("2026-11-29T10:15:30Z"));
}

/// The first second of year 0.
fn year_0() -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(-62_167_219_200).expect("a time the crate holds")
}

#[test]
fn given_the_first_and_last_instants_of_the_years_when_formatted_then_they_are_written() {
    let first = year_0();
    let last = PrimitiveDateTime::MAX.assume_utc();
    assert_eq!(format(first).as_deref(), Some("0000-01-01T00:00:00Z"));
    assert_eq!(parse("0000-01-01T00:00:00Z"), Some(first));
    assert_eq!(
        format(last).as_deref(),
        Some("9999-12-31T23:59:59.999999999Z")
    );
    assert_eq!(parse("9999-12-31T23:59:59.999999999Z"), Some(last));
}

#[test]
fn given_an_instant_whose_utc_year_is_outside_0_to_9999_when_formatted_then_there_is_no_text() {
    let after = PrimitiveDateTime::MAX.assume_offset(offset(-1));
    assert_eq!(format(after), None, "year 10000 in UTC");
    let before = year_0() - Duration::from_nanos(1);
    assert_eq!(before.year(), -1);
    assert_eq!(format(before), None, "the year before year 0");
    let before_at_offset = year_0().to_offset(offset(1)) - Duration::from_secs(1);
    assert_eq!(
        before_at_offset.year(),
        0,
        "in year 0 at +01:00, before it in UTC"
    );
    assert_eq!(format(before_at_offset), None);
    let earliest = PrimitiveDateTime::MIN.assume_offset(offset(1));
    assert_eq!(
        format(earliest),
        None,
        "before every time the crate holds in UTC"
    );
}
