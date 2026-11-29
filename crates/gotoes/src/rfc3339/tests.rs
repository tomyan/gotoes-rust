//! Tests for time decoding against `golden/times.json`: each string, whether
//! Go's decoder accepts it, and what Go encodes the decoded time to.

use serde::Deserialize;
use time::format_description::well_known::Rfc3339;

use super::parse;
use crate::EventMetadata;

const GOLDEN: &str = include_str!("../../../../golden/times.json");

#[derive(Deserialize)]
struct TimeCase {
    input: String,
    accepted: bool,
    #[serde(default)]
    encoded: String,
}

/// Strings Go's decoder accepts that are not RFC 3339, and that this port
/// refuses (`MAPPING.md`, "Times"): a comma before the fraction, a one-digit
/// hour, an offset of 60 minutes, and an offset of 24 hours, which Go
/// decodes and then cannot encode.
const REFUSED_THOUGH_GO_ACCEPTS: [&str; 5] = [
    "2026-11-29T10:15:30,5Z",
    "2026-11-29T10:15:30+01:60",
    "2026-11-29T1:15:30Z",
    "2026-11-29T10:15:30+24:00",
    "2026-11-29T10:15:30-24:00",
];

fn cases() -> Vec<TimeCase> {
    let cases: Vec<TimeCase> = serde_json::from_str(GOLDEN).expect("golden/times.json decodes");
    assert_eq!(
        cases.len(),
        45,
        "the number of cases golden/gen/main.go writes"
    );
    cases
}

#[test]
fn given_each_time_go_was_given_when_parsed_then_it_is_accepted_or_refused_as_go_does() {
    for case in cases() {
        let expected = case.accepted && !REFUSED_THOUGH_GO_ACCEPTS.contains(&case.input.as_str());
        assert_eq!(
            parse(&case.input).is_some(),
            expected,
            "input {:?}",
            case.input
        );
    }
}

#[test]
fn given_each_time_go_accepts_when_parsed_and_encoded_then_the_text_is_what_go_encodes() {
    for case in cases() {
        let Some(time) = parse(&case.input) else {
            continue;
        };
        let encoded = time.format(&Rfc3339).expect("a parsed time encodes");
        assert_eq!(encoded, case.encoded, "input {:?}", case.input);
    }
}

#[test]
fn given_the_recorded_differences_then_go_accepts_each_and_the_table_holds_each() {
    let cases = cases();
    for input in REFUSED_THOUGH_GO_ACCEPTS {
        let case = cases.iter().find(|case| case.input == input);
        assert!(
            case.is_some_and(|case| case.accepted),
            "{input:?} must be a case Go accepts"
        );
    }
}

#[test]
fn given_a_fraction_of_more_than_nine_digits_when_parsed_then_the_rest_is_dropped() {
    let time = parse("2026-11-29T10:15:30.1234567899Z").expect("a long fraction is accepted");
    assert_eq!(time.nanosecond(), 123_456_789);
}

/// Metadata JSON whose `created` is the given JSON value.
fn metadata_created(created: &str) -> String {
    format!(
        r#"{{"seq":1,"id":"e","owner":"o","created":{created},"schema_type":"s","aggregate_type":"a","aggregate_id":"i","namespace":"n","origin":{{"actor":""}}}}"#
    )
}

#[test]
fn given_a_string_that_is_not_a_time_when_decoded_then_the_error_quotes_it() {
    let json = metadata_created(r#""2026-11-29 10:15""#);
    let error = serde_json::from_str::<EventMetadata>(&json).expect_err("it is refused");
    let text = error.to_string();
    assert!(
        text.contains(r#""2026-11-29 10:15" is not an RFC 3339 time"#),
        "got: {text}"
    );
}

#[test]
fn given_a_number_for_a_time_when_decoded_then_it_is_refused() {
    for number in ["1795947330", "0", "1795947330.5"] {
        let result = serde_json::from_str::<EventMetadata>(&metadata_created(number));
        assert!(
            result.is_err(),
            "the number {number} must be refused as a time"
        );
    }
    let valid = metadata_created(r#""2026-11-29T10:15:30Z""#);
    assert!(
        serde_json::from_str::<EventMetadata>(&valid).is_ok(),
        "the helper's JSON decodes"
    );
}
