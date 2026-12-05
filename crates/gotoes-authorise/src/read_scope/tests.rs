//! The read scope: a validated grant and an optional filter/map.

use std::convert::Infallible;

use gotoes::{EventMetadata, Filter, Owners};
use serde_json::value::RawValue;

use super::ReadScope;
use crate::{FilterMapFn, NoFilterMap, ReadGrant, filter_map_fn};

fn owned_by(owner: &str) -> ReadGrant {
    let owners = Owners::Only(vec![owner.to_owned()]);
    ReadGrant::try_from(vec![Filter::default().with_owners(owners)]).expect("one owner is a grant")
}

type KeepAll = fn(
    &str,
    &EventMetadata,
    Box<RawValue>,
) -> std::future::Ready<Result<Option<Box<RawValue>>, Infallible>>;

fn keep_all(
    _: &str,
    _: &EventMetadata,
    data: Box<RawValue>,
) -> std::future::Ready<Result<Option<Box<RawValue>>, Infallible>> {
    std::future::ready(Ok(Some(data)))
}

#[test]
fn given_a_grant_then_its_scope_holds_it_and_no_filter_map() {
    let scope: ReadScope = ReadScope::new(owned_by("carrier:north"));
    assert_eq!(scope.grant, owned_by("carrier:north"));
    assert_eq!(scope.filter_map, None::<NoFilterMap>);
    assert_eq!(ReadScope::from(owned_by("carrier:north")), scope);
}

// A resolver whose filter/map type is a real one can give a subscriber no
// filter/map, as Go's nil does.
#[test]
fn given_a_filter_map_type_then_a_scope_of_that_type_can_have_none() {
    let none = ReadScope::<FilterMapFn<KeepAll>>::new(owned_by("carrier:north"));
    assert!(none.filter_map.is_none());
    let from: ReadScope<FilterMapFn<KeepAll>> = owned_by("carrier:north").into();
    assert!(from.filter_map.is_none());
    assert_eq!(from.grant, none.grant);
}

#[test]
fn given_a_filter_map_then_the_scope_holds_it_beside_the_grant() {
    let filter_map = filter_map_fn(keep_all as KeepAll);
    let scope = ReadScope::new(owned_by("carrier:north")).with_filter_map(filter_map);
    assert_eq!(scope.grant, owned_by("carrier:north"));
    assert!(scope.filter_map.is_some());
}

#[test]
fn given_a_second_filter_map_then_it_replaces_the_first() {
    let scope = ReadScope::new(owned_by("carrier:north"))
        .with_filter_map(1_u8)
        .with_filter_map(2);
    assert_eq!(scope.filter_map, Some(2));
}
