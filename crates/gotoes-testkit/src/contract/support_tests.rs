//! Tests of the suites' checks.

use gotoes::{Delivery, QueryOptions};

use super::support::{
    Events, Tail, append, contract_event, nothing_more_from_any, open, owned_by, same, same_ids,
};

#[test]
fn given_equal_values_then_same_passes() {
    same(&1, &1, "one");
    same_ids(&["a".to_owned()], &["a"], "a");
}

#[test]
#[should_panic(expected = "the count: 1, want 2")]
fn given_different_values_then_same_fails_naming_them() {
    same(&1, &2, "the count");
}

#[test]
#[should_panic(expected = r#"the IDs: ["a"], want ["b"]"#)]
fn given_different_ids_then_same_ids_fails_naming_them() {
    same_ids(&["a".to_owned()], &["b"], "the IDs");
}

/// Two live streams on a started memory store: one of `scope-a`'s events,
/// one of `scope-b`'s.
async fn two_streams() -> (
    gotoes_memorystore::MemoryStore<crate::ManualClock>,
    [Events<gotoes_memorystore::MemoryStore<crate::ManualClock>>; 2],
) {
    let store = gotoes_memorystore::MemoryStore::with_clock(crate::ManualClock::default());
    store.start().expect("a start");
    let live = || QueryOptions::default().with_delivery(Delivery::Live);
    let a = open(&store, vec![owned_by("scope-a")], live()).await;
    let b = open(&store, vec![owned_by("scope-b")], live()).await;
    (store, [a, b])
}

#[tokio::test(flavor = "multi_thread")]
async fn given_streams_that_yield_nothing_then_nothing_more_from_any_passes() {
    let (store, [mut a, mut b]) = two_streams().await;
    nothing_more_from_any::<gotoes_memorystore::MemoryStore<crate::ManualClock>, 2>(
        [&mut a, &mut b],
        ["a", "b"],
    )
    .await;
    store.close();
}

#[tokio::test(flavor = "multi_thread")]
#[should_panic(expected = r#"b yielded more: the stream yielded Some(Ok("b-1"))"#)]
async fn given_the_second_stream_yields_an_event_then_nothing_more_from_any_fails_naming_it() {
    let (store, [mut a, mut b]) = two_streams().await;
    append(
        &store,
        contract_event("b-1", "scope-b", "domain", "b", Tail::default()),
    )
    .await;
    nothing_more_from_any::<gotoes_memorystore::MemoryStore<crate::ManualClock>, 2>(
        [&mut a, &mut b],
        ["a yielded more", "b yielded more"],
    )
    .await;
}

// The adversary's round-1 survivor S1 (reviews/T24/adversary.md): an event
// on a stream before the last is refused, not read and then dropped by a
// later stream's poll.
#[tokio::test(flavor = "multi_thread")]
#[should_panic(expected = r#"a yielded more: the stream yielded Some(Ok("a-1"))"#)]
async fn given_the_first_stream_yields_an_event_then_nothing_more_from_any_fails_naming_it() {
    let (store, [mut a, mut b]) = two_streams().await;
    append(
        &store,
        contract_event("a-1", "scope-a", "domain", "a", Tail::default()),
    )
    .await;
    nothing_more_from_any::<gotoes_memorystore::MemoryStore<crate::ManualClock>, 2>(
        [&mut a, &mut b],
        ["a yielded more", "b yielded more"],
    )
    .await;
}
