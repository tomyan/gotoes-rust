//! `POST /v1/events`, `POST /v1/events/batch`, the wait and health on an
//! authorised server: the event stored with the grant's owner and
//! namespace and the resolved origin, and the refusals. Ported from Go's
//! `authorise/client_write_test.go` and `client_test.go` at `d9c89c7`,
//! through the routes (`PROTOCOL.md` section 3).

use std::convert::Infallible;
use std::future::ready;
use std::sync::{Arc, Mutex};

use gotoes::{EventStore, Origin};
use gotoes_authorise::{WriteGrant, WriteIntent, origin_fn, write_scope_fn};
use gotoes_memorystore::MemoryStore;
use http::{Method, StatusCode};

use super::authorised_support_tests::{
    Denied, FeedOrigin, OwnScope, authorised_router, own_router, send_as,
};
use super::support_tests::{Answer, seq};
use crate::authorisation::{BATCH_REFUSED, UNAUTHENTICATED};

/// An append of a carrier's quote, with the owner and namespace a caller
/// might try to give.
fn quote_json(id: &str, owner: Option<&str>, namespace: Option<&str>) -> String {
    let owner = owner.map_or(String::new(), |owner| format!(r#""owner": "{owner}","#));
    let namespace = namespace.map_or(String::new(), |namespace| {
        format!(r#""namespace": "{namespace}","#)
    });
    format!(
        r#"{{"id": "{id}", {owner} {namespace} "aggregate_type": "delivery", "aggregate_id": "delivery-1",
            "schema_type": "quote_received_v1", "data": {{"carrier": "north", "price": "12.50"}}}}"#
    )
}

async fn append(router: &axum::Router, carrier: Option<&str>, body: String) -> Answer {
    send_as(router, Method::POST, "/v1/events", carrier, body).await
}

/// The router whose write grant is `grant` and whose origin is `origin`.
fn granting(store: &Arc<MemoryStore>, grant: WriteGrant, origin: Origin) -> axum::Router {
    let (_, read) = own_router(store);
    authorised_router(
        store,
        read,
        write_scope_fn(move |_: &String, _| ready(Ok::<_, Infallible>(grant.clone()))),
        origin_fn(move |_: &String| ready(Ok::<_, Infallible>(origin.clone()))),
    )
}

// Go: TestClient_GivenResolvedOrigin_WhenAppending_ThenPersistsActorAndOptionalAgent.
#[tokio::test]
async fn given_a_resolved_origin_when_appending_then_its_actor_and_agent_are_stored() {
    let origins = [
        Origin::new("user:123").with_agent("device:456"),
        Origin::new("service:billing"),
    ];
    for origin in origins {
        let store = Arc::new(MemoryStore::new());
        let grant = WriteGrant::new("scope-a").expect("a scope");
        let router = granting(&store, grant, origin.clone());
        let answer = append(&router, Some("north"), quote_json("quote-1", None, None)).await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
        let stored = store.event_by_seq(seq(1)).await.expect("stored");
        assert_eq!(stored.metadata.origin, origin);
    }
}

// Go: TestClient_GivenCallerSuppliedAuthority_WhenAppending_ThenOverwritesOwnerOriginAndNamespace.
#[tokio::test]
async fn given_an_owner_and_namespace_in_the_request_when_appending_then_the_grant_and_origin_replace_them()
 {
    let store = Arc::new(MemoryStore::new());
    let origin = Origin::new("user:authorised").with_agent("device:authorised");
    let grant = WriteGrant::new("scope-authorised")
        .expect("a scope")
        .with_namespace("namespace-authorised");
    let router = granting(&store, grant, origin.clone());
    let body = quote_json("quote-1", Some("scope-spoofed"), Some("namespace-spoofed"));
    let answer = append(&router, Some("north"), body).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    let stored = store.event_by_seq(seq(1)).await.expect("stored");
    assert_eq!(stored.metadata.owner, "scope-authorised");
    assert_eq!(stored.metadata.namespace, "namespace-authorised");
    assert_eq!(stored.metadata.origin, origin);
}

// Go: TestClient_GivenGrantWithoutNamespace_WhenAppending_ThenRetainsAuthorisedRequestedNamespace.
#[tokio::test]
async fn given_a_grant_without_a_namespace_when_appending_then_the_requested_namespace_is_kept() {
    let store = Arc::new(MemoryStore::new());
    let grant = WriteGrant::new("scope-a").expect("a scope");
    let router = granting(&store, grant, Origin::new("user:123"));
    let body = quote_json("quote-1", None, Some("namespace-authorised-by-resolver"));
    let answer = append(&router, Some("north"), body).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    let stored = store.event_by_seq(seq(1)).await.expect("stored");
    assert_eq!(
        stored.metadata.namespace,
        "namespace-authorised-by-resolver"
    );
    assert_eq!(stored.metadata.owner, "scope-a");
}

// Go: TestClient_GivenOriginWithoutActor_WhenAppending_ThenRejectsWithoutStoringEvent.
#[tokio::test]
async fn given_an_origin_without_an_actor_when_appending_then_it_is_refused_and_nothing_is_stored()
{
    let store = Arc::new(MemoryStore::new());
    let grant = WriteGrant::new("scope-a").expect("a scope");
    let router = granting(&store, grant, Origin::new("").with_agent("device:456"));
    let answer = append(&router, Some("north"), quote_json("quote-1", None, None)).await;
    let error = answer.error("forbidden", StatusCode::FORBIDDEN);
    assert_eq!(
        error["message"],
        "origin resolution failed: origin actor is required"
    );
    assert!(
        store.event_by_seq(seq(1)).await.is_err(),
        "nothing is stored"
    );
}

// Go: TestClient_GivenDuplicateKeyWithDifferentResolvedOrigin_WhenAppending_ThenReturnsOriginalSequenceAndOrigin.
#[tokio::test]
async fn given_a_repeated_id_with_another_origin_when_appending_then_the_original_sequence_and_origin_stand()
 {
    let store = Arc::new(MemoryStore::new());
    let origins = Arc::new(Mutex::new(vec![
        Origin::new("user:second"),
        Origin::new("user:first"),
    ]));
    let (_, read) = own_router(&store);
    let router = authorised_router(
        &store,
        read,
        OwnScope,
        origin_fn(move |_: &String| {
            let origin = origins
                .lock()
                .expect("not poisoned")
                .pop()
                .expect("an origin");
            ready(Ok::<_, Infallible>(origin))
        }),
    );
    let first = append(
        &router,
        Some("scope-a"),
        quote_json("same-quote", None, None),
    )
    .await;
    assert_eq!(first.json()["seq"], 1, "{}", first.text());
    let second = append(
        &router,
        Some("scope-a"),
        quote_json("same-quote", None, None),
    )
    .await;
    let error = second.error("event_already_exists", StatusCode::CONFLICT);
    assert_eq!(error["sequence"], 1);
    let stored = store.event_by_seq(seq(1)).await.expect("stored");
    assert_eq!(stored.metadata.origin, Origin::new("user:first"));
    assert!(
        store.event_by_seq(seq(2)).await.is_err(),
        "one event is stored"
    );
}

// Go: TestClient_GivenReadGrantForOwnerScope_WhenOriginDiffers_ThenEventRemainsVisible.
#[tokio::test]
async fn given_an_origin_unrelated_to_the_scope_when_reading_the_appended_event_then_it_is_visible()
{
    let store = Arc::new(MemoryStore::new());
    let (router, _) = own_router(&store);
    let answer = append(&router, Some("north"), quote_json("quote-1", None, None)).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    let read = send_as(&router, Method::GET, "/v1/events/1", Some("north"), "").await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.text());
    let event = read.json();
    assert_eq!(event["metadata"]["owner"], "north");
    assert_eq!(event["metadata"]["origin"]["actor"], "carrier:north");
}

// Go: TestClient_GivenAppendRequest_WhenResolvingWriteScope_ThenSuppliesWriteIntent.
#[tokio::test]
async fn given_an_append_when_resolving_the_write_scope_then_the_intent_is_the_requests_routing() {
    let store = Arc::new(MemoryStore::new());
    let intents = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&intents);
    let (_, read) = own_router(&store);
    let router = authorised_router(
        &store,
        read,
        write_scope_fn(move |carrier: &String, intent: WriteIntent| {
            seen.lock().expect("not poisoned").push(intent);
            ready(WriteGrant::new(carrier.clone()))
        }),
        FeedOrigin,
    );
    let body = quote_json("quote-1", None, Some("namespace-requested"));
    let answer = append(&router, Some("north"), body).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    let want = WriteIntent::new("delivery", "delivery-1").with_namespace("namespace-requested");
    assert_eq!(*intents.lock().expect("not poisoned"), [want]);
}

#[tokio::test]
async fn given_a_write_scope_or_origin_resolver_that_fails_when_appending_then_it_is_refused_with_its_text()
 {
    let store = Arc::new(MemoryStore::new());
    let (_, read) = own_router(&store);
    let refuse_scope = write_scope_fn(|_: &String, _| {
        ready(Err::<WriteGrant, _>(Denied("no quotes from this carrier")))
    });
    let router = authorised_router(&store, read.clone(), refuse_scope, FeedOrigin);
    let answer = append(&router, Some("north"), quote_json("quote-1", None, None)).await;
    let error = answer.error("forbidden", StatusCode::FORBIDDEN);
    assert_eq!(
        error["message"],
        "write authorisation failed: no quotes from this carrier"
    );

    let refuse_origin = origin_fn(|_: &String| ready(Err::<Origin, _>(Denied("no device"))));
    let router = authorised_router(&store, read, OwnScope, refuse_origin);
    let answer = append(&router, Some("north"), quote_json("quote-1", None, None)).await;
    let error = answer.error("forbidden", StatusCode::FORBIDDEN);
    assert_eq!(error["message"], "origin resolution failed: no device");
    assert!(
        store.event_by_seq(seq(1)).await.is_err(),
        "nothing is stored"
    );
}

#[tokio::test]
async fn given_an_empty_scope_when_appending_then_it_is_refused_with_gos_text() {
    let store = Arc::new(MemoryStore::new());
    let (_, read) = own_router(&store);
    let empty = write_scope_fn(|_: &String, _| ready(WriteGrant::new("")));
    let router = authorised_router(&store, read, empty, FeedOrigin);
    let answer = append(&router, Some("north"), quote_json("quote-1", None, None)).await;
    let error = answer.error("forbidden", StatusCode::FORBIDDEN);
    assert_eq!(
        error["message"],
        "write authorisation failed: scope is required"
    );
}

// Go: TestClient_GivenBatchAppend_WhenCalled_ThenRefusedToPreventAuthorisationBypass.
#[tokio::test]
async fn given_a_batch_when_appending_then_it_is_refused_before_its_body_is_read() {
    let store = Arc::new(MemoryStore::new());
    let (router, _) = own_router(&store);
    let batch = format!(r#"{{"events": [{}]}}"#, quote_json("quote-1", None, None));
    for body in [batch, "not json".to_owned()] {
        let answer = send_as(
            &router,
            Method::POST,
            "/v1/events/batch",
            Some("north"),
            body,
        )
        .await;
        let error = answer.error("forbidden", StatusCode::FORBIDDEN);
        assert_eq!(error["message"], BATCH_REFUSED);
    }
    let answer = send_as(&router, Method::POST, "/v1/events/batch", None, "not json").await;
    let error = answer.error("unauthenticated", StatusCode::UNAUTHORIZED);
    assert_eq!(error["message"], UNAUTHENTICATED);
    assert!(
        store.event_by_seq(seq(1)).await.is_err(),
        "nothing is stored"
    );
}

#[tokio::test]
async fn given_no_caller_when_appending_then_it_is_refused_before_the_body_is_read() {
    let store = Arc::new(MemoryStore::new());
    let (router, read) = own_router(&store);
    for body in [quote_json("quote-1", None, None), "not json".to_owned()] {
        let answer = append(&router, None, body).await;
        let error = answer.error("unauthenticated", StatusCode::UNAUTHORIZED);
        assert_eq!(error["message"], UNAUTHENTICATED);
    }
    let not_bearer = send_as(
        &router,
        Method::POST,
        "/v1/events",
        Some(""),
        quote_json("quote-1", None, None),
    )
    .await;
    not_bearer.error("unauthenticated", StatusCode::UNAUTHORIZED);
    assert!(
        store.event_by_seq(seq(1)).await.is_err(),
        "nothing is stored"
    );
    assert_eq!(read.resolutions(), 0);
}

// Go: TestClient_GivenAppendAndWait_WhenCalled_ThenAppendsAuthoritativelyAndWaits.
#[tokio::test]
async fn given_an_append_when_waiting_for_its_sequence_then_the_wait_returns_and_needs_a_caller() {
    let store = Arc::new(MemoryStore::new());
    let (router, read) = own_router(&store);
    let answer = append(&router, Some("north"), quote_json("quote-1", None, None)).await;
    assert_eq!(answer.json()["seq"], 1, "{}", answer.text());
    let waited = send_as(&router, Method::GET, "/v1/events/wait/1", Some("north"), "").await;
    assert_eq!(waited.status, StatusCode::NO_CONTENT, "{}", waited.text());
    let other = send_as(&router, Method::GET, "/v1/events/wait/1", Some("south"), "").await;
    assert_eq!(
        other.status,
        StatusCode::NO_CONTENT,
        "the wait reads no scope, as Go's"
    );
    let unknown = send_as(&router, Method::GET, "/v1/events/wait/x", None, "").await;
    unknown.error("unauthenticated", StatusCode::UNAUTHORIZED);
    assert_eq!(read.resolutions(), 0, "the wait resolves no read scope");
}

#[tokio::test]
async fn given_no_caller_when_asking_for_health_then_it_is_answered() {
    let store = Arc::new(MemoryStore::new());
    let (router, _) = own_router(&store);
    let answer = send_as(&router, Method::GET, "/v1/health", None, "").await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.json()["state"], "ok");
}
