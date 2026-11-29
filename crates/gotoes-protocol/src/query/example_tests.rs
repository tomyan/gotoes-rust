//! The JSON examples of `PROTOCOL.md`, sections 6 and 7, held in
//! `golden/protocol_query_examples.json`: each decodes to the filters and
//! options written here and encodes back to the same JSON value.

use gotoes::{Filter, QueryOptions};
use serde_json::Value;

use crate::{decode_query, decode_query_parameter, encode_query, encode_query_parameter};

const GOLDEN: &str = include_str!("../../../../golden/protocol_query_examples.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("the examples decode")
}

fn examples<'a>(golden: &'a Value, list: &str) -> &'a Vec<Value> {
    golden[list].as_array().expect("a list of examples")
}

/// What section 6's request states: one filter with every field set, and
/// the options `since_sequence` 100 and `to_sequence` 500.
fn section_6_request(stream: bool) -> (Vec<Filter>, QueryOptions) {
    let filter = Filter {
        owners: vec!["team:demo".to_owned()],
        namespace: "orders".to_owned(),
        schema_types: vec!["order_placed_v1".to_owned()],
        aggregate_type: Some("order".to_owned()),
        aggregate_ids: vec!["o-1".to_owned(), "o-2".to_owned()],
    };
    let options = QueryOptions {
        since_sequence: Some(100),
        to_sequence: Some(500),
        stream,
        ..QueryOptions::default()
    };
    (vec![filter], options)
}

fn expected(name: &str, stream: bool) -> (Vec<Filter>, QueryOptions) {
    match name {
        "historical_query_request" | "stream_query_parameter" => section_6_request(stream),
        other => panic!("example {other} has no expected filters and options in this test"),
    }
}

fn as_json(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON")
}

#[test]
fn given_the_documents_query_bodies_then_each_decodes_and_encodes_to_the_same_json() {
    let golden = golden();
    let bodies = examples(&golden, "query_bodies");
    assert_eq!(bodies.len(), 1, "section 6 has one request example");
    for example in bodies {
        assert_eq!(example["section"], "6");
        let name = example["name"].as_str().expect("name");
        let text = example["json"].to_string();
        let (filters, options) = decode_query(text.as_bytes(), false).expect("decodes");
        assert_eq!((filters.clone(), options.clone()), expected(name, false));
        let encoded = encode_query(&filters, &options).expect("encodes");
        assert_eq!(as_json(&encoded), example["json"], "{name}");
    }
}

#[test]
fn given_the_documents_query_parameters_then_each_decodes_and_encodes_to_the_same_value() {
    let golden = golden();
    let parameters = examples(&golden, "query_parameters");
    assert_eq!(parameters.len(), 1, "section 7 has one parameter example");
    for example in parameters {
        assert_eq!(example["section"], "7");
        let name = example["name"].as_str().expect("name");
        let parameter = example["parameter"].as_str().expect("parameter");
        let text = decode_query_parameter(parameter).expect("the parameter decodes");
        assert_eq!(as_json(&text), example["json"], "{name}");
        let (filters, options) = decode_query(text.as_bytes(), true).expect("decodes");
        assert_eq!((filters.clone(), options.clone()), expected(name, true));
        let encoded = encode_query(&filters, &options).expect("encodes");
        assert_eq!(encode_query_parameter(&encoded), parameter, "{name}");
    }
}

#[test]
fn given_the_examples_file_then_it_names_the_document_and_what_it_leaves_out() {
    let golden = golden();
    assert_eq!(golden["source"]["repository"], "gotoesdev/gotoes-meta");
    assert_eq!(golden["source"]["file"], "PROTOCOL.md");
    assert_eq!(examples(&golden, "lines").len(), 3);
    assert_eq!(examples(&golden, "not_in_slice").len(), 2);
}
