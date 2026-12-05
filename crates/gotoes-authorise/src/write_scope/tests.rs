//! The write scope: the intent an append asks with, the grant the
//! application gives, and the parameters the boundary stores.

use gotoes::{ErasureConfig, EventParams, Origin, StoreError, StoreErrorKind};
use time::macros::datetime;

use super::{EmptyOriginActor, EmptyScope, WriteGrant, WriteIntent};

/// A carrier's quote as the caller sends it, with a namespace, an ID and
/// an erasure time, so that a test can see each field kept.
fn sent_quote() -> EventParams<&'static str> {
    EventParams::new("delivery", "delivery-1", "quote: 12.50")
        .with_namespace("quotes-requested")
        .with_id("quote-1")
        .with_erasure(ErasureConfig::at(datetime!(2026-12-01 12:00 UTC)))
}

fn granted(scope: &str) -> WriteGrant {
    WriteGrant::new(scope).expect("the test's scope is not empty")
}

#[test]
fn given_routing_fields_then_the_intent_holds_them_and_an_empty_one_is_none() {
    let intent = WriteIntent::new("delivery", "delivery-1")
        .with_namespace("quotes")
        .with_schema_type("quote_received_v1");
    assert_eq!(intent.namespace.as_deref(), Some("quotes"));
    assert_eq!(intent.aggregate_type, "delivery");
    assert_eq!(intent.aggregate_id, "delivery-1");
    assert_eq!(intent.schema_type.as_deref(), Some("quote_received_v1"));
    let emptied = intent.with_namespace("").with_schema_type("");
    assert_eq!(emptied, WriteIntent::new("delivery", "delivery-1"));
    assert_eq!(emptied.namespace, None);
    assert_eq!(emptied.schema_type, None);
}

// Go: TestClient_GivenAppendRequest_WhenResolvingWriteScope_ThenSuppliesWriteIntent
// (authorise/client_write_test.go): the resolver is handed the namespace,
// aggregate type and aggregate ID the caller sent, and no schema type.
#[test]
fn given_parameters_then_the_intent_is_their_namespace_aggregate_type_and_aggregate_id() {
    let intent = WriteIntent::from_params(&sent_quote());
    let want = WriteIntent::new("delivery", "delivery-1").with_namespace("quotes-requested");
    assert_eq!(intent, want);
    assert_eq!(intent.schema_type, None);
}

// Go hands the resolver "" for a namespace the caller did not send, and
// for one the caller sent as "".
#[test]
fn given_no_namespace_or_an_empty_one_then_the_intent_has_none() {
    let mut without = sent_quote();
    without.namespace = None;
    let mut empty = sent_quote();
    empty.namespace = Some(String::new());
    for params in [without, empty] {
        let intent = WriteIntent::from_params(&params);
        assert_eq!(intent.namespace, None, "{params:?}");
        assert_eq!(intent, WriteIntent::new("delivery", "delivery-1"));
    }
}

// Go: the scope check of Client.AddEvent (authorise/client.go:105-107),
// "write authorisation failed: scope is required"; the client writes the
// prefix.
#[test]
fn given_an_empty_scope_then_the_grant_is_refused_with_go_s_text() {
    assert_eq!(WriteGrant::new(""), Err(EmptyScope));
    assert_eq!(EmptyScope.to_string(), "scope is required");
    assert_eq!(EmptyScope.kind(), StoreErrorKind::Other);
    assert!(std::error::Error::source(&EmptyScope).is_none());
}

// Only the empty string is refused, as in Go.
#[test]
fn given_a_scope_that_is_not_empty_then_the_grant_holds_it_and_no_namespace() {
    for scope in ["carrier:north", " ", "*"] {
        let grant = WriteGrant::new(scope).expect("only the empty scope is refused");
        assert_eq!(grant.scope(), scope);
        assert_eq!(grant.namespace(), None);
    }
}

#[test]
fn given_a_namespace_then_the_grant_holds_it_and_an_empty_one_is_none() {
    let grant = granted("carrier:north").with_namespace("quotes");
    assert_eq!(grant.namespace(), Some("quotes"));
    assert_eq!(grant.scope(), "carrier:north");
    assert_eq!(grant.with_namespace(""), granted("carrier:north"));
}

// Go: TestClient_GivenCallerSuppliedAuthority_WhenAppending_ThenOverwritesOwnerOriginAndNamespace
// (authorise/client_write_test.go).
#[test]
fn given_a_caller_supplied_owner_origin_and_namespace_then_the_grant_s_replace_them() {
    let resolved = Origin::new("user:authorised").with_agent("device:authorised");
    let spoofed = sent_quote()
        .with_owner("scope-spoofed")
        .with_namespace("namespace-spoofed")
        .with_origin(Origin::new("user:spoofed").with_agent("device:spoofed"));
    let grant = granted("scope-authorised").with_namespace("namespace-authorised");
    let stored = grant.authorise(spoofed, resolved.clone());
    let want = sent_quote()
        .with_owner("scope-authorised")
        .with_namespace("namespace-authorised")
        .with_origin(resolved);
    assert_eq!(stored, Ok(want));
}

// Go: TestClient_GivenGrantWithoutNamespace_WhenAppending_ThenRetainsAuthorisedRequestedNamespace
// (authorise/client_write_test.go); and a caller that sent no namespace
// keeps none.
#[test]
fn given_a_grant_without_a_namespace_then_the_caller_s_namespace_is_kept() {
    let origin = Origin::new("user:123");
    let mut without = sent_quote();
    without.namespace = None;
    for params in [sent_quote(), without] {
        let stored = granted("scope-a").authorise(params.clone(), origin.clone());
        let want = params.with_owner("scope-a").with_origin(origin.clone());
        assert_eq!(stored, Ok(want));
    }
}

// Go: TestClient_GivenResolvedOrigin_WhenAppending_ThenPersistsActorAndOptionalAgent
// (authorise/client_write_test.go).
#[test]
fn given_a_resolved_origin_then_its_actor_and_optional_agent_are_stored() {
    let origins = [
        Origin::new("user:123").with_agent("device:456"),
        Origin::new("service:billing"),
    ];
    for origin in origins {
        let stored = granted("scope-a").authorise(sent_quote(), origin.clone());
        assert_eq!(stored.map(|params| params.origin), Ok(origin));
    }
}

// An agent written as Some("") is kept as given, as Go keeps "".
#[test]
fn given_an_origin_with_an_empty_agent_then_it_is_kept_as_given() {
    let mut origin = Origin::new("user:123");
    origin.agent = Some(String::new());
    let stored = granted("scope-a").authorise(sent_quote(), origin.clone());
    assert_eq!(stored.map(|params| params.origin), Ok(origin));
}

// Go: TestClient_GivenOriginWithoutActor_WhenAppending_ThenRejectsWithoutStoringEvent
// (authorise/client_write_test.go): "origin resolution failed: origin
// actor is required"; the client writes the prefix.
#[test]
fn given_an_origin_without_an_actor_then_the_append_is_refused_with_go_s_text() {
    let mut agent_only = Origin::new("");
    agent_only.agent = Some("device:456".to_owned());
    for origin in [agent_only, Origin::default()] {
        let refused = granted("scope-a").authorise(sent_quote(), origin);
        assert_eq!(refused, Err(EmptyOriginActor));
    }
    assert_eq!(EmptyOriginActor.to_string(), "origin actor is required");
    assert!(std::error::Error::source(&EmptyOriginActor).is_none());
}

// Go applies the grant's namespace whatever the caller sent
// (authorise/client.go:123-125), a namespace left out or sent as ""
// included.
#[test]
fn given_a_grant_with_a_namespace_then_it_is_stored_whatever_the_caller_sent() {
    let grant = granted("scope-a").with_namespace("quotes");
    for sent in [
        None,
        Some(String::new()),
        Some("quotes-requested".to_owned()),
    ] {
        let mut params = sent_quote();
        params.namespace = sent.clone();
        let stored = grant.authorise(params, Origin::new("user:123"));
        let namespace = stored.map(|params| params.namespace);
        assert_eq!(namespace, Ok(Some("quotes".to_owned())), "sent {sent:?}");
    }
}

// Go replaces the whole origin with the resolved one: an agent the caller
// sent is not kept when the resolved origin has none.
#[test]
fn given_a_resolved_origin_without_an_agent_then_the_caller_s_agent_is_not_kept() {
    let spoofed =
        sent_quote().with_origin(Origin::new("user:spoofed").with_agent("device:spoofed"));
    let stored = granted("scope-a").authorise(spoofed, Origin::new("service:billing"));
    let origin = stored.map(|params| params.origin);
    assert_eq!(origin, Ok(Origin::new("service:billing")));
    assert_eq!(origin.map(|origin| origin.agent), Ok(None));
}

// Only the empty actor is refused, as in Go: one of white space is kept as
// given.
#[test]
fn given_an_actor_of_white_space_then_it_is_stored_as_given() {
    let stored = granted("scope-a").authorise(sent_quote(), Origin::new(" "));
    assert_eq!(stored.map(|params| params.origin), Ok(Origin::new(" ")));
}

// Only the empty string is no value, as in Go: white space is a value.
#[test]
fn given_white_space_then_the_intent_and_the_grant_keep_it() {
    let intent = WriteIntent::new("delivery", "delivery-1")
        .with_namespace(" ")
        .with_schema_type(" ");
    assert_eq!(intent.namespace.as_deref(), Some(" "));
    assert_eq!(intent.schema_type.as_deref(), Some(" "));
    assert_eq!(
        granted("scope-a").with_namespace(" ").namespace(),
        Some(" ")
    );
    let mut params = sent_quote();
    params.namespace = Some(" ".to_owned());
    assert_eq!(
        WriteIntent::from_params(&params).namespace.as_deref(),
        Some(" ")
    );
}
