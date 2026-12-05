//! Tests for the health response (`PROTOCOL.md` sections 2 and 9). The
//! reference is the specification.

use gotoes::{Health, HealthCondition, HealthReason, HealthState};

use super::{HealthEntry, HealthResponse};
use crate::support_tests::{refusal, time, with};
use crate::wire_name::WireName;

const DEGRADED: &str = r#"{"state":"degraded","since":"2026-11-29T10:00:00Z","reasons":[{"condition":"hole_open","since":"2026-11-29T09:59:30.5Z","detail":"sequence 12 has been open for 30s"},{"condition":"reader_failing","since":"2026-11-29T09:00:00Z","detail":""}]}"#;
const REASON: &str =
    r#"{"condition":"hole_open","since":"2026-11-29T09:59:30Z","detail":"a sentence"}"#;

fn decode(json: &str) -> HealthResponse {
    serde_json::from_str(json).unwrap_or_else(|error| panic!("{json} does not decode: {error}"))
}

fn with_reason(reason: &str) -> String {
    with(DEGRADED, "reasons", Some(&format!("[{REASON},{reason}]")))
}

#[test]
fn given_a_health_body_when_decoded_then_each_field_has_its_value() {
    let wanted = HealthResponse {
        state: WireName::from(HealthState::Degraded),
        since: time("2026-11-29T10:00:00Z"),
        reasons: vec![
            HealthEntry {
                condition: WireName::from(HealthCondition::HoleOpen),
                since: time("2026-11-29T09:59:30.5Z"),
                detail: "sequence 12 has been open for 30s".to_owned(),
            },
            HealthEntry {
                condition: WireName::from(HealthCondition::ReaderFailing),
                since: time("2026-11-29T09:00:00Z"),
                detail: String::new(),
            },
        ],
    };
    assert_eq!(decode(DEGRADED), wanted);
}

#[test]
fn given_a_health_body_when_encoded_then_the_json_is_the_one_decoded() {
    let encoded = serde_json::to_string(&decode(DEGRADED)).expect("it encodes");
    assert_eq!(encoded, DEGRADED);
}

#[test]
fn given_no_reasons_then_the_list_is_empty_and_is_encoded_as_an_empty_array() {
    let ok = r#"{"state":"ok","since":"2026-11-29T10:00:00Z","reasons":[]}"#;
    for body in [
        ok.to_owned(),
        with(ok, "reasons", None),
        with(ok, "reasons", Some("null")),
    ] {
        let health = decode(&body);
        assert_eq!(health.reasons, []);
        assert_eq!(health.state, WireName::from(HealthState::Ok));
        assert_eq!(serde_json::to_string(&health).expect("it encodes"), ok);
    }
}

#[test]
fn given_a_state_or_condition_go_does_not_define_then_it_is_kept_as_the_text_sent() {
    let body = with(DEGRADED, "state", Some("\"starting\""));
    let state = decode(&body).state;
    assert_eq!(
        (state.known(), state.to_string()),
        (None, "starting".to_owned())
    );
    let reason = with(REASON, "condition", Some("\"disk_full\""));
    let condition = decode(&with_reason(&reason)).reasons.remove(1).condition;
    let wanted = (None, "disk_full".to_owned());
    assert_eq!((condition.known(), condition.to_string()), wanted);
    let encoded = serde_json::to_string(&decode(&body)).expect("it encodes");
    assert!(encoded.starts_with(r#"{"state":"starting","#), "{encoded}");
}

#[test]
fn given_times_with_an_offset_then_they_decode_and_are_encoded_in_utc() {
    let body = with(DEGRADED, "since", Some("\"2026-11-29T11:00:00.25+01:00\""));
    let health = decode(&with(
        &body,
        "reasons",
        Some(&format!(
            "[{}]",
            with(REASON, "since", Some("\"2026-11-29T04:29:30-05:30\""))
        )),
    ));
    assert_eq!(health.since, time("2026-11-29T10:00:00.25Z"));
    assert_eq!(health.reasons[0].since, time("2026-11-29T09:59:30Z"));
    let encoded = serde_json::to_string(&health).expect("it encodes");
    assert_eq!(
        encoded,
        r#"{"state":"degraded","since":"2026-11-29T10:00:00.25Z","reasons":[{"condition":"hole_open","since":"2026-11-29T09:59:30Z","detail":"a sentence"}]}"#
    );
}

#[test]
fn given_a_time_past_year_9999_in_utc_then_encoding_fails() {
    let mut health = decode(DEGRADED);
    health.since = time("9999-12-31T23:59:59-01:00");
    let error = serde_json::to_string(&health).expect_err("the time has no UTC form");
    assert_eq!(
        error.to_string(),
        "the time cannot be written as RFC 3339 in UTC"
    );
}

const SINCE_TIME: &str = "field `since` must be an RFC 3339 time";
const REASON_SINCE_TIME: &str = "field `reasons[1].since` must be an RFC 3339 time";

const TOP_LEVEL_REFUSALS: &[(&str, Option<&str>, &str)] = &[
    ("state", None, "field `state` is required"),
    ("state", Some("null"), "field `state` is required"),
    ("state", Some("5"), "field `state` must be a string"),
    ("state", Some("true"), "field `state` must be a string"),
    ("state", Some("[\"ok\"]"), "field `state` must be a string"),
    ("state", Some("{}"), "field `state` must be a string"),
    ("since", None, "field `since` is required"),
    ("since", Some("null"), "field `since` is required"),
    ("since", Some("\"\""), SINCE_TIME),
    ("since", Some("\"yesterday\""), SINCE_TIME),
    ("since", Some("\"2026-11-29\""), SINCE_TIME),
    ("since", Some("1795947330"), SINCE_TIME),
    ("since", Some("{}"), SINCE_TIME),
    ("since", Some("[]"), SINCE_TIME),
    ("reasons", Some("{}"), "field `reasons` must be an array"),
    (
        "reasons",
        Some("\"none\""),
        "field `reasons` must be an array",
    ),
    ("reasons", Some("0"), "field `reasons` must be an array"),
    ("reasons", Some("false"), "field `reasons` must be an array"),
    (
        "reasons",
        Some("[null]"),
        "field `reasons[0]` must be an object",
    ),
    (
        "reasons",
        Some("[\"hole_open\"]"),
        "field `reasons[0]` must be an object",
    ),
    (
        "reasons",
        Some("[[]]"),
        "field `reasons[0]` must be an object",
    ),
];

#[test]
fn given_a_wrong_top_level_field_then_the_body_is_refused_by_name() {
    for &(name, value, wanted) in TOP_LEVEL_REFUSALS {
        let body = with(DEGRADED, name, value);
        assert_eq!(refusal::<HealthResponse>(&body), wanted, "{body}");
    }
    let spelled = with(&with(DEGRADED, "state", None), "State", Some("\"ok\""));
    assert_eq!(
        refusal::<HealthResponse>(&spelled),
        "field `state` is required"
    );
    assert_eq!(
        refusal::<HealthResponse>("[]"),
        "invalid type: sequence, expected a JSON object"
    );
}

const REASON_REFUSALS: &[(&str, Option<&str>, &str)] = &[
    (
        "condition",
        None,
        "field `reasons[1].condition` is required",
    ),
    (
        "condition",
        Some("null"),
        "field `reasons[1].condition` is required",
    ),
    (
        "condition",
        Some("5"),
        "field `reasons[1].condition` must be a string",
    ),
    (
        "condition",
        Some("[]"),
        "field `reasons[1].condition` must be a string",
    ),
    ("since", None, "field `reasons[1].since` is required"),
    (
        "since",
        Some("null"),
        "field `reasons[1].since` is required",
    ),
    ("since", Some("\"\""), REASON_SINCE_TIME),
    ("since", Some("\"2026-11-29T09:59:30\""), REASON_SINCE_TIME),
    ("since", Some("5"), REASON_SINCE_TIME),
    ("detail", None, "field `reasons[1].detail` is required"),
    (
        "detail",
        Some("null"),
        "field `reasons[1].detail` is required",
    ),
    (
        "detail",
        Some("5"),
        "field `reasons[1].detail` must be a string",
    ),
    (
        "detail",
        Some("{}"),
        "field `reasons[1].detail` must be a string",
    ),
];

#[test]
fn given_a_wrong_field_in_a_reason_then_the_body_is_refused_with_its_position() {
    for &(name, value, wanted) in REASON_REFUSALS {
        let body = with_reason(&with(REASON, name, value));
        assert_eq!(refusal::<HealthResponse>(&body), wanted, "{body}");
    }
}

// Section 2 has a server refuse an undefined field; it does not say a
// client does, so a response's is ignored.
#[test]
fn given_a_field_the_protocol_does_not_define_then_it_is_ignored() {
    let body = with(DEGRADED, "endpoints", Some("[]"));
    assert_eq!(decode(&body), decode(DEGRADED));
    let reason = with(REASON, "threshold_ms", Some("5"));
    assert_eq!(decode(&with_reason(&reason)), decode(&with_reason(REASON)));
}

// Section 9 and decision W12: `state` and `condition` are text the client
// does not check, so an empty one is kept. Section 2: a field written twice
// in a response is read as its last value, in `reasons` too.
#[test]
fn given_empty_text_or_a_field_written_twice_then_the_body_decodes() {
    let body = r#"{"state":"","since":"2026-11-29T10:00:00Z","reasons":[{"condition":"","since":"2026-11-29T10:00:00Z","detail":"a","detail":"b"}],"state":"failed","x":1,"x":2}"#;
    let health: HealthResponse = serde_json::from_str(body).expect("it decodes");
    assert_eq!(health.state, WireName::from(HealthState::Failed));
    assert_eq!(health.reasons[0].condition.known(), None);
    assert_eq!(health.reasons[0].condition.to_string(), "");
    assert_eq!(health.reasons[0].detail, "b");
    let empty = r#"{"state":"","since":"2026-11-29T10:00:00Z"}"#;
    let health: HealthResponse = serde_json::from_str(empty).expect("it decodes");
    assert_eq!(
        (health.state.known(), health.state.to_string()),
        (None, String::new())
    );
}

#[test]
fn given_a_store_s_health_then_the_response_holds_its_state_time_and_reasons() {
    let since = time("2026-12-03T09:30:00Z");
    let began = time("2026-12-03T09:29:00.5+01:00");
    let health = Health::new(
        HealthState::Failed,
        vec![
            HealthReason::new(HealthCondition::ReaderStopped, began, "quotes".to_owned()),
            HealthReason::new(HealthCondition::HoleOpen, since, String::new()),
        ],
        since,
    );
    let response = HealthResponse::from(&health);
    let wanted = HealthResponse {
        state: WireName::from(HealthState::Failed),
        since,
        reasons: vec![
            HealthEntry {
                condition: WireName::from(HealthCondition::ReaderStopped),
                since: began,
                detail: "quotes".to_owned(),
            },
            HealthEntry {
                condition: WireName::from(HealthCondition::HoleOpen),
                since,
                detail: String::new(),
            },
        ],
    };
    assert_eq!(response, wanted);
    let encoded = serde_json::to_string(&response).expect("it encodes");
    assert_eq!(
        encoded,
        r#"{"state":"failed","since":"2026-12-03T09:30:00Z","reasons":[{"condition":"reader_stopped","since":"2026-12-03T08:29:00.5Z","detail":"quotes"},{"condition":"hole_open","since":"2026-12-03T09:30:00Z","detail":""}]}"#
    );
    let ok = Health::new(HealthState::Ok, Vec::new(), since);
    let response = HealthResponse::from(&ok);
    assert_eq!(response.state, WireName::from(HealthState::Ok));
    assert_eq!(response.since, since);
    assert_eq!(response.reasons, []);
}

// The times are copied as they are, offset and all; encoding converts them
// to UTC (`given_a_store_s_health_then_the_response_holds_its_state_time_and_reasons`).
#[test]
fn given_a_store_s_health_with_offsets_then_the_response_keeps_them() {
    let began = time("2026-12-03T09:29:00.5+01:00");
    let since = time("2026-12-03T10:30:00-05:30");
    let reason = HealthReason::new(HealthCondition::HoleOpen, began, String::new());
    let response = HealthResponse::from(&Health::new(HealthState::Degraded, vec![reason], since));
    assert_eq!(response.since.offset(), since.offset());
    assert_eq!(response.reasons[0].since.offset(), began.offset());
}
