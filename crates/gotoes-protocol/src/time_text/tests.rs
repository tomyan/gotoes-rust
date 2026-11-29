//! Tests for times in JSON (`PROTOCOL.md` section 2): RFC 3339, written in
//! UTC with up to nanosecond precision.

use super::{format, parse};
use crate::support_tests::time;

#[test]
fn given_rfc_3339_text_then_it_parses_to_that_instant() {
    for text in [
        "2026-11-29T10:15:30.123456789Z",
        "2026-11-29T10:15:30Z",
        "2026-11-29T10:15:30.5Z",
        "2026-11-29T11:15:30+01:00",
        "2026-11-29T04:45:30.25-05:30",
        "0000-01-01T00:00:00Z",
        "9999-12-31T23:59:59.999999999Z",
    ] {
        assert_eq!(parse(text), Some(time(text)), "{text}");
    }
}

#[test]
fn given_text_that_is_not_rfc_3339_then_it_does_not_parse() {
    for text in [
        "",
        "2026-11-29",
        "2026-11-29T10:15:30",
        "2026-11-29 10:15:30Z",
        "2026-11-29t10:15:30z",
        "2026-13-29T10:15:30Z",
        "2026-11-29T10:15:60Z",
        "2026-11-29T10:15:30.Z",
        "2026-11-29T10:15:30Z ",
        " 2026-11-29T10:15:30Z",
        "1795947330",
        "\"",
        "2026-11-29T10:15:30Z\",\"expires_at\":\"2026-11-29T10:15:30Z",
    ] {
        assert_eq!(parse(text), None, "{text:?}");
    }
}

#[test]
fn given_a_time_then_it_is_written_in_utc_without_trailing_zeros() {
    for (given, wanted) in [
        (
            "2026-11-29T10:15:30.123456789Z",
            "2026-11-29T10:15:30.123456789Z",
        ),
        ("2026-11-29T10:15:30.120Z", "2026-11-29T10:15:30.12Z"),
        ("2026-11-29T10:15:30.000Z", "2026-11-29T10:15:30Z"),
        ("2026-11-29T11:15:30+01:00", "2026-11-29T10:15:30Z"),
        ("2026-11-29T23:45:30.5-05:30", "2026-11-30T05:15:30.5Z"),
        ("9999-12-31T23:59:59+00:00", "9999-12-31T23:59:59Z"),
    ] {
        assert_eq!(format(time(given)).as_deref(), Some(wanted), "{given}");
    }
}

#[test]
fn given_a_time_past_year_9999_in_utc_then_it_cannot_be_written() {
    assert_eq!(format(time("9999-12-31T23:59:59-01:00")), None);
    assert_eq!(format(time("0000-01-01T00:00:00+01:00")), None);
}
