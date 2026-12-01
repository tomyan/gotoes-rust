//! Tests for the times of the store's own rows: the text Go writes for a
//! time, from `golden/postgres_records.json`, and the strings Go's
//! `time.Time` decoder accepts, from `golden/times.json`.

use serde::Deserialize;
use time::macros::datetime;

use super::{YearOutOfRange, format_utc, parse_rfc3339};
use crate::golden_tests::golden;

const TIMES: &str = include_str!("../../../../golden/times.json");

#[derive(Deserialize)]
struct TimeCase {
    input: String,
    accepted: bool,
}

/// The strings of `golden/times.json` that Go accepts and this port refuses,
/// as the `gotoes` crate does (`MAPPING.md`, "times in JSON: decoding").
const REFUSED_THOUGH_GO_ACCEPTS: [&str; 5] = [
    "2026-11-29T10:15:30,5Z",
    "2026-11-29T10:15:30+01:60",
    "2026-11-29T1:15:30Z",
    "2026-11-29T10:15:30+24:00",
    "2026-11-29T10:15:30-24:00",
];

#[test]
fn every_golden_marker_time_is_written_as_go_writes_it() {
    let mut refused = 0;
    for case in golden().gap_markers {
        let written = format_utc(case.now.time());
        if case.error.is_some() {
            assert_eq!(written, Err(YearOutOfRange), "sequence {}", case.seq);
            refused += 1;
        } else {
            assert_eq!(written, Ok(case.created), "sequence {}", case.seq);
        }
    }
    assert_eq!(refused, 12, "cases whose year Go refuses");
}

#[test]
fn the_fraction_has_no_trailing_zeros_and_no_point_when_it_is_zero() {
    let written = |time| format_utc(time).expect("a year Go encodes");
    assert_eq!(
        written(datetime!(2026-11-29 10:15:30 UTC)),
        "2026-11-29T10:15:30Z"
    );
    assert_eq!(
        written(datetime!(2026-11-29 10:15:30.5 UTC)),
        "2026-11-29T10:15:30.5Z"
    );
    assert_eq!(
        written(datetime!(2026-11-29 10:15:30.050 UTC)),
        "2026-11-29T10:15:30.05Z"
    );
    assert_eq!(
        written(datetime!(2026-11-29 10:15:30.000_000_001 UTC)),
        "2026-11-29T10:15:30.000000001Z"
    );
    assert_eq!(
        written(datetime!(0987-06-05 04:03:02 UTC)),
        "0987-06-05T04:03:02Z"
    );
}

#[test]
fn a_time_in_another_zone_is_written_in_utc() {
    assert_eq!(
        format_utc(datetime!(2026-11-29 10:15:30 +05:30)),
        Ok("2026-11-29T04:45:30Z".to_owned())
    );
}

#[test]
fn the_year_is_judged_in_utc() {
    assert_eq!(
        format_utc(datetime!(0000-01-01 00:00:00 UTC)),
        Ok("0000-01-01T00:00:00Z".to_owned())
    );
    assert_eq!(
        format_utc(datetime!(-0001-12-31 23:59:59 UTC)),
        Err(YearOutOfRange)
    );
    assert_eq!(
        format_utc(datetime!(0000-01-01 00:00:00 +00:00:01)),
        Err(YearOutOfRange)
    );
    assert_eq!(
        format_utc(datetime!(-0001-12-31 23:59:59 -00:00:01)),
        Ok("0000-01-01T00:00:00Z".to_owned())
    );
    assert_eq!(
        format_utc(datetime!(9999-12-31 23:59:59 UTC)),
        Ok("9999-12-31T23:59:59Z".to_owned())
    );
    assert_eq!(
        format_utc(datetime!(9999-12-31 23:59:59 -00:00:01)),
        Err(YearOutOfRange)
    );
}

#[test]
fn the_refusal_has_gos_text() {
    assert_eq!(
        YearOutOfRange.to_string(),
        "json: error calling MarshalJSON for type time.Time: Time.MarshalJSON: year outside of range [0,9999]"
    );
}

#[test]
fn every_string_of_the_times_table_is_accepted_or_refused_as_go_does() {
    let cases: Vec<TimeCase> = serde_json::from_str(TIMES).expect("golden/times.json decodes");
    assert_eq!(
        cases.len(),
        48,
        "the number of cases golden/gen/main.go writes"
    );
    for case in cases {
        let accepted = case.accepted && !REFUSED_THOUGH_GO_ACCEPTS.contains(&case.input.as_str());
        assert_eq!(
            parse_rfc3339(&case.input).is_some(),
            accepted,
            "{:?}",
            case.input
        );
    }
}

#[test]
fn a_negative_offset_under_an_hour_keeps_its_sign() {
    let parsed = parse_rfc3339("2026-11-29T10:15:30-00:30").expect("a time");
    assert_eq!(parsed.offset().whole_seconds(), -1800);
}

#[test]
fn a_parsed_time_is_the_instant_and_offset_written() {
    assert_eq!(
        parse_rfc3339("2026-11-29T10:15:30Z"),
        Some(datetime!(2026-11-29 10:15:30 UTC))
    );
    let parsed = parse_rfc3339("2026-11-29T10:15:30.25+05:30").expect("a time");
    assert_eq!(parsed, datetime!(2026-11-29 10:15:30.25 +05:30));
    assert_eq!(parsed.offset().whole_seconds(), 19800);
    let parsed = parse_rfc3339("2026-11-29T10:15:30-08:15").expect("a time");
    assert_eq!(parsed, datetime!(2026-11-29 10:15:30 -08:15));
    assert_eq!(parsed.offset().whole_seconds(), -29700);
    assert_eq!(
        parse_rfc3339("0000-01-01T00:00:00Z"),
        Some(datetime!(0000-01-01 00:00:00 UTC))
    );
    assert_eq!(
        parse_rfc3339("9999-12-31T23:59:59Z"),
        Some(datetime!(9999-12-31 23:59:59 UTC))
    );
}

#[test]
fn fraction_digits_past_the_ninth_are_dropped() {
    assert_eq!(
        parse_rfc3339("2026-11-29T10:15:30.123456789999Z"),
        Some(datetime!(2026-11-29 10:15:30.123_456_789 UTC))
    );
    assert_eq!(
        parse_rfc3339("2026-11-29T10:15:30.000000001Z"),
        Some(datetime!(2026-11-29 10:15:30.000_000_001 UTC))
    );
    assert_eq!(
        parse_rfc3339("2026-11-29T10:15:30.1Z"),
        Some(datetime!(2026-11-29 10:15:30.1 UTC))
    );
    assert_eq!(
        parse_rfc3339("2026-11-29T10:15:30.01Z"),
        Some(datetime!(2026-11-29 10:15:30.01 UTC))
    );
}

#[test]
fn each_field_has_its_range() {
    for accepted in [
        "2026-12-31T23:59:59Z",
        "2026-01-01T00:00:00Z",
        "2024-02-29T00:00:00Z",
        "2026-11-29T10:15:30+23:59",
        "2026-11-29T10:15:30-23:59",
        "2026-11-29T10:15:30+00:00",
    ] {
        assert!(parse_rfc3339(accepted).is_some(), "{accepted}");
    }
    for refused in [
        "2026-13-01T00:00:00Z",
        "2026-00-01T00:00:00Z",
        "2026-01-32T00:00:00Z",
        "2026-01-00T00:00:00Z",
        "2026-02-29T00:00:00Z",
        "2026-11-29T24:00:00Z",
        "2026-11-29T10:60:00Z",
        "2026-11-29T10:15:60Z",
        "2026-11-29T10:15:30+24:00",
        "2026-11-29T10:15:30+00:60",
    ] {
        assert!(parse_rfc3339(refused).is_none(), "{refused}");
    }
}

#[test]
fn each_separator_is_required() {
    for refused in [
        "2026/11-29T10:15:30Z",
        "2026-11/29T10:15:30Z",
        "2026-11-29t10:15:30Z",
        "2026-11-29 10:15:30Z",
        "2026-11-29T10.15:30Z",
        "2026-11-29T10:15.30Z",
        "2026-11-29T10:15:30+05.30",
        "2026-11-29T10:15:30 05:30",
        "2026-11-29T10:15:30z",
        "2026-11-29T10:15:30",
        "2026-11-29T10:15:30.Z",
        "2026-11-29T10:15:30.5",
        "2026-11-29T10:15:30ZZ",
        "2026-11-29T10:15:30+05:3",
        "2026-11-29T10:15:30+05:300",
        "2026-11-29T10:15:3Z",
        "2026-11-29T10:15Z",
        "+026-11-29T10:15:30Z",
        "2026-+1-29T10:15:30Z",
        "2026-11-29T10:15:30++5:30",
        "2026-11-29T10:15:30+05:+3",
        "2026-11-29T10:15:3\u{e9}Z",
        "",
    ] {
        assert!(parse_rfc3339(refused).is_none(), "{refused:?}");
    }
}
