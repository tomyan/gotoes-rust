//! `POST /v1/events/query` and `GET /v1/events/{seq}` on an authorised
//! server: the caller's read scope narrowed by the request's filters, its
//! filter/map applied, and the refusals. Ported from Go's
//! `sse/handler_authorisation_test.go`, `authorise/client_test.go` and
//! `authorise/filter_map_test.go` at `d9c89c7`, through the routes
//! (`PROTOCOL.md` section 3, section 9).

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use gotoes::{Filter, Owners};
use gotoes_authorise::{ClientFilters, ReadGrant};
use http::{Method, StatusCode};
use serde_json::Value;

use super::authorised_support_tests::{
    FeedOrigin, Granting, OwnMapped, OwnScope, REDACTED, Redacting, Refusing, authorised_router,
    own_router, send_as,
};
use super::stream::support_tests::{Spy, Spying};
use super::support_tests::Answer;
use crate::authorisation::UNAUTHENTICATED;

/// The router over `store` whose read scope is `filters`.
fn granting(store: &Arc<Spy>, filters: Vec<Filter>) -> axum::Router {
    authorised_router(store, Granting(filters), OwnScope, FeedOrigin)
}

/// The router over `store` with the carrier's own events through
/// `filter_map`.
fn mapped(store: &Arc<Spy>, filter_map: Redacting) -> axum::Router {
    let resolved = Arc::new(AtomicUsize::new(0));
    authorised_router(
        store,
        OwnMapped {
            filter_map,
            resolved,
        },
        OwnScope,
        FeedOrigin,
    )
}

async fn query(router: &axum::Router, carrier: Option<&str>, body: &str) -> Answer {
    send_as(
        router,
        Method::POST,
        "/v1/events/query",
        carrier,
        body.to_owned(),
    )
    .await
}

/// The JSON lines of a query's response after its start line, which must
/// be first (slice Q2).
fn lines(answer: &Answer) -> Vec<Value> {
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    let mut lines: Vec<Value> = answer
        .text()
        .lines()
        .map(|line| serde_json::from_str(line).expect("a JSON line"))
        .collect();
    assert!(
        lines
            .first()
            .is_some_and(|line| line.get("start").is_some()),
        "{}",
        answer.text()
    );
    lines.remove(0);
    lines
}

/// The sequences of a query's event lines.
fn seqs(answer: &Answer) -> Vec<i64> {
    lines(answer)
        .iter()
        .filter_map(|line| line["event"]["metadata"]["seq"].as_i64())
        .collect()
}

fn owned(owners: &[&str]) -> Filter {
    let owners = owners.iter().map(|owner| (*owner).to_owned()).collect();
    Filter::default().with_owners(Owners::Only(owners))
}

// Go: TestHandler_GivenInvalidReadGrant_WhenSubscriberConnects_ThenRejectsBeforeQuery
// and TestClient_GivenInvalidGrant_WhenQuerying_ThenReturnsErrorWithoutCallingRawStore,
// whose grants a resolver cannot build: it returns `ReadGrant::try_from`'s
// refusal, which the route answers 403.
#[tokio::test]
async fn given_a_grant_go_refuses_when_querying_then_it_is_refused_without_a_query() {
    let grants = [
        ("empty filters", vec![]),
        (
            "empty owners",
            vec![Filter::default().with_namespace("tests")],
        ),
        ("empty owner value", vec![owned(&[""])]),
        ("wildcard owner", vec![owned(&["*"])]),
        (
            "wildcard alongside concrete owner",
            vec![owned(&["owner-a", "*"])],
        ),
        (
            "invalid branch alongside valid branch",
            vec![
                owned(&["owner-a"]),
                Filter::default().with_namespace("tests"),
            ],
        ),
    ];
    for (name, filters) in grants {
        let store = Spy::started();
        let refusal = ReadGrant::try_from(filters.clone()).expect_err(name);
        let answer = query(&granting(&store, filters), Some("north"), "{}").await;
        let error = answer.error("forbidden", StatusCode::FORBIDDEN);
        assert_eq!(
            error["message"],
            format!("read authorisation failed: {refusal}"),
            "{name}"
        );
        assert!(store.queries().is_empty(), "{name}: the store was queried");
    }
}

// Go: the "resolver denial" case of the test above, and
// TestClient_GivenResolverError_WhenQuerying_ThenSurfacesErrorWithoutCallingRawStore.
#[tokio::test]
async fn given_a_resolver_that_refuses_when_querying_then_its_text_is_answered_without_a_query() {
    let store = Spy::started();
    let router = authorised_router(
        &store,
        Refusing("subscriber is not permitted"),
        OwnScope,
        FeedOrigin,
    );
    let answer = query(&router, Some("north"), "{}").await;
    let error = answer.error("forbidden", StatusCode::FORBIDDEN);
    assert_eq!(
        error["message"],
        "read authorisation failed: subscriber is not permitted"
    );
    assert!(store.queries().is_empty());
}

// Go: TestHandler_GivenUnauthenticatedRequest_WhenSubscriberConnects_ThenRejectsBeforeResolvingScopeOrQuerying,
// through the query route; the request is not read either.
#[tokio::test]
async fn given_no_caller_when_querying_then_it_is_refused_before_the_scope_or_the_request() {
    let store = Spy::started();
    let (router, read) = own_router(&store);
    for body in ["{}", "not json"] {
        let answer = query(&router, None, body).await;
        let error = answer.error("unauthenticated", StatusCode::UNAUTHORIZED);
        assert_eq!(error["message"], UNAUTHENTICATED);
    }
    assert_eq!(read.resolutions(), 0);
    assert!(store.queries().is_empty());
}

// Go: TestHandler_GivenOwnerScopedGrant_WhenSharedStoreStreams_ThenOnlyGrantedOwnerIsDelivered,
// through the query route.
#[tokio::test]
async fn given_an_owner_scoped_grant_when_querying_a_shared_store_then_only_its_events_are_read() {
    let store = Spy::started();
    let north_one = store.quote("north", "a-one").await;
    store.quote("south", "b-one").await;
    let north_two = store.quote("north", "a-two").await;
    let (router, _) = own_router(&store);
    let answer = query(&router, Some("north"), "{}").await;
    assert_eq!(seqs(&answer), [north_one.get(), north_two.get()]);
    assert!(!answer.text().contains("b-one"), "{}", answer.text());
}

// Go: TestClient_GivenGrantAndClientFilters_WhenQuerying_ThenIntersectsEveryORBranch:
// the store is queried with the intersection, as `ReadGrant::narrow` makes it.
#[tokio::test]
async fn given_a_grant_and_the_requests_filters_when_querying_then_the_store_reads_their_intersection()
 {
    let store = Spy::started();
    let grant = vec![
        owned(&["north"]).with_namespace("quotes"),
        owned(&["north", "south"]).with_schema_types(["quote_received_v1", "quote_withdrawn_v1"]),
    ];
    let request =
        r#"{"filters": [{"schema_types": ["quote_received_v1"]}, {"aggregate_type": "delivery"}]}"#;
    let answer = query(&granting(&store, grant.clone()), Some("north"), request).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    let asked = ClientFilters::try_from(vec![
        Filter::default().with_schema_types(["quote_received_v1"]),
        Filter::default().with_aggregate_type("delivery"),
    ])
    .expect("client filters");
    let effective = ReadGrant::try_from(grant)
        .expect("a grant")
        .narrow(&asked)
        .expect("narrowed");
    assert_eq!(store.filters(), [effective.filters().to_vec()]);
}

#[tokio::test]
async fn given_a_request_filter_naming_owners_or_an_empty_intersection_when_querying_then_it_is_refused()
 {
    let store = Spy::started();
    let router = granting(&store, vec![owned(&["north"]).with_namespace("quotes")]);
    let named = query(
        &router,
        Some("north"),
        r#"{"filters": [{"owners": ["north"]}]}"#,
    )
    .await;
    let error = named.error("forbidden", StatusCode::FORBIDDEN);
    let message = error["message"].as_str().expect("text");
    assert!(
        message.starts_with("read authorisation failed: "),
        "{message}"
    );
    let disjoint = query(
        &router,
        Some("north"),
        r#"{"filters": [{"namespace": "invoices"}]}"#,
    )
    .await;
    let error = disjoint.error("forbidden", StatusCode::FORBIDDEN);
    assert_eq!(
        error["message"],
        "read authorisation failed: read filter intersection is empty"
    );
    assert!(store.queries().is_empty());
}

// Go: TestHandler_GivenOverCapGrantOrNarrowing_WhenSubscriberConnects_ThenReturnsHTTPErrorBeforeStreaming,
// through the query route: the grant over a limit is 403, and the
// request's filters over a limit are 400 (`PROTOCOL.md` section 3).
#[tokio::test]
async fn given_a_grant_or_request_over_the_filter_limits_when_querying_then_it_is_refused_without_a_query()
 {
    let store = Spy::started();
    let branches = vec![owned(&["north"]); ReadGrant::MAX_BRANCHES + 1];
    let answer = query(&granting(&store, branches), Some("north"), "{}").await;
    let error = answer.error("forbidden", StatusCode::FORBIDDEN);
    assert_eq!(
        error["message"],
        "read authorisation failed: read grant has 65 branches; limit is 64"
    );
    let values = vec!["schema"; ReadGrant::MAX_SELECTOR_VALUES + 1];
    let answer = query(
        &granting(
            &store,
            vec![owned(&["north"]).with_schema_types(values.clone())],
        ),
        Some("north"),
        "{}",
    )
    .await;
    answer.error("forbidden", StatusCode::FORBIDDEN);

    let (router, read) = own_router(&store);
    let filter = r#"{"schema_types": ["schema"]}"#;
    let many = format!(
        r#"{{"filters": [{}]}}"#,
        vec![filter; ReadGrant::MAX_BRANCHES + 1].join(",")
    );
    query(&router, Some("north"), &many)
        .await
        .error("invalid_request", StatusCode::BAD_REQUEST);
    let wide = serde_json::json!({"filters": [{"schema_types": values}]}).to_string();
    query(&router, Some("north"), &wide)
        .await
        .error("invalid_request", StatusCode::BAD_REQUEST);
    assert_eq!(
        read.resolutions(),
        0,
        "the request's limits are checked before the scope"
    );
    assert!(store.queries().is_empty());
}

// Go: TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent,
// TestClient_GivenFilterMapTransformation_WhenReading_ThenDeliversChangedDataWithOriginalMetadata
// and TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData.
#[tokio::test]
async fn given_a_filter_map_when_querying_then_left_out_events_are_skipped_and_the_rest_carry_its_data()
 {
    let store = Spy::started();
    for carrier in ["private-one", "private-two", "private-three"] {
        store.quote("north", carrier).await;
    }
    let router = mapped(
        &store,
        Redacting {
            drop: Some(2),
            fail: None,
        },
    );
    let answer = query(&router, Some("north"), "{}").await;
    assert_eq!(seqs(&answer), [1, 3]);
    assert!(!answer.text().contains("private"), "{}", answer.text());
    let lines = lines(&answer);
    let redacted: Value = serde_json::from_str(REDACTED).expect("JSON");
    assert_eq!(lines[0]["event"]["data"], redacted);
    assert_eq!(lines[0]["event"]["metadata"]["owner"], "north");
    assert_eq!(
        lines[0]["event"]["metadata"]["schema_type"],
        "quote_received_v1"
    );
    assert_eq!(lines[2], serde_json::json!({"done": true}));
}

// Go: TestClient_GivenFilterMapError_WhenReading_ThenTerminatesWithCallbackError.
#[tokio::test]
async fn given_a_filter_map_that_fails_when_querying_then_the_read_ends_with_its_error() {
    let store = Spy::started();
    for carrier in ["one", "two", "three"] {
        store.quote("north", carrier).await;
    }
    let router = mapped(
        &store,
        Redacting {
            drop: None,
            fail: Some(2),
        },
    );
    let answer = query(&router, Some("north"), "{}").await;
    let lines = lines(&answer);
    assert_eq!(lines.len(), 2, "{}", answer.text());
    assert_eq!(lines[0]["event"]["metadata"]["seq"], 1);
    assert_eq!(lines[1]["error"]["kind"], "internal");
    assert_eq!(
        lines[1]["error"]["message"],
        "event filter/map failed: the quote cannot be shown"
    );
    assert_eq!(store.dropped(), 1, "the store's stream is dropped");
}

#[tokio::test]
async fn given_a_filter_map_that_fails_on_the_first_event_when_querying_then_the_error_is_the_answer()
 {
    let store = Spy::started();
    store.quote("north", "one").await;
    let router = mapped(
        &store,
        Redacting {
            drop: None,
            fail: Some(1),
        },
    );
    let answer = query(&router, Some("north"), "{}").await;
    let error = answer.error("internal", StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        error["message"],
        "event filter/map failed: the quote cannot be shown"
    );
}

// Go: TestClient_GivenOutOfScopeSequence_WhenGettingEventBySequence_ThenReturnsNotFound;
// section 9: an event outside the read scope is answered exactly as one
// that does not exist.
#[tokio::test]
async fn given_an_event_outside_the_scope_when_read_by_sequence_then_it_is_answered_as_a_missing_one()
 {
    let store = Spy::started();
    store.quote("north", "visible").await;
    store.quote("south", "private").await;
    store.quote("north", "left-out").await;
    let router = mapped(
        &store,
        Redacting {
            drop: Some(3),
            fail: None,
        },
    );
    let read = |path: &'static str| send_as(&router, Method::GET, path, Some("north"), "");
    let visible = read("/v1/events/1").await;
    assert_eq!(visible.status, StatusCode::OK, "{}", visible.text());
    assert_eq!(
        visible.json()["data"],
        serde_json::from_str::<Value>(REDACTED).expect("JSON")
    );
    for (path, sequence) in [
        ("/v1/events/2", 2),
        ("/v1/events/3", 3),
        ("/v1/events/4", 4),
    ] {
        let answer = read(path).await;
        let error = answer.error("event_not_found", StatusCode::NOT_FOUND);
        assert_eq!(error["sequence"], sequence);
        assert_eq!(
            error["message"],
            format!("event with sequence {sequence} not found")
        );
    }
}

#[tokio::test]
async fn given_a_sequence_below_one_or_no_caller_when_read_by_sequence_then_no_scope_is_resolved() {
    let store = Spy::started();
    let (router, read) = own_router(&store);
    let zero = send_as(&router, Method::GET, "/v1/events/0", Some("north"), "").await;
    let error = zero.error("event_not_found", StatusCode::NOT_FOUND);
    assert_eq!(error["message"], "event with sequence 0 not found");
    let anonymous = send_as(&router, Method::GET, "/v1/events/x", None, "").await;
    anonymous.error("unauthenticated", StatusCode::UNAUTHORIZED);
    assert_eq!(read.resolutions(), 0);
    let denied = authorised_router(&store, Refusing("no reads today"), OwnScope, FeedOrigin);
    let answer = send_as(&denied, Method::GET, "/v1/events/1", Some("north"), "").await;
    let error = answer.error("forbidden", StatusCode::FORBIDDEN);
    assert_eq!(
        error["message"],
        "read authorisation failed: no reads today"
    );
}

#[tokio::test]
async fn given_a_read_by_sequence_then_it_is_a_historical_read_from_the_primary_of_that_sequence() {
    let store = Spy::started();
    store.quote("north", "one").await;
    store.quote("north", "two").await;
    let (router, _) = own_router(&store);
    let answer = send_as(&router, Method::GET, "/v1/events/2", Some("north"), "").await;
    assert_eq!(answer.json()["metadata"]["seq"], 2, "{}", answer.text());
    let queries = store.queries();
    assert_eq!(queries.len(), 1);
    let options = &queries[0];
    assert_eq!(
        options.start,
        gotoes::Start::AfterSeq(super::support_tests::seq(1))
    );
    assert_eq!(options.to_seq, Some(super::support_tests::seq(2)));
    let read = gotoes::HistoricalRead::default().with_from_primary(true);
    assert_eq!(options.delivery, gotoes::Delivery::Historical(read));
    assert_eq!(store.filters(), [own_filters("north")]);
}

fn own_filters(carrier: &str) -> Vec<Filter> {
    vec![owned(&[carrier])]
}

// Go's `GetEventBySeq` checks the sequence of the event its read delivers
// (`authorise/client.go:155`): a store that answers the read with another
// event is answered as a missing one.
#[tokio::test]
async fn given_a_read_by_sequence_that_delivers_another_event_then_it_is_answered_as_a_missing_one()
{
    let store =
        super::scripted_tests::store(vec![Ok(super::scripted_tests::stream_event(7))], Vec::new());
    let router = authorised_router(&store, Granting(vec![owned(&["o"])]), OwnScope, FeedOrigin);
    let answer = send_as(&router, Method::GET, "/v1/events/8", Some("north"), "").await;
    let error = answer.error("event_not_found", StatusCode::NOT_FOUND);
    assert_eq!(error["sequence"], 8);
}
