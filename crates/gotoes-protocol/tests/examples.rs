//! The JSON examples of `PROTOCOL.md` sections 4, 5, 8, 9 and 10, held in
//! `golden/protocol_examples.json`: each decodes to its type and encodes
//! back to the same JSON value. There is no Go implementation of the
//! protocol, so the specification's examples are the reference.

use gotoes::Event;
use gotoes_protocol::{
    AppendRequest, AppendResponse, BatchRequest, BatchResponse, ErrorBody, HealthResponse,
};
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
        other => return Err(format!("no type named {other}").into()),
    })
}

/// The section and type of each example the golden file must hold, in
/// order: one for each JSON example of sections 4, 5, 8, 9 and 10.
const WANTED: [(&str, &str); 7] = [
    ("4", "AppendRequest"),
    ("4", "AppendResponse"),
    ("5", "BatchRequest"),
    ("5", "BatchResponse"),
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
    assert_eq!(batch.validate_seq_refs(), Ok(()));
    assert_eq!(batch.events[1].seq_refs[0].marker, 4_821_093_372_651_044);
    assert_eq!(batch.events[1].seq_refs[0].batch_index, 0);
}
