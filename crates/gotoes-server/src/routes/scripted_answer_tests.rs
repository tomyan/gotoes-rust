//! Answers a memory store cannot cause, over a scripted store: the
//! sequences a store returns for an append, a carriage return in a stored
//! payload, and an append's error from a query (`reviews/B1/adversary.md`,
//! round 1).

use gotoes::StoreErrorKind;
use gotoes_protocol::MAX_SEQUENCE;
use http::StatusCode;
use serde_json::json;

use super::error_body_tests::Refused;
use super::scripted_tests::{answering, stream_event};
use super::support_tests::{post, quote};

fn batch_of_two() -> String {
    format!(
        r#"{{"events": [{}, {}]}}"#,
        quote("quote-1", "1"),
        quote("quote-2", "2")
    )
}

#[tokio::test]
async fn given_a_store_that_returns_another_number_of_sequences_then_a_batch_is_internal() {
    for seqs in [vec![1], vec![1, 2, 3], vec![]] {
        let router = answering(Vec::new(), seqs.clone());
        let answer = post(&router, "/v1/events/batch", batch_of_two()).await;
        let error = answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
        let message = error["message"].as_str().unwrap();
        assert!(
            message.contains(&format!("returned {} sequences", seqs.len())),
            "{message}"
        );
    }
    let router = answering(Vec::new(), vec![1, 2]);
    let answer = post(&router, "/v1/events/batch", batch_of_two()).await;
    assert_eq!(answer.json(), json!({"seqs": [1, 2]}));
}

#[tokio::test]
async fn given_a_store_that_returns_no_sequence_then_a_single_append_is_internal() {
    let router = answering(Vec::new(), Vec::new());
    let answer = post(&router, "/v1/events", quote("quote-1", "1")).await;
    answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn given_a_later_sequence_above_the_highest_then_a_batch_is_internal() {
    let router = answering(Vec::new(), vec![MAX_SEQUENCE, MAX_SEQUENCE + 1]);
    let answer = post(&router, "/v1/events/batch", batch_of_two()).await;
    let error = answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains(&(MAX_SEQUENCE + 1).to_string()),
        "{message}"
    );
    let router = answering(Vec::new(), vec![MAX_SEQUENCE - 1, MAX_SEQUENCE]);
    let answer = post(&router, "/v1/events/batch", batch_of_two()).await;
    assert_eq!(
        answer.json(),
        json!({"seqs": [MAX_SEQUENCE - 1, MAX_SEQUENCE]})
    );
}

#[tokio::test]
async fn given_a_payload_with_carriage_returns_then_each_line_holds_one_json_value_and_none() {
    let mut event = stream_event(1);
    event.event.data =
        serde_json::value::RawValue::from_string("{\r\n  \"lines\": [1,\r2]\r\n}".to_owned())
            .unwrap();
    let router = answering(vec![Ok(event)], Vec::new());

    let answer = post(&router, "/v1/events/query", "{}").await;

    let text = answer.text();
    assert!(!text.contains('\r'), "{text:?}");
    let lines: Vec<&str> = text.split_terminator('\n').collect();
    assert_eq!(lines.len(), 3, "{text:?}");
    assert_eq!(lines[0], r#"{"start":{"after":0}}"#);
    let first: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(first["event"]["data"], json!({"lines": [1, 2]}));
    assert_eq!(lines[2], r#"{"done":true}"#);
}

#[tokio::test]
async fn given_an_appends_error_from_a_query_then_it_is_read_as_outside_a_batch() {
    let duplicate = Refused {
        kind: Some(StoreErrorKind::EventAlreadyExists),
        position: Some(1),
        ..Refused::default()
    };
    let router = answering(vec![Err(duplicate)], Vec::new());
    let answer = post(&router, "/v1/events/query", "{}").await;
    answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
    let conflict = Refused {
        kind: Some(StoreErrorKind::EventAlreadyExists),
        seq: Some(3),
        position: Some(1),
        ..Refused::default()
    };
    let router = answering(vec![Ok(stream_event(1)), Err(conflict)], Vec::new());
    let answer = post(&router, "/v1/events/query", "{}").await;
    let last = answer.text().lines().last().map(str::to_owned).unwrap();
    let last: serde_json::Value = serde_json::from_str(&last).unwrap();
    assert_eq!(last["error"]["kind"], "event_already_exists");
    assert_eq!(last["error"]["sequence"], 3);
    assert!(last["error"].get("position").is_none(), "{last}");
}
