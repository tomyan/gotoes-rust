//! The filter contract streamed. Go:
//! `TestFilterContract_GivenAMemoryStore_WhenStreamed_*`
//! (`memorystore/filter_contract_test.go`). The cases of Go's contract suites run from `tests/contracts.rs`,
//! through `gotoes-testkit`.

use gotoes::{Filter, Start};

use crate::filter_contract_tests::{append_fixture, filter_contract, sentinel};
use crate::fixture_tests::{live_from, next, started};

/// The IDs `stream` delivers before the event with the ID `last`.
async fn ids_before(stream: &mut crate::QueryStream, last: &str) -> Vec<String> {
    let mut read = Vec::new();
    loop {
        let id = next(stream).await.expect("an event").event.metadata.id;
        if id == last {
            return read;
        }
        read.push(id);
    }
}

// Go: TestFilterContract_GivenAMemoryStore_WhenStreamed_ThenItSelectsTheContractsEventsBeforeTheSentinel,
// against golden/filter_contract.json
#[tokio::test]
async fn given_the_filter_contract_when_each_case_is_streamed_then_it_delivers_the_contracts_events_before_the_sentinel()
 {
    let contract = filter_contract();
    for case in contract.cases {
        let store = started();
        for fixture in &contract.fixtures {
            append_fixture(&store, fixture);
        }
        let filters: Vec<Filter> = case.filters.iter().cloned().map(Filter::from).collect();
        let mut stream = live_from(&store, filters, Start::Beginning);
        let sentinel = sentinel(&case);
        append_fixture(&store, &sentinel);

        let read = ids_before(&mut stream, &sentinel.id).await;
        assert_eq!(read, case.want_ids, "case {:?}", case.name);
    }
}
