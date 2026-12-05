//! Tests for the event model's JSON form. The reference is the JSON Go's
//! `event.Event` encodes to, held in `golden/events.json`.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use time::macros::datetime;

use super::{ErasureConfig, Event, EventMetadata, Origin};
use crate::Seq;

/// The sequence `value`, which the test knows is 1 or more.
fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

const GOLDEN: &str = include_str!("../../../../golden/events.json");

#[derive(Deserialize)]
struct GoldenCase {
    name: String,
    json: String,
}

fn golden_cases() -> Vec<GoldenCase> {
    serde_json::from_str(GOLDEN).expect("golden/events.json is a list of cases")
}

fn metadata() -> EventMetadata {
    EventMetadata {
        seq: seq(1),
        id: "evt-123".to_owned(),
        owner: String::new(),
        created: datetime!(2024-01-01 12:00 UTC),
        schema_type: "quote_received".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-123".to_owned(),
        namespace: "delivery".to_owned(),
        erasure: None,
        origin: Origin::default(),
    }
}

#[test]
fn given_the_json_go_encodes_when_decoded_and_encoded_then_the_bytes_are_the_same() {
    let cases = golden_cases();
    assert_eq!(
        cases.len(),
        16,
        "the number of cases golden/gen/main.go writes"
    );
    let mut refused = Vec::new();
    for case in cases {
        // Go decodes a `seq` below 1; `Seq` counts from 1 (slice I1). Such a
        // case is refused, and its other fields are still compared with
        // Go's bytes, with its `seq` written as 1.
        let mut json = case.json.clone();
        for below_one in [r#""seq":0,"#, r#""seq":-1,"#] {
            if json.contains(below_one) {
                let error = serde_json::from_str::<Event>(&json)
                    .expect_err("a sequence below 1 is refused");
                assert!(error.to_string().contains("is below 1"), "{error}");
                refused.push(case.name.clone());
                json = json.replacen(below_one, r#""seq":1,"#, 1);
            }
        }
        let event: Event = serde_json::from_str(&json)
            .unwrap_or_else(|error| panic!("case {:?} does not decode: {error}", case.name));
        let encoded = serde_json::to_string(&event).expect("an event encodes");
        assert_eq!(encoded, json, "case {:?}", case.name);
    }
    assert_eq!(refused, ["zero metadata", "negative sequence"]);
}

#[test]
fn given_go_json_when_decoded_then_each_metadata_field_has_its_value() {
    let cases = golden_cases();
    let case = cases
        .iter()
        .find(|case| case.name == "origin with actor and agent")
        .expect("the case exists");
    let event: Event = serde_json::from_str(&case.json).expect("the case decodes");
    let expected = EventMetadata {
        seq: seq(12346),
        id: "01JDX3ZK5T9Q8R7S6V5W4X3Y2Z".to_owned(),
        owner: "team:demo".to_owned(),
        created: datetime!(2026-11-29 10:15:30 UTC),
        schema_type: "quote_received_v1".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-1".to_owned(),
        namespace: "delivery".to_owned(),
        erasure: None,
        origin: Origin {
            actor: "user:42".to_owned(),
            agent: Some("cli/1.2".to_owned()),
        },
    };
    assert_eq!(event.metadata, expected);
    assert_eq!(event.data.get(), r#"{"carrier":"north","price":12.5}"#);
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct QuoteReceived {
    id: String,
    carrier: String,
    price: f64,
}

// Go: internal/event/event_test.go, TestEvent_JSONMarshaling.
#[test]
fn given_a_typed_event_when_encoded_and_decoded_then_metadata_and_payload_are_kept() {
    let event = Event {
        metadata: metadata(),
        data: QuoteReceived {
            id: "quote-123".to_owned(),
            carrier: "north".to_owned(),
            price: 45000.0,
        },
    };
    let encoded = serde_json::to_string(&event).expect("a typed event encodes");
    let decoded: Event<QuoteReceived> = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded.metadata, event.metadata);
    assert_eq!(decoded.data, event.data);
}

// Go: internal/event/erasure_test.go, TestEventMetadata_WithErasureConfig,
// "should serialize erasure config when present".
#[test]
fn given_an_erasure_expiry_when_encoded_and_decoded_then_the_expiry_is_kept() {
    let expires_at = datetime!(2027-02-27 08:30:00.5 UTC);
    let mut with_erasure = metadata();
    with_erasure.erasure = Some(ErasureConfig {
        expires_at: Some(expires_at),
    });
    let encoded = serde_json::to_string(&with_erasure).expect("metadata encodes");
    let decoded: EventMetadata = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(
        decoded.erasure,
        Some(ErasureConfig {
            expires_at: Some(expires_at)
        })
    );
}

// Go: internal/event/erasure_test.go, TestEventMetadata_WithErasureConfig,
// "should omit erasure field when nil".
#[test]
fn given_no_erasure_when_encoded_then_the_erasure_field_is_absent() {
    let encoded = serde_json::to_value(metadata()).expect("metadata encodes");
    let object = encoded.as_object().expect("metadata encodes to an object");
    assert!(
        !object.contains_key("erasure"),
        "erasure must be absent, got {encoded}"
    );
}

#[test]
fn given_no_agent_or_an_empty_one_when_encoded_then_the_agent_field_is_absent() {
    for agent in [None, Some(String::new())] {
        let origin = Origin {
            actor: "user:42".to_owned(),
            agent,
        };
        let encoded = serde_json::to_string(&origin).expect("an origin encodes");
        assert_eq!(encoded, r#"{"actor":"user:42"}"#, "{origin:?}");
    }
    let with_agent = Origin::new("user:42").with_agent("cli/1.2");
    let encoded = serde_json::to_string(&with_agent).expect("an origin encodes");
    assert_eq!(encoded, r#"{"actor":"user:42","agent":"cli/1.2"}"#);
}

#[test]
fn given_an_empty_agent_or_none_when_decoded_then_there_is_no_agent() {
    for json in [
        r#"{"actor":"user:42","agent":""}"#,
        r#"{"actor":"user:42"}"#,
    ] {
        let origin: Origin = serde_json::from_str(json).expect("an origin decodes");
        assert_eq!(origin, Origin::new("user:42"), "{json}");
        assert_eq!(origin.agent, None, "{json}");
    }
    let origin: Origin =
        serde_json::from_str(r#"{"actor":"user:42","agent":"cli/1.2"}"#).expect("it decodes");
    assert_eq!(origin.agent.as_deref(), Some("cli/1.2"));
    assert!(
        serde_json::from_str::<Origin>(r#"{"actor":"user:42","agent":null}"#).is_err(),
        "null for agent must be refused"
    );
}

#[test]
fn given_an_origin_built_with_an_agent_then_an_empty_agent_is_none() {
    assert_eq!(Origin::new("user:42").with_agent("").agent, None);
    assert_eq!(
        Origin::new("user:42").with_agent("cli/1.2"),
        Origin {
            actor: "user:42".to_owned(),
            agent: Some("cli/1.2".to_owned()),
        }
    );
    assert_eq!(Origin::new("user:42").actor, "user:42");
}

#[test]
fn given_a_time_that_is_not_rfc_3339_when_decoded_then_it_is_refused() {
    let json = golden_cases()[0]
        .json
        .replace("2026-11-29T10:15:30Z", "29/11/2026 10:15");
    let result: Result<Event, _> = serde_json::from_str(&json);
    assert!(
        result.is_err(),
        "a time that is not RFC 3339 must be refused"
    );
}

/// The reference case "origin with actor and agent" as a JSON value.
pub(super) fn full_event() -> serde_json::Value {
    let cases = golden_cases();
    let case = cases
        .iter()
        .find(|case| case.name == "origin with actor and agent");
    serde_json::from_str(&case.expect("the case exists").json).expect("the case is JSON")
}

pub(super) fn decode(value: &serde_json::Value) -> Result<Event, serde_json::Error> {
    serde_json::from_value(value.clone())
}

#[test]
fn given_json_with_a_required_field_absent_when_decoded_then_the_error_names_the_field() {
    for field in ["metadata", "data"] {
        let mut event = full_event();
        event.as_object_mut().expect("an object").remove(field);
        let error = decode(&event).expect_err("an absent field is refused");
        assert!(error.to_string().contains(field), "field {field}: {error}");
    }
    let required = [
        "seq",
        "id",
        "owner",
        "created",
        "schema_type",
        "aggregate_type",
        "aggregate_id",
        "namespace",
        "origin",
    ];
    for field in required {
        let mut event = full_event();
        event["metadata"]
            .as_object_mut()
            .expect("an object")
            .remove(field);
        let error = decode(&event).expect_err("an absent field is refused");
        assert!(
            error.to_string().contains(&format!("`{field}`")),
            "field {field}: {error}"
        );
    }
    let mut event = full_event();
    event["metadata"]["origin"]
        .as_object_mut()
        .expect("an object")
        .remove("actor");
    let error = decode(&event).expect_err("an absent actor is refused");
    assert!(error.to_string().contains("`actor`"), "actor: {error}");
}

#[test]
fn given_json_with_a_field_this_type_does_not_have_when_decoded_then_it_is_ignored() {
    let mut event = full_event();
    event["later"] = 1.into();
    event["metadata"]["later"] = 1.into();
    event["metadata"]["origin"]["later"] = 1.into();
    event["metadata"]["erasure"] = serde_json::json!({"later": 1});
    let decoded = decode(&event).expect("unknown fields are ignored, as Go ignores them");
    assert_eq!(
        decoded.metadata.erasure,
        Some(ErasureConfig { expires_at: None })
    );
    assert_eq!(decoded.metadata.origin.agent.as_deref(), Some("cli/1.2"));
}

#[test]
fn given_a_sequence_when_decoded_then_it_is_an_integer_from_one_to_the_largest_i64() {
    let with_seq = |seq: &str| full_event().to_string().replace("12346", seq);
    let largest: Event = serde_json::from_str(&with_seq("9223372036854775807")).expect("i64::MAX");
    assert_eq!(largest.metadata.seq, seq(i64::MAX));
    let first: Event = serde_json::from_str(&with_seq("1")).expect("1");
    assert_eq!(first.metadata.seq, seq(1));
    // Go's decoder accepts these; no Go store assigns one (slice I1).
    for below_one in ["0", "-1", "-9223372036854775808"] {
        let refused: Result<Event, _> = serde_json::from_str(&with_seq(below_one));
        let error = refused.expect_err("a sequence below 1 must be refused");
        assert!(
            error.to_string().contains("is below 1"),
            "{below_one}: {error}"
        );
    }
    for not_an_integer in ["9223372036854775808", "-0", "7.0", "1e0", r#""7""#, "null"] {
        let refused: Result<Event, _> = serde_json::from_str(&with_seq(not_an_integer));
        assert!(refused.is_err(), "{not_an_integer} must be refused");
    }
}

#[test]
fn given_an_expiry_that_is_not_rfc_3339_when_decoded_then_it_is_refused() {
    let mut event = full_event();
    event["metadata"]["erasure"] = serde_json::json!({"expires_at": "27/02/2027"});
    assert!(
        decode(&event).is_err(),
        "an expiry that is not RFC 3339 must be refused"
    );
}

#[test]
fn given_raw_data_when_decoded_then_the_stored_bytes_are_kept() {
    let cases = golden_cases();
    let case = cases
        .iter()
        .find(|case| case.name == "data is an array")
        .expect("the case exists");
    let event: Event<Box<RawValue>> = serde_json::from_str(&case.json).expect("the case decodes");
    assert_eq!(event.data.get(), r#"[1,2.50,"three",null,true]"#);
}

#[test]
fn given_an_optional_payload_type_when_data_is_absent_then_it_is_refused() {
    let mut event = full_event();
    event.as_object_mut().expect("an object").remove("data");
    let absent: Result<Event<Option<QuoteReceived>>, _> = serde_json::from_value(event);
    let error = absent.expect_err("an absent data field is refused whatever the payload type");
    assert!(
        error.to_string().contains("`data`"),
        "the error must name data: {error}"
    );
}

#[test]
fn given_an_optional_payload_type_when_data_is_null_then_it_decodes_to_none() {
    let mut event = full_event();
    event["data"] = serde_json::Value::Null;
    let decoded: Event<Option<QuoteReceived>> = serde_json::from_value(event).expect("null data");
    assert_eq!(decoded.data, None);
}

#[test]
fn given_null_for_a_metadata_field_when_decoded_then_it_is_refused() {
    for field in ["id", "created", "origin"] {
        let mut event = full_event();
        event["metadata"][field] = serde_json::Value::Null;
        assert!(decode(&event).is_err(), "null for {field} must be refused");
    }
    let mut event = full_event();
    event["metadata"]["erasure"] = serde_json::json!({"expires_at": null});
    assert!(
        decode(&event).is_err(),
        "null for expires_at must be refused"
    );
    event["metadata"]["erasure"] = serde_json::Value::Null;
    assert!(decode(&event).is_err(), "null for erasure must be refused");
    event["metadata"]["erasure"] = serde_json::json!({});
    event["metadata"]["origin"]["agent"] = serde_json::Value::Null;
    assert!(decode(&event).is_err(), "null for agent must be refused");
}

#[test]
fn given_a_field_written_twice_when_decoded_then_it_is_refused() {
    let once = full_event().to_string();
    let twice = once.replacen(r#""seq":12346"#, r#""seq":12346,"seq":7"#, 1);
    assert_ne!(
        once, twice,
        "the sequence must have been written a second time"
    );
    let error = serde_json::from_str::<Event>(&twice).expect_err("a repeated field is refused");
    assert!(
        error.to_string().contains("duplicate field `seq`"),
        "got: {error}"
    );
}

#[test]
fn given_a_field_name_in_another_case_when_decoded_then_the_field_is_absent_and_refused() {
    for (name, other_case) in [("seq", "Seq"), ("id", "ID"), ("owner", "Owner")] {
        let renamed = full_event().to_string().replacen(
            &format!("\"{name}\":"),
            &format!("\"{other_case}\":"),
            1,
        );
        let error = serde_json::from_str::<Event>(&renamed).expect_err("the field is absent");
        assert!(
            error
                .to_string()
                .contains(&format!("missing field `{name}`")),
            "got: {error}"
        );
    }
}

#[test]
fn given_null_for_each_metadata_field_when_decoded_then_it_is_refused() {
    let fields = [
        "seq",
        "id",
        "owner",
        "created",
        "schema_type",
        "aggregate_type",
        "aggregate_id",
        "namespace",
        "origin",
    ];
    for field in fields {
        let mut event = full_event();
        event["metadata"][field] = serde_json::Value::Null;
        assert!(decode(&event).is_err(), "null for {field} must be refused");
    }
    for field in ["actor", "agent"] {
        let mut event = full_event();
        event["metadata"]["origin"][field] = serde_json::Value::Null;
        assert!(
            decode(&event).is_err(),
            "null for origin.{field} must be refused"
        );
    }
    let mut event = full_event();
    event["metadata"] = serde_json::Value::Null;
    assert!(decode(&event).is_err(), "null for metadata must be refused");
}

#[test]
fn given_an_array_where_an_object_is_expected_when_decoded_then_it_is_refused() {
    let object = full_event();
    let metadata_fields = serde_json::json!([
        7, "e", "o", "2026-11-29T10:15:30Z", "s", "a", "i", "n", {}, {"actor": "u"}
    ]);
    let mut as_arrays = Vec::new();
    for (pointer, array) in [
        ("/metadata", metadata_fields),
        ("/metadata/origin", serde_json::json!(["u", "cli"])),
        (
            "/metadata/erasure",
            serde_json::json!(["2027-02-27T00:00:00Z"]),
        ),
    ] {
        let mut event = object.clone();
        event["metadata"]["erasure"] = serde_json::json!({});
        *event.pointer_mut(pointer).expect("the field exists") = array;
        as_arrays.push(event);
    }
    as_arrays.push(serde_json::json!([object["metadata"], object["data"]]));
    for event in as_arrays {
        assert!(
            decode(&event).is_err(),
            "from a value: {event} must be refused"
        );
        let text = event.to_string();
        assert!(
            serde_json::from_str::<Event>(&text).is_err(),
            "from text: {text} must be refused"
        );
    }
}
