//! The cases of a query with more than one filter: the filter list is one
//! stream, with one boundary, the latest event of the type any filter
//! accepts (founder decision 103). Go: `runLatestSchemaFilterListContract`
//! (`internal/testutil/from_latest_schema_type_filters_contract.go`) at
//! `8fb72a1`, whose third case, overlapping filters, is
//! `super::overlapping_branches`.

use gotoes::Filter;

use super::super::start_position::live;
use super::super::support::{
    START_DEADLINE, Tail, append, caught_up, contract_event, named, next_ids, nothing_more, open,
    owned_by, same_ids,
};
use super::{Step, rewind, rewound, store_with};
use crate::StoreFactory;

pub(in crate::contract) async fn each_case<F: StoreFactory>(factory: &F) {
    later_boundary(factory).await;
    a_filter_without_a_boundary(factory).await;
    live_later_boundary(factory).await;
}

/// Go's `appendDifferentBoundaries`: a boundary of `scope-b`, then one of
/// `scope-a`, each followed by a tail of its scope.
const DIFFERENT_BOUNDARIES: [Step; 5] = [
    Step::Tail("a-before", "scope-a", "domain"),
    Step::Boundary("b-boundary", "scope-b", "rollup"),
    Step::Tail("b-tail", "scope-b", "domain"),
    Step::Boundary("a-boundary", "scope-a", "rollup"),
    Step::Tail("a-tail", "scope-a", "domain"),
];

/// Go's `twoScopeFilters`.
fn two_scopes() -> Vec<Filter> {
    vec![owned_by("scope-a"), owned_by("scope-b")]
}

// Go: "Given filters whose latest boundary events are at different
// sequences when queried from the latest schema type then the stream
// starts at the later boundary"
// (from_latest_schema_type_filters_contract.go)
pub(in crate::contract) async fn later_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given filters whose latest boundary events are at different sequences when queried from the latest schema type then the stream starts at the later boundary";
    named(name, async {
        let read = rewound(factory, &DIFFERENT_BOUNDARIES, two_scopes()).await;

        // b-tail matches the second filter but is below the later boundary.
        same_ids(&read, &["a-boundary", "a-tail"], "the events read");
    })
    .await;
}

// Go: "Given one filter with a boundary event and one without when queried
// from the latest schema type then the filter without one starts at the
// boundary too" (from_latest_schema_type_filters_contract.go)
pub(in crate::contract) async fn a_filter_without_a_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given one filter with a boundary event and one without when queried from the latest schema type then the filter without one starts at the boundary too";
    named(name, async {
        // c-tail, of a third scope, is not in Go's case: no filter accepts
        // it, so a store or a case that drops the filters is refused.
        let steps = [
            Step::Tail("b-before", "scope-b", "domain"),
            Step::Boundary("a-boundary", "scope-a", "rollup"),
            Step::Tail("b-tail", "scope-b", "domain"),
            Step::Tail("c-tail", "scope-c", "domain"),
        ];

        let read = rewound(factory, &steps, two_scopes()).await;

        same_ids(&read, &["a-boundary", "b-tail"], "the events read");
    })
    .await;
}

// Go: "Given filters whose latest boundary events are at different
// sequences when a live stream is opened from the latest schema type then
// it starts at the later boundary and delivers the appended tail"
// (from_latest_schema_type_filters_contract.go)
pub(in crate::contract) async fn live_later_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given filters whose latest boundary events are at different sequences when a live stream is opened from the latest schema type then it starts at the later boundary and delivers the appended tail";
    named(name, async {
        let store = store_with(factory, &DIFFERENT_BOUNDARIES).await;
        caught_up(factory, &store).await;

        let mut events = open(&store, two_scopes(), live(rewind())).await;
        let tail = contract_event("b-live", "scope-b", "domain", "b", Tail::default());
        append(&store, tail).await;

        same_ids(
            &next_ids::<F::Store>(&mut events, 3, START_DEADLINE).await,
            &["a-boundary", "a-tail", "b-live"],
            "the events delivered",
        );
        nothing_more::<F::Store>(&mut events, "only the three were delivered").await;
    })
    .await;
}
