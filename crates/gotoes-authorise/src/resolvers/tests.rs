//! The resolver traits, and closures adapted to them.

use std::convert::Infallible;
use std::io;

use gotoes::{Filter, Origin, Owners};

use super::{
    OriginResolver, ReadScopeResolver, WriteScopeResolver, origin_fn, read_scope_fn, write_scope_fn,
};
use crate::support_tests::ready;
use crate::{Error, NoFilterMap, ReadGrant, ReadScope, WriteGrant, WriteIntent};

fn owned_by(owner: &str) -> ReadGrant {
    let owners = Owners::Only(vec![owner.to_owned()]);
    ReadGrant::try_from(vec![Filter::default().with_owners(owners)]).expect("one owner is a grant")
}

fn intent() -> WriteIntent {
    WriteIntent::new("delivery", "delivery-1").with_namespace("quotes")
}

// Go: TestWriteScopeResolverFunc_GivenActorAndIntent_WhenResolved_ThenCallsAdaptedFunction
// (authorise/write_scope_test.go).
#[test]
fn given_a_write_scope_closure_then_it_is_called_with_the_actor_and_the_intent() {
    let resolver = write_scope_fn(|actor: &String, given: WriteIntent| {
        assert_eq!(actor, "actor-a");
        assert_eq!(given, intent());
        std::future::ready(WriteGrant::new("scope-a"))
    });
    let grant = ready(resolver.resolve_write_scope(&"actor-a".to_owned(), intent()));
    assert_eq!(
        grant.map(|grant| grant.scope().to_owned()),
        Ok("scope-a".to_owned())
    );
}

// Go: TestOriginResolverFunc_GivenActor_WhenResolved_ThenCallsAdaptedFunction
// (authorise/write_scope_test.go).
#[test]
fn given_an_origin_closure_then_it_is_called_with_the_actor() {
    let want = Origin::new("user:123").with_agent("device:456");
    let resolver = origin_fn(|actor: &String| {
        assert_eq!(actor, "actor-a");
        std::future::ready(Ok::<_, Infallible>(
            Origin::new("user:123").with_agent("device:456"),
        ))
    });
    let origin = ready(resolver.resolve_origin(&"actor-a".to_owned()));
    assert_eq!(origin, Ok(want));
}

// Go: TestReadScopeResolverFunc_GivenSubscriber_WhenResolved_ThenCallsAdaptedFunction
// (authorise/read_scope_test.go).
#[test]
fn given_a_read_scope_closure_then_it_is_called_with_the_subscriber() {
    let called = std::sync::atomic::AtomicBool::new(false);
    let resolver = read_scope_fn(|subscriber: &String| {
        called.store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(subscriber, "subscriber-a");
        std::future::ready(Ok::<ReadScope, Infallible>(ReadScope::new(owned_by(
            "owner-a",
        ))))
    });
    let scope = ready(resolver.resolve_read_scope(&"subscriber-a".to_owned()));
    assert!(called.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(scope, Ok(ReadScope::new(owned_by("owner-a"))));
}

// A closure's error is returned unchanged, for the client to wrap.
#[test]
fn given_a_closure_that_fails_then_its_error_is_returned_unchanged() {
    let unavailable = || io::Error::other("scope service unavailable");
    let read = read_scope_fn(|_: &str| std::future::ready(Err::<ReadScope, _>(unavailable())));
    let write =
        write_scope_fn(|_: &str, _| std::future::ready(Err::<WriteGrant, _>(unavailable())));
    let origin = origin_fn(|_: &str| std::future::ready(Err::<Origin, _>(unavailable())));
    let texts = [
        ready(read.resolve_read_scope("carrier:north")).map(drop),
        ready(write.resolve_write_scope("carrier:north", intent())).map(drop),
        ready(origin.resolve_origin("carrier:north")).map(drop),
    ]
    .map(|failure| failure.map_err(|error| error.to_string()));
    assert_eq!(
        texts,
        [const { Err(String::new()) }; 3]
            .map(|_: Result<(), String>| Err("scope service unavailable".to_owned()))
    );
}

/// A resolver written as a type, whose `async fn` borrows the context.
struct CarrierScopes;

impl ReadScopeResolver<String> for CarrierScopes {
    type FilterMap = NoFilterMap;
    type Error = Error;

    async fn resolve_read_scope(&self, carrier: &String) -> Result<ReadScope, Error> {
        Ok(ReadScope::new(owned_by(carrier)))
    }
}

impl WriteScopeResolver<String> for CarrierScopes {
    type Error = Error;

    async fn resolve_write_scope(
        &self,
        carrier: &String,
        intent: WriteIntent,
    ) -> Result<WriteGrant, Error> {
        let namespace = intent.namespace.unwrap_or_default();
        Ok(WriteGrant::new(carrier.as_str())?.with_namespace(namespace))
    }
}

impl OriginResolver<String> for CarrierScopes {
    type Error = Infallible;

    async fn resolve_origin(&self, carrier: &String) -> Result<Origin, Infallible> {
        Ok(Origin::new(carrier.as_str()))
    }
}

#[test]
fn given_a_resolver_type_then_its_async_methods_borrow_the_context() {
    let carrier = "carrier:north".to_owned();
    let scope = ready(CarrierScopes.resolve_read_scope(&carrier)).expect("a grant");
    assert_eq!(scope.grant, owned_by("carrier:north"));
    let grant = ready(CarrierScopes.resolve_write_scope(&carrier, intent())).expect("a grant");
    assert_eq!(grant.scope(), "carrier:north");
    assert_eq!(grant.namespace(), Some("quotes"));
    let origin = ready(CarrierScopes.resolve_origin(&carrier));
    assert_eq!(origin, Ok(Origin::new("carrier:north")));
}

// An empty scope reaches the client as the resolver's error, with the
// refusal's text when the resolver's error is this crate's `Error`.
#[test]
fn given_a_resolver_that_grants_an_empty_scope_then_it_fails_with_the_refusal_s_text() {
    let refused = ready(CarrierScopes.resolve_write_scope(&String::new(), intent()));
    let error = refused.expect_err("an empty scope is refused");
    assert!(matches!(error, Error::EmptyScope(_)), "{error:?}");
    assert_eq!(error.to_string(), "scope is required");
}

#[test]
fn given_an_adapted_closure_then_its_debug_names_the_adapter() {
    let read = read_scope_fn(|_: &str| {
        std::future::ready(Ok::<ReadScope, Infallible>(ReadScope::new(owned_by(
            "owner-a",
        ))))
    });
    let write = write_scope_fn(|_: &str, _| std::future::ready(WriteGrant::new("scope-a")));
    let origin = origin_fn(|_: &str| std::future::ready(Ok::<_, Infallible>(Origin::new("a"))));
    assert_eq!(format!("{read:?}"), "ReadScopeFn { .. }");
    assert_eq!(format!("{write:?}"), "WriteScopeFn { .. }");
    assert_eq!(format!("{origin:?}"), "OriginFn { .. }");
}
