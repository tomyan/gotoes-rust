//! Section 9: an event by its sequence, the wait, and health.

use serde_json::{Value, json};

use crate::events::{MAX_SEQUENCE, append, quote, utc_time};
use crate::refusals::{any_refusal, refused};
use crate::target::{base_url, unique};
use crate::wire::get;

/// An event is read by its sequence (the event object is checked in
/// `events`); a sequence no visible event has is 404 `event_not_found`
/// with the sequence asked for.
pub(crate) async fn by_sequence(base_url: &str) {
    let namespace = unique("quotes");
    let seq = append(
        base_url,
        &quote(&namespace, "delivery-1", json!({"carrier": "acme"})),
    )
    .await;
    let response = get(base_url, &format!("/v1/events/{seq}")).await;
    assert_eq!(response.status, 200);
    assert_eq!(response.json()["metadata"]["seq"], seq);
    let response = get(base_url, &format!("/v1/events/{MAX_SEQUENCE}")).await;
    let error = refused(&response, "event_not_found");
    assert_eq!(error["sequence"], MAX_SEQUENCE);
}

/// A wait for a visible sequence is 204 with no body; a wait for one not
/// yet appended is refused with an error body. (408 `wait_timeout` is not
/// checked: the memory store refuses a sequence not yet assigned at once,
/// `MAPPING.md` area S, slice B4.)
pub(crate) async fn waits(base_url: &str) {
    let namespace = unique("quotes");
    let seq = append(
        base_url,
        &quote(&namespace, "delivery-1", json!({"carrier": "acme"})),
    )
    .await;
    for target in [
        format!("/v1/events/wait/{seq}"),
        format!("/v1/events/wait/{seq}?timeout_ms=100"),
    ] {
        let response = get(base_url, &target).await;
        assert_eq!(response.status, 204, "{target}: {response:?}");
        assert!(response.body.is_empty(), "{target}");
    }
    let response = get(
        base_url,
        &format!("/v1/events/wait/{MAX_SEQUENCE}?timeout_ms=50"),
    )
    .await;
    assert!(response.status.as_u16() >= 400, "{response:?}");
    any_refusal(&response);
}

/// Health: `state` and `since`, `reasons` always an array, each reason
/// with its condition and time; 200 for `ok` and `degraded`, 503 for
/// `failed`.
pub(crate) async fn health(base_url: &str) {
    let response = get(base_url, "/v1/health").await;
    assert!(
        response
            .header("content-type")
            .starts_with("application/json")
    );
    let body = response.json();
    let state = body["state"].as_str().expect("a state");
    let status = if state == "failed" { 503 } else { 200 };
    assert_eq!(response.status, status, "{body}");
    utc_time(&body["since"]);
    let Value::Array(reasons) = &body["reasons"] else {
        panic!("reasons is an array: {body}")
    };
    for reason in reasons {
        assert!(reason["condition"].is_string(), "{reason}");
        utc_time(&reason["since"]);
    }
}

#[tokio::test]
async fn given_a_sequence_then_its_event_is_read_and_an_unknown_one_is_event_not_found() {
    by_sequence(&base_url().await).await;
}

#[tokio::test]
async fn given_a_visible_sequence_then_the_wait_is_204() {
    waits(&base_url().await).await;
}

#[tokio::test]
async fn given_a_health_request_then_the_body_and_status_are_section_9s() {
    health(&base_url().await).await;
}
