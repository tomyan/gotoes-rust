//! A historical read from each filter's last event of a schema type. Go:
//! the historical cases of `RunFromLatestSchemaTypeContract`
//! (`internal/testutil/from_latest_schema_type_contract.go`), which
//! `memorystore/from_latest_schema_type_test.go` runs.

use gotoes::{Clock, ErasureConfig, EventParams, Filter, Owners, Payload, QueryOptions, Start};
use serde::Serialize;
use time::{Duration, OffsetDateTime};

use crate::MemoryStore;
use crate::fixture_tests::Blocking;
use crate::fixture_tests::ids;
use crate::manual_clock_tests::ManualClock;

/// Go's `LatestSchemaBoundaryEvent`: the rollup a read starts from.
#[derive(Serialize)]
struct Boundary {}

impl Payload for Boundary {
    const SCHEMA_TYPE: &'static str = "contract_boundary_v1";
}

/// Go's `LatestSchemaTailEvent`: an ordinary event.
#[derive(Serialize)]
struct Tail {}

impl Payload for Tail {
    const SCHEMA_TYPE: &'static str = "contract_tail_v1";
}

/// Go's `addContractEvent`.
fn params<P>(id: &str, owner: &str, namespace: &str, payload: P) -> EventParams<P> {
    EventParams::new("contract", owner, payload)
        .with_id(id)
        .with_owner(owner)
        .with_namespace(namespace)
}

fn boundary(store: &MemoryStore, id: &str, owner: &str, namespace: &str) {
    store
        .add_event_now(params(id, owner, namespace, Boundary {}))
        .expect("appended");
}

fn tail(store: &MemoryStore, id: &str, owner: &str, namespace: &str) {
    store
        .add_event_now(params(id, owner, namespace, Tail {}))
        .expect("appended");
}

fn owner(owner: &str) -> Filter {
    Filter::default().with_owners(Owners::Only(vec![owner.to_owned()]))
}

fn from_latest() -> QueryOptions {
    QueryOptions::default().with_start(Start::LatestOfSchemaType(Boundary::SCHEMA_TYPE.to_owned()))
}

fn read<C: Clock + 'static>(
    store: &MemoryStore<C>,
    filters: &[Filter],
    options: &QueryOptions,
) -> Vec<String> {
    ids(&store.read_events(filters, options).expect("read"))
}

// Go: "Given one scope with a boundary when queried from the latest schema type then the boundary
// and tail are returned"
#[test]
fn given_one_scope_with_a_boundary_then_the_boundary_and_tail_are_returned() {
    let store = MemoryStore::new();
    tail(&store, "before", "scope-a", "domain");
    boundary(&store, "boundary", "scope-a", "rollup");
    tail(&store, "tail", "scope-a", "domain");

    assert_eq!(
        read(&store, &[owner("scope-a")], &from_latest()),
        ["boundary", "tail"]
    );
}

#[test]
fn given_two_boundaries_then_the_read_starts_from_the_last() {
    let store = MemoryStore::new();
    boundary(&store, "old-boundary", "scope-a", "rollup");
    tail(&store, "between", "scope-a", "domain");
    boundary(&store, "boundary", "scope-a", "rollup");
    tail(&store, "tail", "scope-a", "domain");

    assert_eq!(read(&store, &[], &from_latest()), ["boundary", "tail"]);
}

// Go: "Given a scope without a boundary when queried from the latest schema type then the branch
// starts from the beginning"
#[test]
fn given_a_scope_without_a_boundary_then_the_read_starts_from_the_beginning() {
    let store = MemoryStore::new();
    tail(&store, "first", "scope-a", "domain");
    tail(&store, "second", "scope-a", "domain");

    assert_eq!(
        read(&store, &[owner("scope-a")], &from_latest()),
        ["first", "second"]
    );
}

// Go: "Given another owner's events and no boundary when queried from the latest schema type then
// only the filtered owner's events are returned"
#[test]
fn given_another_owners_events_and_no_boundary_then_only_the_filtered_owners_are_returned() {
    let store = MemoryStore::new();
    tail(&store, "a-first", "scope-a", "domain");
    tail(&store, "b-first", "scope-b", "domain");
    tail(&store, "a-second", "scope-a", "domain");

    assert_eq!(
        read(&store, &[owner("scope-a")], &from_latest()),
        ["a-first", "a-second"]
    );
}

// Go: "Given another owner's events after the boundary when queried from the latest schema type
// then the tail holds only the filtered owner's events"
#[test]
fn given_another_owners_events_after_the_boundary_then_the_tail_holds_only_the_filtered_owners() {
    let store = MemoryStore::new();
    boundary(&store, "a-boundary", "scope-a", "rollup");
    tail(&store, "b-tail", "scope-b", "domain");
    tail(&store, "a-tail", "scope-a", "domain");

    assert_eq!(
        read(&store, &[owner("scope-a")], &from_latest()),
        ["a-boundary", "a-tail"]
    );
}

// Go: "Given scopes with different boundaries when queried from the latest schema type then each
// branch contributes its own boundary and tail"
#[test]
fn given_scopes_with_different_boundaries_then_each_filter_contributes_its_own_boundary_and_tail() {
    let store = MemoryStore::new();
    tail(&store, "a-before", "scope-a", "domain");
    boundary(&store, "b-boundary", "scope-b", "rollup");
    tail(&store, "b-tail", "scope-b", "domain");
    boundary(&store, "a-boundary", "scope-a", "rollup");
    tail(&store, "a-tail", "scope-a", "domain");

    assert_eq!(
        read(
            &store,
            &[owner("scope-a"), owner("scope-b")],
            &from_latest()
        ),
        ["b-boundary", "b-tail", "a-boundary", "a-tail"]
    );
}

// Go: "Given overlapping branches when queried from the latest schema type then matching events are
// emitted once in global sequence order"
#[test]
fn given_overlapping_filters_then_each_event_is_returned_once_in_sequence_order() {
    let store = MemoryStore::new();
    boundary(&store, "boundary", "scope-a", "shared");
    tail(&store, "tail", "scope-a", "shared");

    assert_eq!(
        read(
            &store,
            &[owner("scope-a"), Filter::default().with_namespace("shared")],
            &from_latest()
        ),
        ["boundary", "tail"]
    );
}

#[test]
fn given_a_filter_whose_schema_types_leave_out_the_boundarys_then_the_boundary_and_tail_are_returned()
 {
    let store = MemoryStore::new();
    tail(&store, "before", "scope-a", "domain");
    boundary(&store, "boundary", "scope-a", "rollup");
    tail(&store, "tail", "scope-a", "domain");
    boundary(&store, "b-boundary", "scope-a", "rollup-b");
    let tails_of_a = owner("scope-a").with_schema_types([Tail::SCHEMA_TYPE]);

    // The last boundary of the owner is b-boundary: the filter's schema
    // types are left out when the boundary is found.
    assert_eq!(read(&store, &[tails_of_a], &from_latest()), ["b-boundary"]);
}

// Go: "Given the boundary type is absent from the tail filter when queried from the latest schema
// type then the boundary and later tail types are returned"
#[test]
fn given_a_filter_whose_schema_types_leave_out_the_boundarys_then_later_tails_are_returned() {
    let store = MemoryStore::new();
    tail(&store, "before", "scope-a", "domain");
    boundary(&store, "boundary", "scope-a", "rollup");
    tail(&store, "tail", "scope-a", "domain");
    let tails_of_a = owner("scope-a").with_schema_types([Tail::SCHEMA_TYPE]);

    assert_eq!(
        read(&store, &[tails_of_a], &from_latest()),
        ["boundary", "tail"]
    );
}

#[test]
fn given_an_upper_bound_below_the_last_boundary_then_the_read_starts_from_the_last_boundary_within_it()
 {
    let store = MemoryStore::new();
    boundary(&store, "first-boundary", "scope-a", "rollup");
    tail(&store, "between", "scope-a", "domain");
    let upper = store
        .add_event_now(params("bounded-tail", "scope-a", "domain", Tail {}))
        .expect("appended");
    boundary(&store, "late-boundary", "scope-a", "rollup");

    let bounded = from_latest().with_to_seq(upper);

    assert_eq!(
        read(&store, &[], &bounded),
        ["first-boundary", "between", "bounded-tail"]
    );
}

#[test]
fn given_the_last_boundary_expired_then_the_read_starts_from_the_boundary_before_it() {
    let store = MemoryStore::new();
    boundary(&store, "first-boundary", "scope-a", "rollup");
    tail(&store, "between", "scope-a", "domain");
    store
        .add_event_now(
            params("expired-boundary", "scope-a", "rollup", Boundary {}).with_erasure(
                ErasureConfig::at(OffsetDateTime::now_utc() - Duration::minutes(1)),
            ),
        )
        .expect("appended");
    tail(&store, "tail", "scope-a", "domain");

    assert_eq!(
        read(&store, &[], &from_latest()),
        ["first-boundary", "between", "tail"]
    );
}

// Not in Go's contract: Go's memory store reads time.Now() where this store reads its clock. On a
// clock two days before the system's, the last boundary has expired on the system's clock only,
// so it is still the boundary (the adversary of slice M2, hist_selection_new_sysnow)
#[test]
fn given_a_store_on_its_own_clock_whose_last_boundary_expired_on_the_system_clock_only_then_the_read_starts_from_it()
 {
    let clock = ManualClock::new();
    let store = MemoryStore::with_clock(clock.clone());
    let expires_at = clock.now() + Duration::hours(1);
    store
        .add_event_now(params("first-boundary", "scope-a", "rollup", Boundary {}))
        .expect("appended");
    store
        .add_event_now(params("between", "scope-a", "domain", Tail {}))
        .expect("appended");
    store
        .add_event_now(
            params("late-boundary", "scope-a", "rollup", Boundary {})
                .with_erasure(ErasureConfig::at(expires_at)),
        )
        .expect("appended");
    store
        .add_event_now(params("tail", "scope-a", "domain", Tail {}))
        .expect("appended");

    assert_eq!(read(&store, &[], &from_latest()), ["late-boundary", "tail"]);
}

#[test]
fn given_an_event_of_one_filter_between_another_filters_boundary_and_its_own_then_it_is_not_returned()
 {
    let store = MemoryStore::new();
    boundary(&store, "b-boundary", "scope-b", "rollup");
    tail(&store, "a-between", "scope-a", "domain");
    boundary(&store, "a-boundary", "scope-a", "rollup");
    tail(&store, "a-tail", "scope-a", "domain");

    assert_eq!(
        read(
            &store,
            &[owner("scope-a"), owner("scope-b")],
            &from_latest()
        ),
        ["b-boundary", "a-boundary", "a-tail"]
    );
}

/// An event whose schema type extends the boundary's.
#[derive(Serialize)]
struct BoundaryRevised {}

impl Payload for BoundaryRevised {
    const SCHEMA_TYPE: &'static str = "contract_boundary_v10";
}

/// An event whose schema type is the boundary's in another case.
#[derive(Serialize)]
struct BoundaryShouted {}

impl Payload for BoundaryShouted {
    const SCHEMA_TYPE: &'static str = "CONTRACT_BOUNDARY_V1";
}

#[test]
fn given_later_events_whose_schema_types_extend_or_differ_in_case_from_the_boundarys_then_neither_is_a_boundary()
 {
    let store = MemoryStore::new();
    tail(&store, "before", "scope-a", "domain");
    boundary(&store, "boundary", "scope-a", "rollup");
    store
        .add_event_now(params("revised", "scope-a", "rollup", BoundaryRevised {}))
        .expect("appended");
    store
        .add_event_now(params("shouted", "scope-a", "rollup", BoundaryShouted {}))
        .expect("appended");

    assert_eq!(
        read(&store, &[], &from_latest()),
        ["boundary", "revised", "shouted"]
    );
}
