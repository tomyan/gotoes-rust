//! Uses the resolvers, the write grant, the read scope and the filter/map
//! as the server crate and the authorised client will: only through the
//! crate's public items, naming every public field and error variant.

use std::convert::Infallible;

use gotoes::{
    EncodedPayload, EventMetadata, EventParams, Filter, Origin, Owners, StoreError, StoreErrorKind,
};
use gotoes_authorise::{
    EmptyOriginActor, EmptyScope, Error, EventFilterMap, FilterMapFn, NoFilterMap, OriginFn,
    OriginResolver, ReadGrant, ReadScope, ReadScopeFn, ReadScopeResolver, WriteGrant, WriteIntent,
    WriteScopeFn, WriteScopeResolver, filter_map_fn, origin_fn, read_scope_fn, write_scope_fn,
};
use serde_json::value::RawValue;

#[cfg(test)]
#[path = "support/ready.rs"]
mod ready;

use ready::ready;

fn owned_by(owner: &str) -> Result<ReadGrant, gotoes_authorise::ReadFilterError> {
    let owners = Owners::Only(vec![owner.to_owned()]);
    ReadGrant::try_from(vec![Filter::default().with_owners(owners)])
}

#[test]
fn given_only_public_items_then_an_intent_names_each_field() {
    let intent = WriteIntent::new("delivery", "delivery-1")
        .with_namespace("quotes")
        .with_schema_type("quote_received_v1");
    let WriteIntent {
        namespace,
        aggregate_type,
        aggregate_id,
        schema_type,
        ..
    } = intent.clone();
    let fields: (Option<String>, String, String, Option<String>) =
        (namespace, aggregate_type, aggregate_id, schema_type);
    let want = (
        Some("quotes".to_owned()),
        "delivery".to_owned(),
        "delivery-1".to_owned(),
        Some("quote_received_v1".to_owned()),
    );
    assert_eq!(fields, want);
}

#[test]
fn given_only_public_items_then_a_write_grant_is_made_and_an_empty_scope_refused() {
    let grant: Result<WriteGrant, EmptyScope> = WriteGrant::new("carrier:north");
    let grant = grant.expect("a scope").with_namespace("quotes");
    let read: (&str, Option<&str>) = (grant.scope(), grant.namespace());
    assert_eq!(read, ("carrier:north", Some("quotes")));
    let refusal = WriteGrant::new("").expect_err("an empty scope");
    assert_eq!(refusal.to_string(), "scope is required");
    assert_eq!(refusal.kind(), StoreErrorKind::Other);
    let error = Error::from(refusal);
    match error {
        Error::EmptyScope(held) => assert_eq!(held, refusal),
        other => panic!("{other:?}"),
    }
}

#[test]
fn given_only_public_items_then_a_read_scope_names_each_field() {
    let scope: ReadScope = ReadScope::new(owned_by("carrier:north").expect("a grant"));
    let ReadScope {
        grant, filter_map, ..
    } = scope;
    let fields: (ReadGrant, Option<NoFilterMap>) = (grant, filter_map);
    assert_eq!(fields, (owned_by("carrier:north").expect("a grant"), None));
}

type Keep = fn(
    &str,
    &EventMetadata,
    Box<RawValue>,
) -> std::future::Ready<Result<Option<Box<RawValue>>, Infallible>>;

fn keep(
    _: &str,
    _: &EventMetadata,
    data: Box<RawValue>,
) -> std::future::Ready<Result<Option<Box<RawValue>>, Infallible>> {
    std::future::ready(Ok(Some(data)))
}

fn takes_filter_map<M: EventFilterMap<str>>(filter_map: M) -> M {
    filter_map
}

#[test]
fn given_only_public_items_then_closures_are_adapted_to_each_trait() {
    let filter_map: FilterMapFn<Keep> = takes_filter_map(filter_map_fn(keep as Keep));
    let read: ReadScopeFn<_> = read_scope_fn(move |carrier: &str| {
        let scope =
            owned_by(carrier).map(|grant| ReadScope::new(grant).with_filter_map(filter_map));
        std::future::ready(scope)
    });
    let write: WriteScopeFn<_> =
        write_scope_fn(|carrier: &str, _| std::future::ready(WriteGrant::new(carrier)));
    let origin: OriginFn<_> =
        origin_fn(|carrier: &str| std::future::ready(Ok::<_, Infallible>(Origin::new(carrier))));
    let scope = ready(read.resolve_read_scope("carrier:north"));
    let scope = scope.expect("a scope");
    assert_eq!(scope.grant, owned_by("carrier:north").expect("a grant"));
    assert!(scope.filter_map.is_some());
    let intent = WriteIntent::new("delivery", "delivery-1");
    let grant = ready(write.resolve_write_scope("carrier:north", intent));
    let grant = grant.expect("a grant");
    assert_eq!(grant.scope(), "carrier:north");
    let resolved = ready(origin.resolve_origin("carrier:north"));
    assert_eq!(resolved, Ok(Origin::new("carrier:north")));
}

#[test]
fn given_only_public_items_then_a_grant_stamps_an_append_and_refuses_an_origin_without_an_actor()
-> Result<(), Box<dyn std::error::Error>> {
    let grant = WriteGrant::new("carrier:north")?.with_namespace("quotes");
    let data = RawValue::from_string(r#"{"price":"12.50"}"#.to_owned())?;
    let params = EventParams::new(
        "delivery",
        "delivery-1",
        EncodedPayload::new("quote_received_v1", data, Vec::new()),
    )
    .with_owner("carrier:spoofed");
    let origin = Origin::new("user:7").with_agent("quote-feed");
    let stamped: EventParams<EncodedPayload> = grant.stamp(params.clone(), origin.clone())?;
    assert_eq!(stamped.owner.as_deref(), Some("carrier:north"));
    assert_eq!(stamped.namespace.as_deref(), Some("quotes"));
    assert_eq!(stamped.origin, origin);
    let refusal: EmptyOriginActor = grant.stamp(params, Origin::new("")).expect_err("no actor");
    assert_eq!(refusal.to_string(), "origin actor is required");
    assert_eq!(refusal.kind(), StoreErrorKind::Other);
    assert!(std::error::Error::source(&refusal).is_none());
    let copied: EmptyOriginActor = refusal;
    assert_eq!(format!("{copied:?}"), "EmptyOriginActor");
    Ok(())
}
