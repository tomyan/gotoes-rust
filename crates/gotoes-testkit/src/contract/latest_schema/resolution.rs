//! The cases of which event is the boundary: an event of the type that a
//! filter accepts, at or below `to_seq` (founder decision 103). Go:
//! `runLatestSchemaResolutionContract`
//! (`internal/testutil/from_latest_schema_type_resolution_contract.go`) at
//! `8fb72a1`.

use super::super::start_position::{from, live};
use super::super::support::{
    Boundary, START_DEADLINE, Tail, append, caught_up, contract_event, named, next_ids,
    nothing_more, open, owned_by, read_ids, same_ids,
};
use super::{Step, rewind, rewound, store_with};
use crate::{ManualClock, StoreFactory};

pub(super) async fn each_case<F: StoreFactory>(factory: &F) {
    boundary_outside_the_filter(factory).await;
    live_boundary_outside_the_filter(factory).await;
    to_seq_below_a_later_boundary(factory).await;
}

/// Go's `appendBoundaryOutsideFilter`: `scope-a`'s boundary and a tail,
/// then a newer boundary of `scope-b`, then another `scope-a` event.
const BOUNDARY_OUTSIDE_THE_FILTER: [Step; 4] = [
    Step::Boundary("a-boundary", "scope-a", "rollup"),
    Step::Tail("a-tail", "scope-a", "domain"),
    Step::Boundary("b-boundary", "scope-b", "rollup"),
    Step::Tail("a-later", "scope-a", "domain"),
];

// Go: "Given a newer boundary-type event outside every filter when queried
// from the latest schema type then the stream starts at the latest
// matching one" (from_latest_schema_type_resolution_contract.go)
pub(in crate::contract) async fn boundary_outside_the_filter<F: StoreFactory>(factory: &F) {
    let name = "Given a newer boundary-type event outside every filter when queried from the latest schema type then the stream starts at the latest matching one";
    named(name, async {
        let filters = vec![owned_by("scope-a")];
        let read = rewound(factory, &BOUNDARY_OUTSIDE_THE_FILTER, filters).await;

        same_ids(
            &read,
            &["a-boundary", "a-tail", "a-later"],
            "the events read",
        );
    })
    .await;
}

// Go: "Given a newer boundary-type event outside every filter when a live
// stream is opened from the latest schema type then it starts at the
// latest matching one" (from_latest_schema_type_resolution_contract.go)
pub(in crate::contract) async fn live_boundary_outside_the_filter<F: StoreFactory>(factory: &F) {
    let name = "Given a newer boundary-type event outside every filter when a live stream is opened from the latest schema type then it starts at the latest matching one";
    named(name, async {
        let store = store_with(factory, &BOUNDARY_OUTSIDE_THE_FILTER).await;
        caught_up(factory, &store).await;

        let mut events = open(&store, vec![owned_by("scope-a")], live(rewind())).await;
        let tail = contract_event("a-live", "scope-a", "domain", "a", Tail::default());
        append(&store, tail).await;

        same_ids(
            &next_ids::<F::Store>(&mut events, 4, START_DEADLINE).await,
            &["a-boundary", "a-tail", "a-later", "a-live"],
            "the events delivered",
        );
        nothing_more::<F::Store>(&mut events, "only the four were delivered").await;
    })
    .await;
}

// Go: "Given ToSequence below a later boundary event when queried from the
// latest schema type then the stream starts at the latest boundary event
// at or below ToSequence" (from_latest_schema_type_resolution_contract.go)
pub(in crate::contract) async fn to_seq_below_a_later_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given ToSequence below a later boundary event when queried from the latest schema type then the stream starts at the latest boundary event at or below ToSequence";
    named(name, async {
        let store = factory.store(ManualClock::default()).await;
        let boundary = |id| contract_event(id, "scope-a", "rollup", "a", Boundary::default());
        append(&store, boundary("boundary-1")).await;
        let tail = contract_event("tail", "scope-a", "domain", "a", Tail::default());
        let to_seq = append(&store, tail).await;
        append(&store, boundary("boundary-2")).await;

        let options = from(rewind()).with_to_seq(to_seq);
        let read = read_ids(&store, vec![owned_by("scope-a")], options).await;

        same_ids(&read, &["boundary-1", "tail"], "the events read");
    })
    .await;
}
