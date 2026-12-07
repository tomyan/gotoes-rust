//! Section 4: appending one event.

use serde_json::{Value, json};

use crate::events::{append, appended, quote, stored};
use crate::refusals::{names_field, refused};
use crate::target::{base_url, unique};
use crate::wire::post;

/// A ULID: 26 characters of Crockford's base 32.
fn is_ulid(id: &str) -> bool {
    id.len() == 26
        && id
            .chars()
            .all(|c| c.is_ascii_digit() || (c.is_ascii_uppercase() && !"ILOU".contains(c)))
}

/// An append is answered 200 `{"seq": N}`; two appends get increasing
/// sequences; an event without an ID gets a ULID.
pub(crate) async fn appends_answered(base_url: &str) {
    let namespace = unique("quotes");
    let first = append(
        base_url,
        &quote(&namespace, "delivery-1", json!({"carrier": "acme"})),
    )
    .await;
    let second = append(
        base_url,
        &quote(&namespace, "delivery-1", json!({"carrier": "brisk"})),
    )
    .await;
    assert!(second > first, "{second} after {first}");
    let metadata = &stored(base_url, second).await["metadata"];
    let id = metadata["id"].as_str().expect("an ID");
    assert!(is_ulid(id), "{id}");
}

/// `data` may be any JSON value but `null`, and is stored as the same
/// value.
pub(crate) async fn data_values(base_url: &str) {
    let namespace = unique("quotes");
    for data in [
        json!("acme"),
        json!(12.5),
        json!([1, "two"]),
        json!(true),
        json!({}),
    ] {
        let seq = append(base_url, &quote(&namespace, "delivery-1", data.clone())).await;
        assert_eq!(stored(base_url, seq).await["data"], data);
    }
    let request = quote(&namespace, "delivery-1", serde_json::Value::Null);
    refused(
        &post(base_url, "/v1/events", &request.to_string()).await,
        "invalid_request",
    );
}

/// A missing required field is refused naming it; a schema type holding a
/// CR or an LF is `invalid_request`; `seq_refs` on a single append is an
/// undefined field.
pub(crate) async fn refused_requests(base_url: &str) {
    let namespace = unique("quotes");
    for field in ["aggregate_type", "aggregate_id", "schema_type", "data"] {
        let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
        request.as_object_mut().expect("an object").remove(field);
        names_field(
            &post(base_url, "/v1/events", &request.to_string()).await,
            field,
        );
    }
    for schema_type in ["quote\nreceived", "quote\rreceived"] {
        let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
        request["schema_type"] = json!(schema_type);
        refused(
            &post(base_url, "/v1/events", &request.to_string()).await,
            "invalid_request",
        );
    }
    let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
    request["seq_refs"] = json!([]);
    names_field(
        &post(base_url, "/v1/events", &request.to_string()).await,
        "seq_refs",
    );
}

/// The texts of retries of `request` (written with `"price":1` in its
/// data) that section 4 counts as identical: the same text; the price
/// written `1.0` and `1e0`; the keys in another order with white space;
/// and another erasure, which is not compared.
fn identical_retries(request: &Value) -> Vec<String> {
    let text = request.to_string();
    let mut erased = request.clone();
    erased["erasure"] = json!({"expires_at": "2099-01-01T00:00:00Z"});
    vec![
        text.clone(),
        text.replace(r#""price":1"#, r#""price":1.0"#),
        text.replace(r#""price":1"#, r#""price":1e0"#),
        text.replace(
            r#"{"carrier":"acme","price":1}"#,
            r#"{ "price" : 1 , "carrier" : "acme" }"#,
        ),
        erased.to_string(),
    ]
}

/// An identical retry is 409 `event_already_exists` with the stored
/// sequence and no `position`; data is compared as `EqualJSON` compares
/// it; origin and erasure are not compared, and the stored ones are kept.
pub(crate) async fn identical_retry(base_url: &str) {
    let namespace = unique("quotes");
    let data = json!({"carrier": "acme", "price": 1});
    let mut request = quote(&namespace, "delivery-1", data);
    request["id"] = json!("quote-acme-1");
    let seq = append(base_url, &request).await;
    for retry in identical_retries(&request) {
        already_exists(base_url, &retry, seq).await;
    }
    let metadata = &stored(base_url, seq).await["metadata"];
    let kept = metadata.get("erasure").is_none();
    assert!(kept, "the stored erasure is kept");
}

/// Checks that the append `retry` is 409 `event_already_exists` at `seq`,
/// with no `position`.
async fn already_exists(base_url: &str, retry: &str, seq: i64) {
    let response = post(base_url, "/v1/events", retry).await;
    let error = refused(&response, "event_already_exists");
    assert_eq!(error["sequence"], seq, "{retry}");
    assert!(error.get("position").is_none(), "{retry}");
}

/// Another event under a stored key is 409 `idempotency_conflict` with
/// the stored sequence, the reason, and no `position`.
pub(crate) async fn conflicts(base_url: &str) {
    let namespace = unique("quotes");
    let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
    request["id"] = json!("quote-acme-1");
    let seq = append(base_url, &request).await;
    let mut other_type = request.clone();
    other_type["schema_type"] = json!("quote_withdrawn_v1");
    let mut other_data = request.clone();
    other_data["data"] = json!({"carrier": "brisk"});
    for (conflicting, reason) in [
        (other_type, "schema type differs"),
        (other_data, "payload differs"),
    ] {
        let response = post(base_url, "/v1/events", &conflicting.to_string()).await;
        let error = refused(&response, "idempotency_conflict");
        assert_eq!(error["sequence"], seq);
        assert_eq!(error["reason"], reason);
        assert!(error.get("position").is_none());
    }
}

/// A key under namespace `system` with aggregate type `system` or
/// `watermark` is 400 `reserved_key`; another aggregate type there is not.
pub(crate) async fn reserved_keys(base_url: &str) {
    let aggregate = unique("delivery");
    for aggregate_type in ["system", "watermark"] {
        let mut request = quote("system", &aggregate, json!({"carrier": "acme"}));
        request["aggregate_type"] = json!(aggregate_type);
        refused(
            &post(base_url, "/v1/events", &request.to_string()).await,
            "reserved_key",
        );
    }
    let request = quote("system", &aggregate, json!({"carrier": "acme"}));
    appended(&post(base_url, "/v1/events", &request.to_string()).await);
}

#[tokio::test]
async fn given_appends_then_each_is_answered_with_its_sequence() {
    appends_answered(&base_url().await).await;
}

#[tokio::test]
async fn given_data_of_each_json_type_then_it_is_stored_and_null_is_refused() {
    data_values(&base_url().await).await;
}

#[tokio::test]
async fn given_a_missing_field_a_line_break_or_seq_refs_then_the_append_is_refused() {
    refused_requests(&base_url().await).await;
}

#[tokio::test]
async fn given_an_identical_retry_then_it_is_event_already_exists_with_the_sequence() {
    identical_retry(&base_url().await).await;
}

#[tokio::test]
async fn given_another_event_under_the_key_then_it_is_idempotency_conflict() {
    conflicts(&base_url().await).await;
}

#[tokio::test]
async fn given_a_reserved_key_then_it_is_reserved_key() {
    reserved_keys(&base_url().await).await;
}
