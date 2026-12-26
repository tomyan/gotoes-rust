//! A historical read from each filter's last event of a schema type: the
//! reads Go's `RunFromLatestSchemaTypeContract` does not make. The cases of Go's contract suites run from `tests/contracts.rs`,
//! through `gotoes-testkit`.

use gotoes::{Clock, ErasureConfig, EventParams, Filter, Owners, Payload, QueryOptions, Start};
use serde::Serialize;
use time::{Duration, OffsetDateTime};

use crate::SqliteStore;
use crate::fixture_tests::Blocking;
use crate::fixture_tests::ids;
use gotoes_testkit::ManualClock;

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

fn boundary(store: &SqliteStore, id: &str, owner: &str, namespace: &str) {
    store
        .add_event_now(params(id, owner, namespace, Boundary {}))
        .expect("appended");
}

fn tail(store: &SqliteStore, id: &str, owner: &str, namespace: &str) {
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
    store: &SqliteStore<C>,
    filters: &[Filter],
    options: &QueryOptions,
) -> Vec<String> {
    ids(&store.read_events(filters, options).expect("read"))
}

#[test]
fn given_two_boundaries_then_the_read_starts_from_the_last() {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    boundary(&store, "old-boundary", "scope-a", "rollup");
    tail(&store, "between", "scope-a", "domain");
    boundary(&store, "boundary", "scope-a", "rollup");
    tail(&store, "tail", "scope-a", "domain");

    assert_eq!(read(&store, &[], &from_latest()), ["boundary", "tail"]);
}

#[test]
fn given_a_filter_whose_schema_types_leave_out_the_boundarys_then_the_boundary_and_tail_are_returned()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
    tail(&store, "before", "scope-a", "domain");
    boundary(&store, "boundary", "scope-a", "rollup");
    tail(&store, "tail", "scope-a", "domain");
    boundary(&store, "b-boundary", "scope-a", "rollup-b");
    let tails_of_a = owner("scope-a").with_schema_types([Tail::SCHEMA_TYPE]);

    // The last boundary of the owner is b-boundary: the filter's schema
    // types are left out when the boundary is found.
    assert_eq!(read(&store, &[tails_of_a], &from_latest()), ["b-boundary"]);
}

#[test]
fn given_an_upper_bound_below_the_last_boundary_then_the_read_starts_from_the_last_boundary_within_it()
 {
    let store = SqliteStore::open_in_memory().expect("a store opens");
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
    let store = SqliteStore::open_in_memory().expect("a store opens");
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
    let clock = ManualClock::default();
    let store = SqliteStore::with_clock(clock.clone()).expect("a store opens");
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
    let store = SqliteStore::open_in_memory().expect("a store opens");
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
    let store = SqliteStore::open_in_memory().expect("a store opens");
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
