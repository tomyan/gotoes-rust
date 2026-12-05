//! Tests for the append request and response (`PROTOCOL.md` sections 2 and
//! 4). There is no Go implementation of the protocol: the reference is the
//! specification.

use gotoes::ErasureConfig;
use serde_json::value::RawValue;

use super::AppendRequest;
use crate::support_tests::{refusal, time, with};

/// A request with every field of section 4.
const FULL: &str = r#"{"id":"quote-event-1","owner":"team:demo","namespace":"delivery","aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_received_v1","data":{"carrier":"north","price":12.5},"erasure":{"expires_at":"2027-02-27T00:00:00Z"}}"#;

/// A request with only the required fields.
const LEAST: &str = r#"{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_received_v1","data":{"price":12.5}}"#;

fn decode(json: &str) -> AppendRequest {
    serde_json::from_str(json).unwrap_or_else(|error| panic!("{json} does not decode: {error}"))
}

#[test]
fn given_every_field_when_decoded_then_each_field_has_its_value() {
    let request = decode(FULL);
    assert_eq!(request.id.as_deref(), Some("quote-event-1"));
    assert_eq!(request.owner.as_deref(), Some("team:demo"));
    assert_eq!(request.namespace.as_deref(), Some("delivery"));
    assert_eq!(request.aggregate_type, "quote");
    assert_eq!(request.aggregate_id, "quote-1");
    assert_eq!(request.schema_type, "quote_received_v1");
}

#[test]
fn given_every_field_when_decoded_then_data_and_erasure_have_their_values() {
    let request = decode(FULL);
    assert_eq!(request.data.get(), r#"{"carrier":"north","price":12.5}"#);
    let expires_at = time("2027-02-27T00:00:00Z");
    assert_eq!(request.erasure, Some(ErasureConfig::at(expires_at)));
}

#[test]
fn given_every_field_when_encoded_then_the_json_is_the_one_decoded() {
    let encoded = serde_json::to_string(&decode(FULL)).expect("a request encodes");
    assert_eq!(encoded, FULL);
}

#[test]
fn given_only_the_required_fields_then_the_rest_are_none_and_are_not_encoded() {
    let request = decode(LEAST);
    assert_eq!(request.id, None);
    assert_eq!(request.owner, None);
    assert_eq!(request.namespace, None);
    assert_eq!(request.erasure, None);
    let encoded = serde_json::to_string(&request).expect("a request encodes");
    assert_eq!(encoded, LEAST);
}

#[test]
fn given_a_required_string_then_absent_null_wrong_type_and_empty_are_refused_by_name() {
    for name in ["aggregate_type", "aggregate_id", "schema_type"] {
        let required = format!("field `{name}` is required");
        let string = format!("field `{name}` must be a string");
        let empty = format!("field `{name}` must not be an empty string");
        let rows = [
            (None, &required),
            (Some("null"), &required),
            (Some("5"), &string),
            (Some("true"), &string),
            (Some("[\"quote\"]"), &string),
            (Some("{\"a\":1}"), &string),
            (Some("\"\""), &empty),
        ];
        for (value, wanted) in rows {
            let body = with(FULL, name, value);
            assert_eq!(&refusal::<AppendRequest>(&body), wanted, "{body}");
        }
    }
}

#[test]
fn given_an_optional_string_then_absent_and_null_are_none_and_a_wrong_type_is_refused() {
    let field = |request: &AppendRequest, name: &str| match name {
        "id" => request.id.clone(),
        "owner" => request.owner.clone(),
        _ => request.namespace.clone(),
    };
    for name in ["id", "owner", "namespace"] {
        assert_eq!(field(&decode(&with(FULL, name, None)), name), None);
        assert_eq!(field(&decode(&with(FULL, name, Some("null"))), name), None);
        let kept = decode(&with(FULL, name, Some("\"north\"")));
        assert_eq!(field(&kept, name).as_deref(), Some("north"));
        for wrong in ["5", "false", "[]", "{}"] {
            let body = with(FULL, name, Some(wrong));
            let wanted = format!("field `{name}` must be a string");
            assert_eq!(refusal::<AppendRequest>(&body), wanted, "{body}");
        }
    }
}

// Section 2 and decision W2: an empty string in `id`, `owner` or
// `namespace` means absent, as the Go store treats it. The store reads it
// so; the request keeps it as sent and does not refuse it.
#[test]
fn given_an_empty_string_in_an_optional_field_then_it_is_kept() {
    let request = decode(&with(FULL, "id", Some("\"\"")));
    assert_eq!(request.id.as_deref(), Some(""));
    let request = decode(&with(FULL, "owner", Some("\"\"")));
    assert_eq!(request.owner.as_deref(), Some(""));
    let request = decode(&with(FULL, "namespace", Some("\"\"")));
    assert_eq!(request.namespace.as_deref(), Some(""));
}

/// The refusal of a schema type that could not be written into a stream
/// frame.
const LINE_BREAK: &str = "field `schema_type` must not hold a carriage return or a line feed";

// Section 4 and decision E3: a schema type that contains CR or LF is
// refused with kind `invalid_request`.
#[test]
fn given_a_schema_type_holding_a_carriage_return_or_a_line_feed_then_it_is_refused_by_name() {
    for value in [
        "\r",
        "\n",
        "\r\n",
        "quote\r",
        "quote\n",
        "\nquote_received_v1",
        "quote\rreceived",
        "quote\nreceived",
        "quote_received_v1\r\n",
    ] {
        let json = serde_json::to_string(value).expect("a string encodes");
        let body = with(FULL, "schema_type", Some(&json));
        assert_eq!(refusal::<AppendRequest>(&body), LINE_BREAK, "{body}");
    }
}

#[test]
fn given_other_control_or_separator_characters_in_a_schema_type_then_they_are_kept() {
    for value in [
        "quote\treceived",
        "quote\u{b}received",
        "quote\u{c}received",
        "quote\u{85}received",
        "quote\u{2028}received",
        "quote\u{2029}received",
        "quote\\nreceived",
    ] {
        let json = serde_json::to_string(value).expect("a string encodes");
        let request = decode(&with(FULL, "schema_type", Some(&json)));
        assert_eq!(request.schema_type, value);
    }
}

#[test]
fn given_a_line_feed_in_a_field_other_than_the_schema_type_then_it_is_kept() {
    for name in ["aggregate_type", "aggregate_id", "id", "owner", "namespace"] {
        let request = decode(&with(FULL, name, Some(r#""quote\r\n1""#)));
        let encoded = serde_json::to_string(&request).expect("it encodes");
        assert!(encoded.contains(r#""quote\r\n1""#), "{name}: {encoded}");
    }
}

#[test]
fn given_data_absent_or_null_then_it_is_refused() {
    let absent = with(FULL, "data", None);
    assert_eq!(
        refusal::<AppendRequest>(&absent),
        "field `data` is required"
    );
    let null = with(FULL, "data", Some("null"));
    assert_eq!(
        refusal::<AppendRequest>(&null),
        "field `data` must not be null"
    );
    let spaced =
        r#"{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data" :  null }"#;
    assert_eq!(
        refusal::<AppendRequest>(spaced),
        "field `data` must not be null"
    );
}

#[test]
fn given_data_of_any_other_json_type_then_it_is_kept_as_the_bytes_sent() {
    let values = [
        "0",
        "12.50",
        "1e3",
        "false",
        "\"null\"",
        "\"\"",
        "[]",
        "[null]",
        "{}",
        "{ \"price\" : 12.50,\n \"carrier\":\"north\" }",
        "{\"a\":1,\"a\":2}",
    ];
    for value in values {
        let body = format!(
            r#"{{"aggregate_type":"quote","data":{value},"aggregate_id":"quote-1","schema_type":"s"}}"#
        );
        let request = decode(&body);
        assert_eq!(request.data.get(), value);
        let encoded = serde_json::to_string(&request).expect("a request encodes");
        assert!(encoded.contains(&format!(r#""data":{value}"#)), "{encoded}");
    }
}

const ERASURE_TIME: &str = "field `erasure.expires_at` must be an RFC 3339 time";

const ERASURE_REFUSALS: &[(&str, &str)] = &[
    (
        "\"2027-02-27T00:00:00Z\"",
        "field `erasure` must be an object",
    ),
    ("5", "field `erasure` must be an object"),
    ("true", "field `erasure` must be an object"),
    ("[]", "field `erasure` must be an object"),
    (
        "[{\"expires_at\":null}]",
        "field `erasure` must be an object",
    ),
    (r#"{"expires_at":1803513600}"#, ERASURE_TIME),
    (r#"{"expires_at":{}}"#, ERASURE_TIME),
    (r#"{"expires_at":""}"#, ERASURE_TIME),
    (r#"{"expires_at":"2027-02-27"}"#, ERASURE_TIME),
    (r#"{"expires_at":"2027-02-27 00:00:00Z"}"#, ERASURE_TIME),
    (
        r#"{"expiresAt":"2027-02-27T00:00:00Z"}"#,
        "unknown field `erasure.expiresAt`",
    ),
    (
        r#"{"ExpiresAt":"2027-02-27T00:00:00Z"}"#,
        "unknown field `erasure.ExpiresAt`",
    ),
    (
        r#"{"expires_at":"2027-02-27T00:00:00Z","after":1}"#,
        "unknown field `erasure.after`",
    ),
];

#[test]
fn given_erasure_then_absent_null_and_empty_decode_and_wrong_shapes_are_refused() {
    assert_eq!(decode(&with(FULL, "erasure", None)).erasure, None);
    assert_eq!(decode(&with(FULL, "erasure", Some("null"))).erasure, None);
    let no_time = Some(ErasureConfig::default());
    assert_eq!(decode(&with(FULL, "erasure", Some("{}"))).erasure, no_time);
    let null_time = with(FULL, "erasure", Some(r#"{"expires_at":null}"#));
    assert_eq!(decode(&null_time).erasure, no_time);
    for &(value, wanted) in ERASURE_REFUSALS {
        let body = with(FULL, "erasure", Some(value));
        assert_eq!(refusal::<AppendRequest>(&body), wanted, "{body}");
    }
}

#[test]
fn given_an_erasure_time_with_an_offset_or_a_fraction_then_it_decodes_and_encodes_in_utc() {
    let offset = with(
        FULL,
        "erasure",
        Some(r#"{"expires_at":"2027-02-27T01:30:00.5+01:30"}"#),
    );
    let request = decode(&offset);
    let expires_at = time("2027-02-27T00:00:00.5Z");
    assert_eq!(request.erasure, Some(ErasureConfig::at(expires_at)));
    // Decoding keeps the offset sent, as `gotoes` and Go do; only encoding
    // converts to UTC (`reviews/I7/adversary.md`, survivor m12).
    let decoded_offset = request
        .erasure
        .as_ref()
        .and_then(|erasure| erasure.expires_at)
        .map(time::OffsetDateTime::offset);
    let sent_offset = time::UtcOffset::from_hms(1, 30, 0).expect("an offset");
    assert_eq!(decoded_offset, Some(sent_offset));
    let encoded = serde_json::to_string(&request).expect("a request encodes");
    assert!(
        encoded.ends_with(r#""erasure":{"expires_at":"2027-02-27T00:00:00.5Z"}}"#),
        "{encoded}"
    );
    let no_time = AppendRequest {
        erasure: Some(ErasureConfig::default()),
        ..request
    };
    let encoded = serde_json::to_string(&no_time).expect("a request encodes");
    assert!(encoded.ends_with(r#""erasure":{}}"#), "{encoded}");
}

#[test]
fn given_an_erasure_time_past_year_9999_in_utc_then_encoding_fails() {
    let request = AppendRequest {
        erasure: Some(ErasureConfig::at(time("9999-12-31T23:59:59-01:00"))),
        ..decode(LEAST)
    };
    // Such a time decodes, with its offset; only encoding refuses it
    // (`reviews/I7/adversary.md`, survivor m12).
    let sent = with(
        FULL,
        "erasure",
        Some(r#"{"expires_at":"9999-12-31T23:59:59-01:00"}"#),
    );
    assert_eq!(decode(&sent).erasure, request.erasure);
    let error = serde_json::to_string(&request).expect_err("the time has no UTC form");
    assert_eq!(
        error.to_string(),
        "the time cannot be written as RFC 3339 in UTC"
    );
}

const UNDEFINED_FIELDS: &[(&str, &str)] = &[
    ("origin", r#"{"actor":"user:42"}"#),
    ("origin", "null"),
    ("seq_refs", "[]"),
    ("seq", "7"),
    ("metadata", "{}"),
    ("aggregateType", "\"quote\""),
    ("AggregateType", "\"quote\""),
    ("aggregate-type", "\"quote\""),
    ("aggregateId", "\"quote-1\""),
    ("schemaType", "\"s\""),
    ("SchemaType", "\"s\""),
    ("ID", "\"a\""),
    ("Id", "\"a\""),
    ("Owner", "\"a\""),
    ("Namespace", "\"a\""),
    ("Data", "{}"),
    ("payload", "{}"),
    ("Erasure", "{}"),
    ("", "1"),
];

#[test]
fn given_a_field_the_protocol_does_not_define_then_it_is_refused_by_name() {
    for &(name, value) in UNDEFINED_FIELDS {
        let body = with(FULL, name, Some(value));
        let wanted = format!("unknown field `{name}`");
        assert_eq!(refusal::<AppendRequest>(&body), wanted, "{body}");
    }
}

#[test]
fn given_a_field_only_under_another_spelling_then_the_required_field_is_reported_absent() {
    let body = with(
        &with(LEAST, "aggregate_type", None),
        "aggregateType",
        Some("\"quote\""),
    );
    assert_eq!(
        refusal::<AppendRequest>(&body),
        "field `aggregate_type` is required"
    );
}

#[test]
fn given_two_unknown_fields_then_the_first_in_byte_order_is_named() {
    let body = with(&with(FULL, "zone", Some("1")), "Zone", Some("1"));
    assert_eq!(refusal::<AppendRequest>(&body), "unknown field `Zone`");
}

#[test]
fn given_a_field_written_twice_then_it_is_refused_by_name() {
    let twice = r#"{"id":"a","aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data":1,"id":"a"}"#;
    assert_eq!(
        refusal::<AppendRequest>(twice),
        "field `id` is written twice"
    );
    let data = r#"{"data":1,"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data":2}"#;
    assert_eq!(
        refusal::<AppendRequest>(data),
        "field `data` is written twice"
    );
    let nested = r#"{"aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data":1,"erasure":{"expires_at":"2027-02-27T00:00:00Z","expires_at":null}}"#;
    assert_eq!(
        refusal::<AppendRequest>(nested),
        "field `erasure.expires_at` is written twice"
    );
    let both = r#"{"owner":"a","owner":"b","id":"a","id":"b","aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"s","data":1}"#;
    assert_eq!(
        refusal::<AppendRequest>(both),
        "field `owner` is written twice"
    );
}

#[test]
fn given_a_body_that_is_not_one_json_object_then_it_is_refused() {
    let rows = [
        ("[]", "invalid type: sequence, expected a JSON object"),
        ("null", "invalid type: null, expected a JSON object"),
        (
            "\"a\"",
            "invalid type: string \"a\", expected a JSON object",
        ),
        ("7", "invalid type: integer `7`, expected a JSON object"),
        (
            "true",
            "invalid type: boolean `true`, expected a JSON object",
        ),
        ("", "EOF while parsing a value"),
        ("{", "EOF while parsing an object"),
    ];
    for (body, wanted) in rows {
        assert_eq!(refusal::<AppendRequest>(body), wanted, "{body}");
    }
    let two = format!("{LEAST} {LEAST}");
    assert_eq!(refusal::<AppendRequest>(&two), "trailing characters");
    let array_of_fields = r#"[null,null,null,"quote","quote-1","s",1,null]"#;
    assert_eq!(
        refusal::<AppendRequest>(array_of_fields),
        "invalid type: sequence, expected a JSON object"
    );
}

#[test]
fn given_a_request_built_in_code_then_it_encodes_with_data_as_given() {
    let request = AppendRequest {
        id: None,
        owner: Some("team:demo".to_owned()),
        namespace: None,
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-1".to_owned(),
        schema_type: "quote_received_v1".to_owned(),
        data: RawValue::from_string("{ \"price\": 12.50 }".to_owned()).expect("it is JSON"),
        erasure: None,
    };
    assert_eq!(
        serde_json::to_string(&request).expect("it encodes"),
        r#"{"owner":"team:demo","aggregate_type":"quote","aggregate_id":"quote-1","schema_type":"quote_received_v1","data":{ "price": 12.50 }}"#
    );
}
