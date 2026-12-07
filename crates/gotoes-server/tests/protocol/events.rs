//! Appending a check's events, and section 8: the event object.

use serde_json::{Map, Value, json};

use crate::target::{base_url, unique};
use crate::wire::{Response, get, post};

/// The largest sequence a server may issue (section 2).
pub(crate) const MAX_SEQUENCE: i64 = (1 << 53) - 1;

/// An append request of section 4 for a carrier's quote on delivery
/// `aggregate_id`, in `namespace`.
pub(crate) fn quote(namespace: &str, aggregate_id: &str, data: Value) -> Value {
    let mut request = json!({
        "namespace": namespace,
        "aggregate_type": "delivery",
        "aggregate_id": aggregate_id,
        "schema_type": "quote_received_v1",
    });
    request["data"] = data;
    request
}

/// Checks that `value` is a sequence a success response may hold (section
/// 2), and returns it.
pub(crate) fn sequence(value: &Value) -> i64 {
    let seq = value
        .as_i64()
        .unwrap_or_else(|| panic!("an integer: {value}"));
    assert!((1..=MAX_SEQUENCE).contains(&seq), "{seq}");
    seq
}

/// Checks that `response` answers an append with 200 and `{"seq": N}`
/// (section 4), and returns N.
pub(crate) fn appended(response: &Response) -> i64 {
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(response.media_type(), "application/json");
    sequence(&response.json()["seq"])
}

/// Appends `request` and returns its sequence.
pub(crate) async fn append(base_url: &str, request: &Value) -> i64 {
    appended(&post(base_url, "/v1/events", &request.to_string()).await)
}

/// The event object stored at `seq` (section 9's `GET /v1/events/{seq}`).
pub(crate) async fn stored(base_url: &str, seq: i64) -> Map<String, Value> {
    let response = get(base_url, &format!("/v1/events/{seq}")).await;
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(response.media_type(), "application/json");
    let Value::Object(event) = response.json() else {
        panic!("not an object: {response:?}")
    };
    event
}

/// Checks that `created` is a time written as section 2 says a server
/// writes one: RFC 3339 in UTC, `Z`, with at most nine digits of fraction.
pub(crate) fn utc_time(written: &Value) {
    let text = written
        .as_str()
        .unwrap_or_else(|| panic!("a string: {written}"));
    assert!(text.ends_with('Z'), "{text}");
    let parsed = time::OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339);
    assert!(parsed.is_ok(), "{text}");
    if let Some((_, fraction)) = text.trim_end_matches('Z').split_once('.') {
        assert!(fraction.len() <= 9, "{text}");
    }
}

/// Checks that `event` is section 8's event object for the append
/// `request` stored at `seq` with ID `id` and owner `owner`, on a server
/// without authorisation (empty origin), with no erasure.
pub(crate) fn event_object(
    event: &Map<String, Value>,
    request: &Value,
    seq: i64,
    id: &str,
    owner: &str,
) {
    // Section 2: a server may add response fields, so only the defined
    // ones are compared.
    assert_eq!(event["data"], request["data"], "the stored JSON value");
    let metadata = event["metadata"].as_object().expect("metadata");
    utc_time(&metadata["created"]);
    let want = json!({
        "seq": seq,
        "id": id,
        "owner": owner,
        "schema_type": request["schema_type"],
        "aggregate_type": request["aggregate_type"],
        "aggregate_id": request["aggregate_id"],
        "namespace": request["namespace"],
    });
    for (field, value) in want.as_object().expect("an object") {
        assert_eq!(&metadata[field], value, "{field}");
    }
    // Section 8: `erasure` is absent when the event has none; section 3: a
    // server without authorisation stores an empty origin, whose `agent`
    // is absent (section 8).
    assert!(metadata.get("erasure").is_none(), "{metadata:?}");
    assert_eq!(metadata["origin"]["actor"], "", "{metadata:?}");
    assert!(metadata["origin"].get("agent").is_none(), "{metadata:?}");
}

/// Section 8 and section 3 on a server without authorisation: the event an
/// append stores is read back as the event object, with the owner the
/// request named, the ID it gave, and an empty origin.
pub(crate) async fn object_as_stored(base_url: &str) {
    let namespace = unique("quotes");
    let mut request = quote(
        &namespace,
        "delivery-1",
        json!({"carrier": "acme", "price": 12.5}),
    );
    request["id"] = json!("quote-acme-1");
    request["owner"] = json!("team:quotes");
    let seq = append(base_url, &request).await;
    let event = stored(base_url, seq).await;
    event_object(&event, &request, seq, "quote-acme-1", "team:quotes");
}

/// Section 8: `erasure` is present when the event has one.
pub(crate) async fn erasure_written(base_url: &str) {
    let namespace = unique("quotes");
    let mut request = quote(&namespace, "delivery-1", json!({"carrier": "acme"}));
    request["erasure"] = json!({"expires_at": "2099-02-27T00:00:00Z"});
    let seq = append(base_url, &request).await;
    let metadata = &stored(base_url, seq).await["metadata"];
    assert_eq!(
        metadata["erasure"],
        json!({"expires_at": "2099-02-27T00:00:00Z"})
    );
}

#[tokio::test]
async fn given_an_append_then_its_event_object_is_section_8s() {
    object_as_stored(&base_url().await).await;
}

#[tokio::test]
async fn given_an_append_with_an_erasure_then_the_event_object_carries_it() {
    erasure_written(&base_url().await).await;
}
