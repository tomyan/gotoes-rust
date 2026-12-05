//! `POST /v1/events/query` (`PROTOCOL.md` section 6, as slice W2 copied
//! it). Over a `MemoryStore`, the store behaviour the route exposes is
//! ported from `memorystore/store_test.go` (`TestMemoryStore_BasicOperations`,
//! the query and its end) and `memorystore/store_extended_test.go`
//! (`TestQueryEvents_MultipleFilters`); over a scripted store, the lines a
//! memory store cannot cause.

use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use futures_core::Stream;
use gotoes::{
    Event, EventBatch, EventParams, EventStore, Filter, Payload, QueryOptions, Seq, StoreErrorKind,
    StreamEvent, StreamState,
};
use http::StatusCode;
use serde_json::{Value, json};

use super::error_body_tests::Refused;
use super::support_tests::{Answer, post, serve};
use crate::Server;

fn lines(answer: &Answer) -> Vec<Value> {
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.content_type.as_deref(), Some("application/x-ndjson"));
    assert!(answer.body.ends_with(b"\n"), "{}", answer.text());
    answer
        .text()
        .split_terminator('\n')
        .map(|line| serde_json::from_str(line).expect("one JSON value a line"))
        .collect()
}

async fn append(router: &axum::Router, id: &str, namespace: &str) {
    let body = format!(
        r#"{{"id": "{id}", "namespace": "{namespace}", "aggregate_type": "delivery",
            "aggregate_id": "{id}", "schema_type": "quote_received_v1",
            "data": {{"carrier": "acme",
            "price": "12.50"}}}}"#
    );
    assert_eq!(
        post(router, "/v1/events", body).await.status,
        StatusCode::OK
    );
}

// Go: TestMemoryStore_BasicOperations (the query: the event, then the end).
#[tokio::test]
async fn given_stored_events_when_queried_then_each_is_an_event_line_and_the_last_line_is_done() {
    let (_, router) = serve();
    append(&router, "quote-1", "quotes").await;
    append(&router, "quote-2", "quotes").await;

    let answer = post(&router, "/v1/events/query", "{}").await;

    let lines = lines(&answer);
    assert_eq!(lines.len(), 3, "{}", answer.text());
    assert_eq!(lines[0]["event"]["metadata"]["seq"], 1);
    assert_eq!(lines[0]["event"]["metadata"]["id"], "quote-1");
    assert_eq!(
        lines[0]["event"]["metadata"]["schema_type"],
        "quote_received_v1"
    );
    assert_eq!(
        lines[0]["event"]["data"],
        json!({"carrier": "acme", "price": "12.50"})
    );
    assert_eq!(lines[1]["event"]["metadata"]["seq"], 2);
    assert_eq!(lines[2], json!({"done": true}));
    assert_eq!(
        answer.text().matches('\n').count(),
        3,
        "a payload's line feed is a space"
    );
    let event: Event = serde_json::from_value(lines[0]["event"].clone()).unwrap();
    assert_eq!(event.metadata.namespace, "quotes");
}

// Go: TestQueryEvents_MultipleFilters (any filter matches).
#[tokio::test]
async fn given_filters_and_options_then_only_the_events_they_select_are_sent() {
    let (_, router) = serve();
    for (id, namespace) in [("a", "ns1"), ("b", "ns2"), ("c", "ns3"), ("d", "ns1")] {
        append(&router, id, namespace).await;
    }
    let ids = |answer: &Answer| -> Vec<Value> {
        let lines = lines(answer);
        assert_eq!(lines.last(), Some(&json!({"done": true})));
        lines[..lines.len() - 1]
            .iter()
            .map(|line| line["event"]["metadata"]["id"].clone())
            .collect()
    };

    let both = r#"{"filters": [{"namespace": "ns1"}, {"namespace": "ns2"}]}"#;
    assert_eq!(
        ids(&post(&router, "/v1/events/query", both).await),
        ["a", "b", "d"]
    );
    let after = r#"{"filters": [{"namespace": "ns1"}], "options": {"since_sequence": 1}}"#;
    assert_eq!(ids(&post(&router, "/v1/events/query", after).await), ["d"]);
    let to = r#"{"options": {"to_sequence": 2}}"#;
    assert_eq!(
        ids(&post(&router, "/v1/events/query", to).await),
        ["a", "b"]
    );
    let latest = r#"{"options": {"latest_n": 1}}"#;
    assert_eq!(ids(&post(&router, "/v1/events/query", latest).await), ["d"]);
    let none = r#"{"filters": [{"namespace": "ns9"}]}"#;
    assert!(ids(&post(&router, "/v1/events/query", none).await).is_empty());
}

#[tokio::test]
async fn given_options_go_refuses_then_it_is_invalid_query_options_with_gos_text() {
    let (_, router) = serve();
    let cases = [
        (
            r#"{"options": {"since_sequence": 1, "from_now": true}}"#,
            "start selectors cannot be combined",
        ),
        (
            r#"{"options": {"at_least_sequence": -3}}"#,
            "QueryOptions.AtLeastSequence must not be negative; it is -3",
        ),
    ];
    for (body, text) in cases {
        let answer = post(&router, "/v1/events/query", body).await;
        let error = answer.error("invalid_query_options", StatusCode::BAD_REQUEST);
        assert_eq!(error["message"], text, "{body}");
    }
}

// No Go test: Go accepts a `ToSequence` of 0; this port refuses it with
// its own text (`TIDY.md`, "2026-12-05, slice B1", item 2).
#[tokio::test]
async fn given_a_to_sequence_of_0_then_it_is_invalid_query_options_with_this_ports_text() {
    let (_, router) = serve();
    let answer = post(
        &router,
        "/v1/events/query",
        r#"{"options": {"to_sequence": 0}}"#,
    )
    .await;
    let error = answer.error("invalid_query_options", StatusCode::BAD_REQUEST);
    assert_eq!(
        error["message"],
        "QueryOptions.ToSequence must be 1 or above; it is 0"
    );
}

#[tokio::test]
async fn given_a_malformed_query_then_it_is_invalid_request_naming_the_field() {
    let (_, router) = serve();
    let answer = post(
        &router,
        "/v1/events/query",
        r#"{"options": {"stream": true}}"#,
    )
    .await;
    let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("options.stream"),
        "{error}"
    );
}

#[tokio::test]
async fn given_more_filters_or_values_than_the_limits_then_it_is_invalid_request() {
    let (_, router) = serve();
    let branches = gotoes_authorise::ReadGrant::MAX_BRANCHES;
    let values = gotoes_authorise::ReadGrant::MAX_SELECTOR_VALUES;
    let filters = |count: usize| format!(r#"{{"filters": [{}]}}"#, vec!["{}"; count].join(","));
    assert_eq!(
        post(&router, "/v1/events/query", filters(branches))
            .await
            .status,
        StatusCode::OK
    );
    let answer = post(&router, "/v1/events/query", filters(branches + 1)).await;
    answer.error("invalid_request", StatusCode::BAD_REQUEST);
    for field in ["owners", "schema_types", "aggregate_ids"] {
        let list = |count: usize| {
            let names: Vec<String> = (0..count).map(|n| format!("\"v{n}\"")).collect();
            format!(
                r#"{{"filters": [{{}}, {{"{field}": [{}]}}]}}"#,
                names.join(",")
            )
        };
        assert_eq!(
            post(&router, "/v1/events/query", list(values)).await.status,
            StatusCode::OK
        );
        let answer = post(&router, "/v1/events/query", list(values + 1)).await;
        let error = answer.error("invalid_request", StatusCode::BAD_REQUEST);
        let message = error["message"].as_str().unwrap();
        assert!(
            message.contains(&format!("filters[1].{field}")),
            "{message}"
        );
    }
}

/// A store that answers every query with the items it is given.
struct Scripted {
    items: Mutex<Vec<Result<StreamEvent, Refused>>>,
}

struct Items(VecDeque<Result<StreamEvent, Refused>>);

impl Stream for Items {
    type Item = Result<StreamEvent, Refused>;

    fn poll_next(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.get_mut().0.pop_front())
    }
}

impl EventStore for Scripted {
    type Error = Refused;
    type EventStream = Items;

    async fn add_event<P: Payload + Send + 'static>(
        &self,
        _: EventParams<P>,
    ) -> Result<Seq, Refused> {
        Err(Refused::default())
    }

    async fn add_event_batch(&self, _: EventBatch) -> Result<Vec<Seq>, Refused> {
        Ok(vec![
            Seq::try_from(gotoes_protocol::MAX_SEQUENCE + 1).unwrap(),
        ])
    }

    async fn query_events(&self, _: Vec<Filter>, _: QueryOptions) -> Items {
        Items(self.items.lock().unwrap().drain(..).collect())
    }

    async fn event_by_seq(&self, _: Seq) -> Result<Event, Refused> {
        Err(Refused::default())
    }

    async fn wait_for_sequence(&self, _: Seq) -> Result<(), Refused> {
        Ok(())
    }
}

fn stream_event(seq: i64) -> StreamEvent {
    let text = format!(
        r#"{{"metadata": {{"seq": {seq}, "id": "q{seq}", "owner": "o", "created": "2026-12-05T09:00:00Z",
            "schema_type": "quote_received_v1", "aggregate_type": "delivery", "aggregate_id": "d",
            "namespace": "quotes", "origin": {{"actor": ""}}}},
            "data": {{"lines":
            [1,
            2]}}}}"#
    );
    let event: Event = serde_json::from_str(&text).unwrap();
    StreamEvent {
        event,
        state: StreamState::default(),
    }
}

fn scripted(items: Vec<Result<StreamEvent, Refused>>) -> axum::Router {
    let store = Scripted {
        items: Mutex::new(items),
    };
    Server::new(Arc::new(store)).into_router()
}

fn refused(kind: StoreErrorKind) -> Result<StreamEvent, Refused> {
    Err(Refused {
        kind: Some(kind),
        ..Refused::default()
    })
}

#[tokio::test]
async fn given_an_error_as_the_first_item_then_it_is_an_error_response() {
    let router = scripted(vec![
        refused(StoreErrorKind::StoreClosed),
        Ok(stream_event(1)),
    ]);
    let answer = post(&router, "/v1/events/query", "{}").await;
    answer.error("store_closed", StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn given_an_error_after_an_event_then_it_is_the_last_line() {
    let router = scripted(vec![
        Ok(stream_event(1)),
        refused(StoreErrorKind::StoreNotStarted),
        Ok(stream_event(2)),
    ]);
    let answer = post(&router, "/v1/events/query", "{}").await;
    let lines = lines(&answer);
    assert_eq!(lines.len(), 2, "{}", answer.text());
    assert_eq!(lines[0]["event"]["data"], json!({"lines": [1, 2]}));
    assert_eq!(lines[1]["error"]["kind"], "store_not_started");
    assert!(lines[1]["error"]["message"].is_string());
}

#[tokio::test]
async fn given_a_payload_with_line_feeds_then_each_line_holds_one_json_value() {
    let router = scripted(vec![Ok(stream_event(1)), Ok(stream_event(2))]);
    let answer = post(&router, "/v1/events/query", "{}").await;
    assert!(!answer.text().contains('\r'));
    let lines = lines(&answer);
    assert_eq!(lines.len(), 3, "{}", answer.text());
    assert_eq!(lines[1]["event"]["data"], json!({"lines": [1, 2]}));
}

#[tokio::test]
async fn given_an_event_above_the_highest_sequence_then_the_response_ends_with_an_internal_line() {
    let highest = gotoes_protocol::MAX_SEQUENCE;
    let router = scripted(vec![
        Ok(stream_event(highest)),
        Ok(stream_event(highest + 1)),
        Ok(stream_event(1)),
    ]);
    let answer = post(&router, "/v1/events/query", "{}").await;
    let lines = lines(&answer);
    assert_eq!(lines.len(), 2, "{}", answer.text());
    assert_eq!(lines[0]["event"]["metadata"]["seq"], highest);
    assert_eq!(lines[1]["error"]["kind"], "internal");
    assert!(
        lines[1]["error"]["message"]
            .as_str()
            .unwrap()
            .contains(&(highest + 1).to_string())
    );
}

#[tokio::test]
async fn given_a_store_that_issues_a_sequence_above_the_highest_then_an_append_is_internal() {
    let router = scripted(Vec::new());
    let body = super::support_tests::quote("quote-1", "1");
    post(&router, "/v1/events", body)
        .await
        .error("internal", StatusCode::INTERNAL_SERVER_ERROR);
    let batch = format!(
        r#"{{"events": [{}]}}"#,
        super::support_tests::quote("quote-1", "1")
    );
    post(&router, "/v1/events/batch", batch)
        .await
        .error("internal", StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn given_an_empty_store_then_the_only_line_is_done() {
    let router = scripted(Vec::new());
    let answer = post(&router, "/v1/events/query", "{}").await;
    assert_eq!(answer.text(), "{\"done\":true}\n");
}

#[tokio::test]
async fn given_an_event_that_cannot_be_written_then_its_internal_line_is_the_last() {
    let mut unwritable = stream_event(2);
    let year_before_0 = time::Date::from_calendar_date(-1, time::Month::January, 1)
        .unwrap()
        .midnight()
        .assume_utc();
    unwritable.event.metadata.erasure = Some(gotoes::ErasureConfig::at(year_before_0));
    let router = scripted(vec![
        Ok(stream_event(1)),
        Ok(unwritable),
        Ok(stream_event(3)),
    ]);

    let answer = post(&router, "/v1/events/query", "{}").await;

    let lines = lines(&answer);
    assert_eq!(lines.len(), 2, "{}", answer.text());
    assert_eq!(lines[0]["event"]["metadata"]["seq"], 1);
    assert_eq!(lines[1]["error"]["kind"], "internal");
    let message = lines[1]["error"]["message"].as_str().unwrap();
    assert!(
        message.starts_with("the line could not be written: "),
        "{message}"
    );
}
