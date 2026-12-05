//! A stream request: its `query` parameter, `Last-Event-ID` and the
//! refusals made before any query of the store.

use std::sync::Arc;

use gotoes::{Delivery, Seq, Start};
use http::{HeaderValue, StatusCode};

use super::support_tests::{Opened, Spy, encoded, open, router, stream};
use crate::StreamSettings;

fn seq(value: i64) -> Seq {
    Seq::try_from(value).unwrap()
}

/// Checks that `opened` is an error response of `kind` with status 400,
/// and returns its message.
async fn refusal(opened: Opened, kind: &str) -> String {
    assert_eq!(opened.status, StatusCode::BAD_REQUEST);
    assert_eq!(opened.headers["content-type"], "application/json");
    let body = opened.error_body().await;
    assert_eq!(body["error"]["kind"], kind, "{body}");
    body["error"]["message"].as_str().unwrap().to_owned()
}

/// Appends `seen` by `owner-a` (1), one by `owner-b` (2) and `next` by
/// `owner-a` (3).
async fn around_another_owner(spy: &Spy) {
    spy.quote("owner-a", "seen").await;
    spy.quote("owner-b", "not granted").await;
    spy.quote("owner-a", "next").await;
}

// Go: TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt
// (sse/handler_resume_test.go): the owner the stream may not see is left
// out by a filter, as the server has no grants yet.
#[tokio::test]
async fn given_any_start_selector_when_resumed_with_last_event_id_then_the_stream_resumes_strictly_after_it()
 {
    let cases = [
        (r#""since_sequence": 0"#, None),
        (r#""from_now": true"#, None),
        (r#""from_time": "2020-01-01T00:00:00Z""#, None),
        (r#""from_interval_ms": 3600000"#, None),
        (r#""from_latest_schema_type": "quote_received_v1""#, None),
        (r#""latest_n": 2"#, None),
        (r#""from_now": true, "to_sequence": 1000"#, Some(seq(1000))),
    ];
    for (options, to_seq) in cases {
        let spy = Spy::started();
        around_another_owner(&spy).await;
        let query =
            format!(r#"{{"filters": [{{"owners": ["owner-a"]}}], "options": {{{options}}}}}"#);

        let mut opened = stream(&router(&spy, StreamSettings::default()), &query, Some("1")).await;

        assert_eq!(
            opened.frame().await.as_deref(),
            Some("id: 1\n\n"),
            "{options}"
        );
        let frame = opened.frame().await.unwrap();
        assert!(frame.starts_with("id: 3\n"), "{options}: {frame}");
        let queries = spy.queries();
        assert_eq!(queries.len(), 1, "{options}");
        assert_eq!(queries[0].start, Start::AfterSeq(seq(1)), "{options}");
        assert_eq!(queries[0].delivery, Delivery::Live, "{options}");
        assert_eq!(queries[0].to_seq, to_seq, "{options}");
    }
}

// Go: TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence
// (sse/handler_stream_test.go): the request's `since_sequence` in place
// of the configured rewind.
#[tokio::test]
async fn given_a_since_sequence_and_a_last_event_id_when_reconnecting_then_last_event_id_takes_precedence()
 {
    let spy = Spy::started();
    for carrier in ["one", "two", "three"] {
        spy.quote("owner-a", carrier).await;
    }
    let router = router(&spy, StreamSettings::default());
    let query = r#"{"options": {"since_sequence": 1}}"#;

    let mut first = stream(&router, query, None).await;
    assert_eq!(first.frame().await.as_deref(), Some("id: 1\n\n"));
    assert!(first.frame().await.unwrap().starts_with("id: 2\n"));
    drop(first);
    let mut second = stream(&router, query, Some("2")).await;
    assert_eq!(second.frame().await.as_deref(), Some("id: 2\n\n"));
    assert!(second.frame().await.unwrap().starts_with("id: 3\n"));

    let starts: Vec<Start> = spy
        .queries()
        .into_iter()
        .map(|options| options.start)
        .collect();
    assert_eq!(starts, [Start::AfterSeq(seq(1)), Start::AfterSeq(seq(2))]);
    assert!(
        spy.queries()
            .iter()
            .all(|options| options.delivery == Delivery::Live)
    );
}

#[tokio::test]
async fn given_an_empty_or_zero_last_event_id_then_it_is_no_resume_or_a_resume_from_the_first_event()
 {
    let spy = Spy::started();
    around_another_owner(&spy).await;
    let router = router(&spy, StreamSettings::default());
    let query = r#"{"options": {"since_sequence": 2}}"#;

    let mut empty = stream(&router, query, Some("")).await;
    assert_eq!(empty.frame().await.as_deref(), Some("id: 2\n\n"));
    for zero in ["0", "-0", "+0", "000"] {
        let mut opened = stream(&router, query, Some(zero)).await;
        assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"), "{zero}");
    }
    let mut signed = stream(&router, query, Some("+01")).await;
    assert_eq!(signed.frame().await.as_deref(), Some("id: 1\n\n"));
}

// Go: TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery
// (sse/handler_authorisation_test.go), without its grant.
#[tokio::test]
async fn given_an_invalid_last_event_id_then_it_is_refused_before_any_query() {
    let spy = Spy::started();
    let router = router(&spy, StreamSettings::default());
    let path = format!(
        "/v1/events/stream?query={}",
        encoded(r#"{"options": {"from_primary": true}}"#)
    );
    let values = [
        HeaderValue::from_static("not-a-sequence"),
        HeaderValue::from_static("-1"),
        HeaderValue::from_static("1.5"),
        HeaderValue::from_static("9223372036854775808"),
        HeaderValue::from_bytes(b"7\xff").unwrap(),
    ];
    for value in values {
        let opened = open(&router, &path, Some(value.clone())).await;
        assert_eq!(
            refusal(opened, "invalid_request").await,
            "invalid Last-Event-ID",
            "{value:?}"
        );
    }
    assert!(spy.queries().is_empty());
}

#[tokio::test]
async fn given_a_query_string_that_cannot_be_read_then_it_is_refused_before_any_query() {
    let spy = Spy::started();
    let router = router(&spy, StreamSettings::default());
    let empty = encoded("{}");
    let paths = [
        "/v1/events/stream".to_owned(),
        "/v1/events/stream?".to_owned(),
        "/v1/events/stream?other=1".to_owned(),
        "/v1/events/stream?queries=%7B%7D".to_owned(),
        format!("/v1/events/stream?query={empty}&query={empty}"),
        format!("/v1/events/stream?query={empty};x=1"),
        format!("/v1/events/stream?query={empty}&x=a;b"),
        format!("/v1/events/stream?query={empty}&x=%zz"),
        format!("/v1/events/stream?query={empty}&x=%+9"),
        format!("/v1/events/stream?%zz=1&query={empty}"),
        "/v1/events/stream?query=%7B%+9%7D".to_owned(),
        "/v1/events/stream?query=%7B%7D%zz".to_owned(),
        "/v1/events/stream?query=%7B%7D%4".to_owned(),
        "/v1/events/stream?query=%7B%7D%".to_owned(),
        "/v1/events/stream?query=%7B%+1%7D".to_owned(),
        "/v1/events/stream?q%zzuery=%7B%7D".to_owned(),
        format!("/v1/events/stream?query={}", encoded("{")),
        format!("/v1/events/stream?query={}", encoded(r#"{"stream": true}"#)),
        format!(
            "/v1/events/stream?query={}",
            encoded(r#"{"options": {"since_sequence": 1.0}}"#)
        ),
    ];
    for path in paths {
        let message = refusal(open(&router, &path, None).await, "invalid_request").await;
        assert!(!message.is_empty(), "{path}");
    }
    let too_many = vec![r#"{"namespace": "quotes"}"#; 65].join(",");
    let opened = stream(&router, &format!(r#"{{"filters": [{too_many}]}}"#), None).await;
    let message = refusal(opened, "invalid_request").await;
    assert!(message.contains("65 filters"), "{message}");
    assert!(spy.queries().is_empty());
}

#[tokio::test]
async fn given_options_the_store_refuses_on_a_live_query_then_they_are_refused_before_any_query() {
    let spy = Spy::started();
    let router = router(&spy, StreamSettings::default());
    let cases = [
        (
            r#"{"options": {"from_primary": true}}"#,
            "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader",
        ),
        (
            r#"{"options": {"at_least_sequence": 1}}"#,
            "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused",
        ),
        (
            r#"{"options": {"from_now": true, "latest_n": 1}}"#,
            "start selectors cannot be combined",
        ),
        (
            r#"{"options": {"to_sequence": 0}}"#,
            "QueryOptions.ToSequence must be 1 or above; it is 0",
        ),
    ];
    for (query, want) in cases {
        let message = refusal(stream(&router, query, None).await, "invalid_query_options").await;
        assert_eq!(message, want, "{query}");
    }
    let resumed = stream(&router, r#"{"options": {"from_primary": true}}"#, Some("1")).await;
    assert_eq!(refusal(resumed, "invalid_query_options").await, cases[0].1);
    assert!(spy.queries().is_empty());
}

#[tokio::test]
async fn given_conflicting_start_selectors_and_a_last_event_id_then_the_resume_replaces_them() {
    let spy = Spy::started();
    around_another_owner(&spy).await;
    let query =
        r#"{"options": {"from_now": true, "since_sequence": 2, "latest_n": 1, "to_sequence": 2}}"#;

    let mut opened = stream(&router(&spy, StreamSettings::default()), query, Some("1")).await;

    assert_eq!(opened.status, StatusCode::OK);
    assert_eq!(opened.frame().await.as_deref(), Some("id: 1\n\n"));
    assert!(opened.frame().await.unwrap().starts_with("id: 2\n"));
    let queries = spy.queries();
    assert_eq!(queries[0].start, Start::AfterSeq(seq(1)));
    assert_eq!(queries[0].to_seq, Some(seq(2)));
}

#[tokio::test]
async fn given_a_query_parameter_then_it_is_read_as_go_reads_a_query_string() {
    let spy = Spy::started();
    let router = router(&spy, StreamSettings::default());
    let plus = encoded(r#"{"filters": [{"namespace": "a+b"}]}"#);
    let paths = [
        format!("/v1/events/stream?other=1&&query={plus}&other=2"),
        "/v1/events/stream?query=%7b%22filters%22:[%7B%22namespace%22:%22a+b%22%7D]%7D".to_owned(),
        "/v1/events/stream?%71uery=+%7B+%7D+".to_owned(),
        format!(
            "/v1/events/stream?query={}",
            encoded(r#"{"filters": [{"namespace": "a=b"}]}"#).replace("%3D", "=")
        ),
        "/v1/events/stream?query".to_owned(),
    ];
    let mut statuses = Vec::new();
    for path in &paths {
        statuses.push(open(&router, path, None).await.status);
    }
    assert_eq!(statuses[..4], [StatusCode::OK; 4]);
    assert_eq!(statuses[4], StatusCode::BAD_REQUEST);
    let namespaces: Vec<Option<String>> = spy
        .filters()
        .into_iter()
        .map(|filters| filters.first().and_then(|filter| filter.namespace.clone()))
        .collect();
    let want = [Some("a+b"), Some("a b"), None, Some("a=b")].map(|name| name.map(str::to_owned));
    assert_eq!(namespaces, want);
}

#[tokio::test]
async fn given_another_method_on_the_stream_path_then_it_is_not_found() {
    let spy = Arc::new(Spy::default());
    let router = router(&spy, StreamSettings::default());
    let request = http::Request::post("/v1/events/stream")
        .body(axum::body::Body::empty())
        .unwrap();
    let response = tower::ServiceExt::oneshot(router, request).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn given_head_or_put_on_the_stream_path_then_it_is_not_found_before_any_query() {
    let spy = Spy::started();
    let router = router(&spy, StreamSettings::default());
    let path = format!(
        "/v1/events/stream?query={}",
        encoded(r#"{"options": {"from_now": true}}"#)
    );
    for method in [http::Method::HEAD, http::Method::PUT] {
        let request = http::Request::builder()
            .method(method.clone())
            .uri(&path)
            .body(axum::body::Body::empty())
            .unwrap();
        let response = tower::ServiceExt::oneshot(router.clone(), request)
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method}");
    }
    assert!(spy.queries().is_empty());
}

#[tokio::test]
async fn given_every_start_selector_and_a_last_event_id_then_each_is_replaced() {
    let spy = Spy::started();
    around_another_owner(&spy).await;
    let query = r#"{"options": {"since_sequence": 2, "from_time": "2020-01-01T00:00:00Z",
        "from_interval_ms": 1000, "from_now": true,
        "from_latest_schema_type": "quote_received_v1", "latest_n": 5000000000}}"#;

    let mut opened = stream(&router(&spy, StreamSettings::default()), query, Some("1")).await;

    assert_eq!(opened.status, StatusCode::OK);
    assert_eq!(opened.frame().await.as_deref(), Some("id: 1\n\n"));
    let starts: Vec<Start> = spy
        .queries()
        .into_iter()
        .map(|options| options.start)
        .collect();
    assert_eq!(starts, [Start::AfterSeq(seq(1))]);
}

#[tokio::test]
async fn given_an_escaped_semicolon_in_the_query_then_it_is_part_of_the_value() {
    let spy = Spy::started();
    let router = router(&spy, StreamSettings::default());
    let query = encoded(r#"{"filters": [{"namespace": "a;b"}]}"#);
    assert!(query.contains("%3B"), "{query}");

    let opened = open(&router, &format!("/v1/events/stream?query={query}"), None).await;

    assert_eq!(opened.status, StatusCode::OK);
    let namespace = spy.filters()[0][0].namespace.clone();
    assert_eq!(namespace.as_deref(), Some("a;b"));
}

#[tokio::test]
async fn given_a_start_above_the_protocols_highest_sequence_then_it_is_refused() {
    let spy = Spy::started();
    let router = router(&spy, StreamSettings::default());
    let above = (gotoes_protocol::MAX_SEQUENCE + 1).to_string();
    let since = format!(r#"{{"options": {{"since_sequence": {above}}}}}"#);

    let message = refusal(stream(&router, &since, None).await, "invalid_request").await;
    assert!(message.contains(&above), "{message}");
    let message = refusal(stream(&router, "{}", Some(&above)).await, "invalid_request").await;
    assert!(message.contains(&above), "{message}");
    assert!(spy.queries().is_empty());

    let highest = gotoes_protocol::MAX_SEQUENCE.to_string();
    let mut opened = stream(&router, "{}", Some(&highest)).await;
    assert_eq!(opened.frame().await, Some(format!("id: {highest}\n\n")));
}

#[tokio::test]
async fn given_an_invalid_last_event_id_then_it_is_refused_before_the_query_string_is_read() {
    let spy = Spy::started();
    let router = router(&spy, StreamSettings::default());
    let header = Some(HeaderValue::from_static("x"));
    let opened = open(&router, "/v1/events/stream", header).await;
    assert_eq!(
        refusal(opened, "invalid_request").await,
        "invalid Last-Event-ID"
    );
}

#[tokio::test]
async fn given_a_store_that_does_not_answer_then_the_maximum_duration_bounds_the_reads_before_the_200()
 {
    let settings = StreamSettings::default().with_max_connection_duration(
        crate::NonZeroDuration::new(std::time::Duration::from_millis(50)).unwrap(),
    );
    let router = router(&Arc::new(super::support_tests::Stalled), settings);
    for query in ["{}", r#"{"options": {"from_now": true}}"#] {
        let opened = stream(&router, query, None).await;
        assert_eq!(opened.status, StatusCode::INTERNAL_SERVER_ERROR);
        let body = opened.error_body().await;
        assert_eq!(body["error"]["kind"], "internal", "{body}");
    }
}
