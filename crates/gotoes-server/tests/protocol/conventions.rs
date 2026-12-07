//! Section 2: paths, JSON bodies read strictly, integers, times, absent
//! and empty fields.

use bytes::Bytes;
use http::Method;
use serde_json::{Value, json};

use crate::events::{append, quote, stored};
use crate::refusals::{any_refusal, names_field, refused};
use crate::target::{base_url, unique};
use crate::wire::{get, post, send};

/// A path the server does not know is 404 `not_found`, under `/v1` and
/// outside it, whatever the method.
pub(crate) async fn unknown_paths(base_url: &str) {
    for path in ["/v1/quotes", "/v1/events/stream/now", "/quotes", "/"] {
        refused(&get(base_url, path).await, "not_found");
        refused(&post(base_url, path, "{}").await, "not_found");
    }
}

/// Section 10: a known path asked with a method it does not serve, when
/// refused, has the error body too, at its kind's status.
pub(crate) async fn other_methods(base_url: &str) {
    for (method, path) in [
        (Method::DELETE, "/v1/events"),
        (Method::PUT, "/v1/events/batch"),
        (Method::GET, "/v1/events/query"),
        (Method::POST, "/v1/health"),
    ] {
        let response = send(base_url, method.clone(), path, &[], Bytes::new()).await;
        // Section 2 does not say what status such a request gets (Go's
        // `sse` answers 405, the Rust server 404; `TIDY.md`, "2026-12-05,
        // slice B1" item 7); section 10 says what a refusal holds.
        if response.status.as_u16() >= 400 {
            any_refusal(&response);
        }
    }
}

/// A request body that is not one JSON value of the stated shape is 400
/// `invalid_request`.
pub(crate) async fn malformed_bodies(base_url: &str) {
    let namespace = unique("quotes");
    let whole = quote(&namespace, "delivery-1", json!({"carrier": "acme"})).to_string();
    for body in [
        String::new(),
        "{".to_owned(),
        "[]".to_owned(),
        format!("{whole} {whole}"),
        r#"{"namespace": 7}"#.to_owned(),
    ] {
        refused(
            &post(base_url, "/v1/events", &body).await,
            "invalid_request",
        );
    }
}

/// A field section 4 does not define, at the top or inside `erasure`, is
/// refused naming it; so is a field written twice.
pub(crate) async fn undefined_and_repeated_fields(base_url: &str) {
    let namespace = unique("quotes");
    let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
    request["carrier"] = json!("acme");
    names_field(
        &post(base_url, "/v1/events", &request.to_string()).await,
        "carrier",
    );
    let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
    request["erasure"] = json!({"expires_at": "2099-01-01T00:00:00Z", "retain": true});
    names_field(
        &post(base_url, "/v1/events", &request.to_string()).await,
        "retain",
    );
    let request = quote(&namespace, "delivery-1", json!({"carrier": "acme"})).to_string();
    let repeated = request.replacen('{', r#"{"aggregate_id": "delivery-2", "#, 1);
    names_field(
        &post(base_url, "/v1/events", &repeated).await,
        "aggregate_id",
    );
}

/// An integer field written `7.0`, `1e0` or `-0` is refused naming the
/// field (W19), here `since_sequence` of a query.
pub(crate) async fn integers_written_otherwise(base_url: &str) {
    for written in ["7.0", "1e0", "-0"] {
        let body = format!(r#"{{"options": {{"since_sequence": {written}}}}}"#);
        names_field(
            &post(base_url, "/v1/events/query", &body).await,
            "since_sequence",
        );
    }
}

/// A time with any offset is accepted and its instant kept; the server
/// writes it in UTC.
pub(crate) async fn times_in_utc(base_url: &str) {
    let namespace = unique("quotes");
    let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
    request["erasure"] = json!({"expires_at": "2099-02-27T09:00:00.5+09:00"});
    let seq = append(base_url, &request).await;
    let metadata = &stored(base_url, seq).await["metadata"];
    assert_eq!(metadata["erasure"]["expires_at"], "2099-02-27T00:00:00.5Z");
}

/// `null` is absent, and an empty `id`, `owner` or `namespace` is absent:
/// the server makes an ID, and stores the default namespace and the owner
/// it stores when none is given.
pub(crate) async fn absent_null_and_empty(base_url: &str) {
    let aggregate = unique("delivery");
    let absent = json!({
        "aggregate_type": "delivery", "aggregate_id": aggregate,
        "schema_type": "quote_received_v1", "data": {"n": 0},
    });
    let default_owner = defaulted(base_url, &absent).await;
    for (n, given) in [Value::Null, json!("")].into_iter().enumerate() {
        let mut request = absent.clone();
        request["data"] = json!({"n": n + 1});
        for field in ["id", "owner", "namespace"] {
            request[field] = given.clone();
        }
        request["erasure"] = Value::Null;
        assert_eq!(
            defaulted(base_url, &request).await,
            default_owner,
            "{given}"
        );
    }
}

/// Appends `request` and checks that the stored event has the default
/// namespace, an ID the server made and no erasure; returns its owner.
async fn defaulted(base_url: &str, request: &Value) -> Value {
    let metadata = metadata(base_url, request).await;
    assert_eq!(metadata["namespace"], "default", "{request}");
    let id = metadata["id"].as_str().expect("an ID");
    assert!(!id.is_empty(), "the server makes an ID for {request}");
    assert!(metadata.get("erasure").is_none(), "{request}");
    metadata["owner"].clone()
}

async fn metadata(base_url: &str, request: &Value) -> Value {
    let seq = append(base_url, request).await;
    stored(base_url, seq).await["metadata"].clone()
}

/// An empty string where a non-empty one is required is refused with 400.
pub(crate) async fn required_empty(base_url: &str) {
    let namespace = unique("quotes");
    for field in ["aggregate_type", "aggregate_id", "schema_type"] {
        let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
        request[field] = json!("");
        let response = post(base_url, "/v1/events", &request.to_string()).await;
        assert_eq!(response.status, 400, "{field}");
        any_refusal(&response);
    }
}

#[tokio::test]
async fn given_an_unknown_path_then_it_is_404_not_found() {
    unknown_paths(&base_url().await).await;
}

#[tokio::test]
async fn given_a_method_a_path_does_not_serve_then_the_answer_has_the_error_body() {
    other_methods(&base_url().await).await;
}

#[tokio::test]
async fn given_a_body_that_is_not_one_json_value_of_the_shape_then_it_is_invalid_request() {
    malformed_bodies(&base_url().await).await;
}

#[tokio::test]
async fn given_an_undefined_or_repeated_field_then_it_is_refused_naming_it() {
    undefined_and_repeated_fields(&base_url().await).await;
}

#[tokio::test]
async fn given_an_integer_written_as_a_fraction_exponent_or_negative_zero_then_it_is_refused() {
    integers_written_otherwise(&base_url().await).await;
}

#[tokio::test]
async fn given_a_time_with_an_offset_then_it_is_kept_and_written_in_utc() {
    times_in_utc(&base_url().await).await;
}

#[tokio::test]
async fn given_null_or_empty_optional_fields_then_they_are_absent() {
    absent_null_and_empty(&base_url().await).await;
}

#[tokio::test]
async fn given_an_empty_required_field_then_it_is_refused_with_400() {
    required_empty(&base_url().await).await;
}
