//! The JSON examples of `PROTOCOL.md` sections 4, 5, 8, 9 and 10 at
//! gotoes-meta `0b2377b`, held in `golden/protocol_examples.json`: each
//! decodes to its type and encodes back to the same JSON value. There is no
//! Go implementation of the protocol, so the specification's examples are
//! the reference. Decision W15 of section 12 put the whole examples of
//! sections 4 and 5 there.

use gotoes::{Event, IdempotencyConflictReason};
use gotoes_protocol::{
    AppendRequest, AppendResponse, BatchRequest, BatchResponse, CheckedBatch, ErrorBody, ErrorKind,
    HealthResponse, WireName,
};
use http::StatusCode;
use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

const GOLDEN: &str = include_str!("../../../golden/protocol_examples.json");

#[derive(Deserialize)]
struct Golden {
    examples: Vec<Example>,
}

#[derive(Deserialize)]
struct Example {
    section: String,
    name: String,
    #[serde(rename = "type")]
    type_name: String,
    status: Option<u16>,
    json: Value,
}

fn examples() -> Result<Vec<Example>, serde_json::Error> {
    serde_json::from_str::<Golden>(GOLDEN).map(|golden| golden.examples)
}

/// Decodes `json` as `T` and encodes it again.
fn round_trip<T: DeserializeOwned + Serialize>(json: &Value) -> Result<Value, serde_json::Error> {
    let decoded: T = serde_json::from_str(&json.to_string())?;
    serde_json::to_value(&decoded)
}

/// The same for an error body, which decodes with the response's status.
fn error_round_trip(example: &Example) -> Result<Value, Box<dyn std::error::Error>> {
    let status = example.status.ok_or("an error example has a status")?;
    let status = StatusCode::from_u16(status)?;
    let decoded = ErrorBody::decode(status, example.json.to_string().as_bytes())?;
    if decoded.kind.status() != status {
        return Err("the kind's status is not the example's".into());
    }
    Ok(serde_json::to_value(&decoded)?)
}

/// Decodes the example as the type it names and encodes it again.
fn encoded_again(example: &Example) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(match example.type_name.as_str() {
        "AppendRequest" => round_trip::<AppendRequest>(&example.json)?,
        "AppendResponse" => round_trip::<AppendResponse>(&example.json)?,
        "BatchRequest" => round_trip::<BatchRequest>(&example.json)?,
        "BatchResponse" => round_trip::<BatchResponse>(&example.json)?,
        "Event" => round_trip::<Event>(&example.json)?,
        "HealthResponse" => round_trip::<HealthResponse>(&example.json)?,
        "ErrorBody" => error_round_trip(example)?,
        "StoredData" => round_trip::<Value>(&example.json)?,
        other => return Err(format!("no type named {other}").into()),
    })
}

/// The section and type of each example the golden file must hold, in
/// order: one for each JSON example of sections 4, 5, 8, 9 and 10.
const WANTED: [(&str, &str); 10] = [
    ("4", "AppendRequest"),
    ("4", "AppendResponse"),
    ("4", "ErrorBody"),
    ("5", "BatchRequest"),
    ("5", "BatchResponse"),
    ("5", "StoredData"),
    ("5", "ErrorBody"),
    ("8", "Event"),
    ("9", "HealthResponse"),
    ("10", "ErrorBody"),
];

#[test]
fn given_each_example_of_the_specification_then_it_decodes_and_encodes_to_the_same_json() {
    let examples = examples().expect("the golden file has its shape");
    let listed: Vec<(&str, &str)> = examples
        .iter()
        .map(|example| (example.section.as_str(), example.type_name.as_str()))
        .collect();
    assert_eq!(listed, WANTED);
    for example in &examples {
        let place = format!("section {} {}", example.section, example.name);
        let encoded = encoded_again(example).unwrap_or_else(|error| panic!("{place}: {error}"));
        assert_eq!(encoded, example.json, "{place}");
    }
}

#[test]
fn given_the_batch_example_then_its_references_pass_the_checks_that_need_no_store() {
    let examples = examples().expect("the golden file has its shape");
    let example = examples
        .iter()
        .find(|example| example.type_name == "BatchRequest")
        .expect("the example exists");
    let batch: BatchRequest =
        serde_json::from_str(&example.json.to_string()).expect("the example decodes");
    assert_eq!(batch.events[1].seq_refs[0].marker, 4_821_093_372_651_044);
    assert_eq!(batch.events[1].seq_refs[0].batch_index, 0);
    let checked = CheckedBatch::try_from(batch).expect("the references pass");
    let seq_ref = checked.events()[1].seq_refs()[0];
    assert_eq!(
        (seq_ref.marker, seq_ref.batch_index),
        (4_821_093_372_651_044, 0)
    );
}

/// The example of `section` with the type `type_name`, the first if there
/// are several.
fn example<'a>(examples: &'a [Example], section: &str, type_name: &str) -> Option<&'a Example> {
    examples
        .iter()
        .find(|example| example.section == section && example.type_name == type_name)
}

// Section 5: the second event is stored with the marker replaced by the
// first event's sequence.
#[test]
fn given_the_batch_examples_then_the_stored_data_is_the_data_sent_with_the_marker_replaced() {
    let examples = examples().expect("the golden file has its shape");
    let batch: BatchRequest = serde_json::from_str(
        &example(&examples, "5", "BatchRequest")
            .expect("section 5 has a request")
            .json
            .to_string(),
    )
    .expect("the request decodes");
    let response: BatchResponse = serde_json::from_str(
        &example(&examples, "5", "BatchResponse")
            .expect("section 5 has a response")
            .json
            .to_string(),
    )
    .expect("the response decodes");
    let seq_ref = batch.events[1].seq_refs[0];
    let sent = batch.events[1].event.data.get();
    let index = usize::try_from(seq_ref.batch_index).expect("the example's index is not negative");
    let target = response.seqs[index];
    let stored = sent.replace(&seq_ref.marker.to_string(), &target.to_string());
    let stored: Value = serde_json::from_str(&stored).expect("the stored data is JSON");
    let wanted = example(&examples, "5", "StoredData").expect("section 5 has stored data");
    assert_eq!(stored, wanted.json);
}

// Sections 4 and 5, decisions S4 and W11: `position` is present for a batch
// only.
#[test]
fn given_the_conflict_examples_then_position_is_present_for_a_batch_only() {
    let examples = examples().expect("the golden file has its shape");
    let decode = |section| {
        let example = example(&examples, section, "ErrorBody").expect("the section has one");
        ErrorBody::decode(StatusCode::CONFLICT, example.json.to_string().as_bytes())
            .expect("it decodes")
    };
    assert_eq!(
        decode("4").kind,
        ErrorKind::EventAlreadyExists {
            sequence: 12_345,
            position: None
        }
    );
    assert_eq!(
        decode("5").kind,
        ErrorKind::IdempotencyConflict {
            sequence: 12_346,
            reason: WireName::from(IdempotencyConflictReason::PayloadDiffers),
            position: Some(0)
        }
    );
}
