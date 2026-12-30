//! The rewind-boundary contract. Go: `RunFromLatestSchemaTypeContract`
//! (`internal/testutil/from_latest_schema_type_contract.go`), at
//! `8fb72a1`, which gives a query from the latest event of a schema type
//! one boundary for the whole filter list and delivers the boundary event
//! only if the filters accept it, as the port's founder decisions 103 and
//! 106 do; and cases of those decisions that Go does not have
//! (`resumed`).

use gotoes::{Filter, Payload, Start};

use super::start_position::{from, live};
use super::support::{
    Boundary, START_DEADLINE, Tail, append, contract_event, named, next_ids, nothing_more, open,
    owned_by, read_ids, same_ids,
};
use crate::{ManualClock, StoreFactory};

pub(super) mod delivery;
pub(super) mod filter_list;
pub(super) mod resolution;
pub(super) mod resumed;

/// Runs every case of Go's rewind-boundary contract, the queries that
/// start at the latest event of a schema type, on stores from `factory`.
/// Go: `testutil.RunFromLatestSchemaTypeContract`.
///
/// Go's cases that combine the selector with another have no form here: a
/// [`Start`] holds one.
///
/// # Panics
///
/// When a store breaks a case; the case's name is written to standard
/// error.
pub async fn assert_latest_schema_type<F: StoreFactory>(factory: &F) {
    one_branch_cases(factory).await;
    filter_list_cases(factory).await;
    delivery_cases(factory).await;
    resolution::each_case(factory).await;
    resumed::each_case(factory).await;
}

/// The cases of more than one filter.
pub(in crate::contract) async fn filter_list_cases<F: StoreFactory>(factory: &F) {
    overlapping_branches(factory).await;
    filter_list::each_case(factory).await;
}

/// The cases of which events are delivered from the boundary on.
pub(in crate::contract) async fn delivery_cases<F: StoreFactory>(factory: &F) {
    boundary_type_not_in_the_filter(factory).await;
    live_rewind(factory).await;
    delivery::each_case(factory).await;
}

async fn one_branch_cases<F: StoreFactory>(factory: &F) {
    boundary_and_tail(factory).await;
    no_boundary(factory).await;
    other_owner_no_boundary(factory).await;
    other_owner_after_boundary(factory).await;
}

/// One event, as Go's `appendContractEvent`: `tail` events in `domain`,
/// `boundary` events in `rollup`, unless `namespace` says otherwise.
enum Step {
    Tail(&'static str, &'static str, &'static str),
    Boundary(&'static str, &'static str, &'static str),
}

/// A new store holding `steps`, in order. Each step is the ID, the owner
/// and the namespace; the aggregate is the owner's last letter.
async fn store_with<F: StoreFactory>(factory: &F, steps: &[Step]) -> F::Store {
    let store = factory.store(ManualClock::default()).await;
    for step in steps {
        // Go's aggregate of each owner: its last letter, `a` for `scope-a`.
        let aggregate = |owner: &'static str| &owner[owner.len() - 1..];
        match *step {
            Step::Tail(id, owner, namespace) => {
                append(
                    &store,
                    contract_event(id, owner, namespace, aggregate(owner), Tail::default()),
                )
                .await;
            }
            Step::Boundary(id, owner, namespace) => {
                let event =
                    contract_event(id, owner, namespace, aggregate(owner), Boundary::default());
                append(&store, event).await;
            }
        }
    }
    store
}

fn rewind() -> Start {
    Start::LatestOfSchemaType(Boundary::SCHEMA_TYPE.to_owned())
}

/// What a historical rewind of `filters` reads from a store of `steps`.
async fn rewound<F: StoreFactory>(
    factory: &F,
    steps: &[Step],
    filters: Vec<Filter>,
) -> Vec<String> {
    let store = store_with(factory, steps).await;
    read_ids(&store, filters, from(rewind())).await
}

pub(super) async fn boundary_and_tail<F: StoreFactory>(factory: &F) {
    let name = "Given one scope with a boundary when queried from the latest schema type then the boundary and tail are returned";
    named(name, async {
        let steps = [
            Step::Tail("before", "scope-a", "domain"),
            Step::Boundary("boundary", "scope-a", "rollup"),
            Step::Tail("tail", "scope-a", "domain"),
        ];

        let read = rewound(factory, &steps, vec![owned_by("scope-a")]).await;

        same_ids(&read, &["boundary", "tail"], "the events read");
    })
    .await;
}

pub(super) async fn no_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given a scope without a boundary when queried from the latest schema type then the branch starts from the beginning";
    named(name, async {
        let steps = [
            Step::Tail("first", "scope-a", "domain"),
            Step::Tail("second", "scope-a", "domain"),
        ];

        let read = rewound(factory, &steps, vec![owned_by("scope-a")]).await;

        same_ids(&read, &["first", "second"], "the events read");
    })
    .await;
}

pub(super) async fn other_owner_no_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given another owner's events and no boundary when queried from the latest schema type then only the filtered owner's events are returned";
    named(name, async {
        let steps = [
            Step::Tail("a-first", "scope-a", "domain"),
            Step::Tail("b-first", "scope-b", "domain"),
            Step::Tail("a-second", "scope-a", "domain"),
        ];

        let read = rewound(factory, &steps, vec![owned_by("scope-a")]).await;

        same_ids(&read, &["a-first", "a-second"], "the events read");
    })
    .await;
}

pub(super) async fn other_owner_after_boundary<F: StoreFactory>(factory: &F) {
    let name = "Given another owner's events after the boundary when queried from the latest schema type then the tail holds only the filtered owner's events";
    named(name, async {
        let steps = [
            Step::Boundary("a-boundary", "scope-a", "rollup"),
            Step::Tail("b-tail", "scope-b", "domain"),
            Step::Tail("a-tail", "scope-a", "domain"),
        ];

        let read = rewound(factory, &steps, vec![owned_by("scope-a")]).await;

        same_ids(&read, &["a-boundary", "a-tail"], "the events read");
    })
    .await;
}

pub(super) async fn overlapping_branches<F: StoreFactory>(factory: &F) {
    let name = "Given overlapping branches when queried from the latest schema type then matching events are emitted once in global sequence order";
    named(name, async {
        let steps = [
            Step::Boundary("boundary", "scope-a", "shared"),
            Step::Tail("tail", "scope-a", "shared"),
        ];
        let filters = vec![
            owned_by("scope-a"),
            Filter::default().with_namespace("shared"),
        ];

        let read = rewound(factory, &steps, filters).await;

        same_ids(&read, &["boundary", "tail"], "the events read");
    })
    .await;
}

pub(super) async fn boundary_type_not_in_the_filter<F: StoreFactory>(factory: &F) {
    let name = "Given the boundary type is absent from the tail filter when queried from the latest schema type then only the later tail types are returned";
    named(name, async {
        let steps = [
            Step::Tail("before", "scope-a", "domain"),
            Step::Boundary("boundary", "scope-a", "rollup"),
            Step::Tail("tail", "scope-a", "domain"),
        ];
        let tails_of_a = owned_by("scope-a").with_schema_types([Tail::SCHEMA_TYPE]);

        let read = rewound(factory, &steps, vec![tails_of_a]).await;

        // The boundary marks where the stream starts and is delivered only
        // if the filters accept it (founder decision 106; Go `8fb72a1`).
        same_ids(&read, &["tail"], "the events read");
    })
    .await;
}

pub(super) async fn live_rewind<F: StoreFactory>(factory: &F) {
    let name = "Given a live rewind query when an event is appended after boundary resolution then it is delivered exactly once";
    named(name, async {
        let store = store_with(factory, &[Step::Boundary("boundary", "scope-a", "rollup")]).await;
        let mut events = open(&store, vec![owned_by("scope-a")], live(rewind())).await;
        let tail = contract_event("tail", "scope-a", "domain", "a", Tail::default());
        append(&store, tail).await;

        same_ids(
            &next_ids::<F::Store>(&mut events, 2, START_DEADLINE).await,
            &["boundary", "tail"],
            "the events delivered",
        );
        nothing_more::<F::Store>(&mut events, "the tail was delivered once").await;
    })
    .await;
}
