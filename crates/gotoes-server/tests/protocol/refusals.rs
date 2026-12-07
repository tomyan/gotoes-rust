//! Section 10: the error body every response of 400 or above has, and the
//! status that is a function of its kind.

use serde_json::{Map, Value};

use crate::wire::Response;

/// Section 10's status of `kind`; `None` for a kind it does not name.
pub(crate) fn status_of(kind: &str) -> Option<u16> {
    let status = match kind {
        "invalid_request" | "invalid_query_options" | "invalid_seq_ref" | "reserved_key" => 400,
        "unauthenticated" => 401,
        "forbidden" => 403,
        "not_found" | "event_not_found" => 404,
        "wait_timeout" => 408,
        "idempotency_conflict" | "event_already_exists" | "sequence_not_committed" => 409,
        "body_too_large" => 413,
        "internal" => 500,
        "not_supported" => 501,
        "store_read_only"
        | "primary_unavailable"
        | "replica_behind"
        | "store_not_started"
        | "store_closed" => 503,
        _ => return None,
    };
    Some(status)
}

/// The extra fields section 10 gives `kind`, each an integer unless named
/// in [`TEXT_FIELDS`]; `position` of the two 409 kinds is a batch's only.
fn extra_fields(kind: &str) -> &'static [&'static str] {
    match kind {
        "invalid_seq_ref" => &["position"],
        "event_not_found" | "event_already_exists" => &["sequence"],
        "idempotency_conflict" => &["sequence", "reason"],
        "sequence_not_committed" => &["wanted", "highest"],
        "not_supported" => &["operation"],
        "replica_behind" => &["endpoint", "wanted", "reached"],
        _ => &[],
    }
}

const TEXT_FIELDS: [&str; 3] = ["reason", "operation", "endpoint"];

/// Checks that `response` is any refusal of section 10: an error body
/// whose kind is one section 10 names, at that kind's status, with the
/// kind's extra fields. Returns the error object.
pub(crate) fn any_refusal(response: &Response) -> Map<String, Value> {
    let content_type = response.header("content-type");
    assert!(
        content_type.starts_with("application/json"),
        "{content_type}"
    );
    let body = response.json();
    let Some(Value::Object(error)) = body.get("error") else {
        panic!("no error object: {body}")
    };
    let kind = error["kind"].as_str().expect("a kind");
    let status = status_of(kind).unwrap_or_else(|| panic!("a kind section 10 names: {kind}"));
    assert_eq!(response.status.as_u16(), status, "{body}");
    let message = error["message"].as_str().expect("a message");
    assert!(!message.is_empty(), "{body}");
    for field in extra_fields(kind) {
        let value = &error[*field];
        let typed = if TEXT_FIELDS.contains(field) {
            value.is_string()
        } else {
            value.is_i64()
        };
        assert!(typed, "{field} of {kind}: {body}");
    }
    error.clone()
}

/// Checks that `response` refuses with `kind` (section 10), and returns
/// the error object.
pub(crate) fn refused(response: &Response, kind: &str) -> Map<String, Value> {
    let error = any_refusal(response);
    assert_eq!(error["kind"], kind, "{error:?}");
    error
}

/// Checks that `response` refuses with `invalid_request` and a message
/// that names `field` (section 2).
pub(crate) fn names_field(response: &Response, field: &str) {
    let error = refused(response, "invalid_request");
    let message = error["message"].as_str().expect("a message");
    assert!(message.contains(field), "{field} not in {message}");
}
