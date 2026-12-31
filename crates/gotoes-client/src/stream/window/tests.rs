//! The window of a `latest_n` query, read and checked. New in slice Q2:
//! Go has no window (`GO-FINDINGS.md` 31).

use std::num::NonZeroU32;

use serde_json::value::RawValue;

use super::read_window;
use crate::stream::fields::integer;

fn raw(text: &str) -> Box<RawValue> {
    RawValue::from_string(text.to_owned()).expect("JSON")
}

fn n(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("not zero")
}

#[test]
fn given_json_numbers_then_only_section_2_integers_are_read() {
    assert_eq!(integer(&raw("7")), Some(7));
    assert_eq!(integer(&raw("0")), Some(0));
    for text in ["7.0", "1e0", "-1", "-0", "\"7\"", "null"] {
        assert_eq!(integer(&raw(text)), None, "{text}");
    }
}

#[test]
fn given_a_limit_and_latest_n_then_the_count_is_checked_against_the_smaller() {
    let three = raw(
        r#"{"count":3,"first":{"seq":1,"created":"2026-11-29T10:15:30Z"},"last":{"seq":3,"created":"2026-11-29T10:15:30Z"}}"#,
    );
    assert!(read_window(&three, n(3), None).is_ok());
    assert!(read_window(&three, n(3), Some(n(3))).is_ok());
    assert!(read_window(&three, n(2), Some(n(5))).is_err());
    assert!(read_window(&three, n(5), Some(n(2))).is_err());
}
