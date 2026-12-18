//! Section 6: the historical query, its filters, options and NDJSON lines.

use serde_json::{Value, json};

use crate::events::{MAX_SEQUENCE, append, quote, stored};
use crate::refusals::{names_field, refused};
use crate::target::{base_url, unique};
use crate::wire::post;

/// The lines of the query `body` after its start line, which must be
/// answered 200 with `application/x-ndjson`, one JSON value per line, the
/// first the start line `{"start":{...}}` and the last `{"done":true}`.
pub(crate) async fn query_lines(base_url: &str, body: &str) -> Vec<Value> {
    let mut lines = all_query_lines(base_url, body).await;
    let start = lines.remove(0);
    assert!(start["start"].is_object(), "the start line first: {start}");
    lines
}

/// Every line of the query `body`, the start line first, as
/// [`query_lines`] checks them.
pub(crate) async fn all_query_lines(base_url: &str, body: &str) -> Vec<Value> {
    let response = post(base_url, "/v1/events/query", body).await;
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(response.media_type(), "application/x-ndjson");
    let text = std::str::from_utf8(&response.body).expect("UTF-8");
    let lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}: {line}")))
        .collect();
    let last = lines.last().expect("a line");
    assert_eq!(last["done"], true, "{text}");
    assert!(last.get("event").is_none(), "{text}");
    lines
}

/// The sequences of the events the query `body` returns, in order.
pub(crate) async fn queried(base_url: &str, body: &Value) -> Vec<i64> {
    let lines = query_lines(base_url, &body.to_string()).await;
    lines[..lines.len() - 1]
        .iter()
        .map(|line| {
            line["event"]["metadata"]["seq"]
                .as_i64()
                .unwrap_or_else(|| panic!("an event line: {line}"))
        })
        .collect()
}

/// Four quotes in a new namespace: two by owner `team:a` on `delivery-1`,
/// then two by `team:b` on `delivery-2`, the last of schema type
/// `quote_withdrawn_v1`. Returns the namespace and their sequences.
async fn four_quotes(base_url: &str) -> (String, Vec<i64>) {
    let namespace = unique("quotes");
    let mut seqs = Vec::new();
    for (owner, aggregate, schema) in [
        ("team:a", "delivery-1", "quote_received_v1"),
        ("team:a", "delivery-1", "quote_received_v1"),
        ("team:b", "delivery-2", "quote_received_v1"),
        ("team:b", "delivery-2", "quote_withdrawn_v1"),
    ] {
        let mut request = quote(&namespace, aggregate, json!({"carrier": "acme"}));
        request["owner"] = json!(owner);
        request["schema_type"] = json!(schema);
        seqs.push(append(base_url, &request).await);
    }
    (namespace, seqs)
}

/// Each event line is the event object of section 8, as the event is
/// read by its sequence.
pub(crate) async fn event_lines(base_url: &str) {
    let (namespace, seqs) = four_quotes(base_url).await;
    let body = json!({"filters": [{"namespace": namespace}]}).to_string();
    let lines = query_lines(base_url, &body).await;
    assert_eq!(lines.len(), 5);
    for (line, seq) in lines.iter().zip(&seqs) {
        assert_eq!(line["event"], Value::Object(stored(base_url, *seq).await));
    }
}

/// Section 6's filter table: each field, and filters joined by "any".
pub(crate) async fn filters(base_url: &str) {
    let (namespace, seqs) = four_quotes(base_url).await;
    let ns = |extra: &str| {
        let mut filter: Value = serde_json::from_str(extra).expect("JSON");
        filter["namespace"] = json!(namespace);
        filter
    };
    let picked = |indices: &[usize]| indices.iter().map(|index| seqs[*index]).collect::<Vec<_>>();
    for (extra, indices) in FILTER_CASES {
        let got = queried(base_url, &json!({"filters": [ns(extra)]})).await;
        assert_eq!(got, picked(indices), "{extra}");
    }
    // Filters joined: an event is selected when any one matches.
    let both = [
        ns(r#"{"aggregate_ids": ["delivery-1"]}"#),
        ns(r#"{"schema_types": ["quote_withdrawn_v1"]}"#),
    ];
    let got = queried(base_url, &json!({"filters": both})).await;
    assert_eq!(got, picked(&[0, 1, 3]));
    every_namespace(base_url, &seqs).await;
}

/// An empty namespace is every namespace: other events may match too, but
/// the first two of [`four_quotes`] must be among them, and the other two
/// not.
async fn every_namespace(base_url: &str, seqs: &[i64]) {
    let filter = json!({"namespace": "", "aggregate_ids": ["delivery-1"], "owners": ["team:a"]});
    let got = queried(base_url, &json!({"filters": [filter]})).await;
    assert!(seqs[..2].iter().all(|seq| got.contains(seq)), "{got:?}");
    assert!(seqs[2..].iter().all(|seq| !got.contains(seq)), "{got:?}");
}

/// Section 6's filter table, each on [`four_quotes`] in their namespace:
/// a filter's other fields, and the indices of the four it selects.
const FILTER_CASES: [(&str, &[usize]); 9] = [
    ("{}", &[0, 1, 2, 3]),
    (r#"{"owners": []}"#, &[0, 1, 2, 3]),
    (r#"{"owners": ["*"]}"#, &[0, 1, 2, 3]),
    (r#"{"owners": ["team:b"]}"#, &[2, 3]),
    (r#"{"aggregate_ids": ["delivery-1"]}"#, &[0, 1]),
    (r#"{"schema_types": ["quote_withdrawn_v1"]}"#, &[3]),
    (r#"{"aggregate_type": "delivery"}"#, &[0, 1, 2, 3]),
    (r#"{"aggregate_type": ""}"#, &[]),
    (
        r#"{"schema_types": [], "aggregate_ids": []}"#,
        &[0, 1, 2, 3],
    ),
];

/// Section 6's options, each with the store's meaning.
pub(crate) async fn options(base_url: &str) {
    let (namespace, seqs) = four_quotes(base_url).await;
    let with = |options: Value| json!({"filters": [{"namespace": namespace}], "options": options});
    let cases = [
        (json!({"since_sequence": seqs[1]}), seqs[2..].to_vec()),
        (json!({"to_sequence": seqs[1]}), seqs[..2].to_vec()),
        (
            json!({"since_sequence": seqs[0], "to_sequence": seqs[2]}),
            seqs[1..3].to_vec(),
        ),
        (json!({"latest_n": 2}), seqs[2..].to_vec()),
        (json!({"latest_n": 0}), seqs.clone()),
        (json!({"latest_n": -3}), seqs.clone()),
        (
            json!({"from_latest_schema_type": "quote_withdrawn_v1"}),
            seqs[3..].to_vec(),
        ),
        (
            json!({"from_time": "2000-01-01T09:00:00+09:00"}),
            seqs.clone(),
        ),
        (json!({"from_primary": true}), seqs.clone()),
        (json!({"at_least_sequence": seqs[3]}), seqs.clone()),
        (
            json!({"since_sequence": null, "from_now": false}),
            seqs.clone(),
        ),
    ];
    for (options, want) in cases {
        assert_eq!(
            queried(base_url, &with(options.clone())).await,
            want,
            "{options}"
        );
    }
}

/// A request the store's validation refuses is an ordinary error
/// response, 400 `invalid_query_options`, not a 200; a query that asks a
/// sequence not yet committed is `sequence_not_committed`; an undefined
/// field is `invalid_request`.
pub(crate) async fn refused_queries(base_url: &str) {
    for options in [
        json!({"since_sequence": 1, "from_now": true}),
        json!({"from_time": "2026-11-29T10:15:30Z", "from_interval_ms": 1000}),
        json!({"from_latest_schema_type": "quote_received_v1", "since_sequence": 1}),
        json!({"latest_n": 3, "since_sequence": 1}),
    ] {
        let body = json!({"options": options}).to_string();
        refused(
            &post(base_url, "/v1/events/query", &body).await,
            "invalid_query_options",
        );
    }
    let body = json!({"options": {"at_least_sequence": MAX_SEQUENCE}}).to_string();
    let error = refused(
        &post(base_url, "/v1/events/query", &body).await,
        "sequence_not_committed",
    );
    assert_eq!(error["wanted"], MAX_SEQUENCE);
    assert!(error["highest"].as_i64().expect("highest") < MAX_SEQUENCE);
    let body = json!({"filters": [{"carriers": ["acme"]}]}).to_string();
    names_field(&post(base_url, "/v1/events/query", &body).await, "carriers");
    let body = json!({"options": {"stream": true}}).to_string();
    names_field(&post(base_url, "/v1/events/query", &body).await, "stream");
}

#[tokio::test]
async fn given_a_query_then_each_line_is_an_event_object_and_the_last_is_done() {
    event_lines(&base_url().await).await;
}

#[tokio::test]
async fn given_each_filter_field_then_a_query_selects_as_section_6_says() {
    filters(&base_url().await).await;
}

#[tokio::test]
async fn given_each_option_then_a_query_selects_as_section_6_says() {
    options(&base_url().await).await;
}

#[tokio::test]
async fn given_a_query_the_store_refuses_then_it_is_an_error_response() {
    refused_queries(&base_url().await).await;
}
