//! The query option `limit` (founder decision 87) on a historical read of
//! the PostgreSQL store, whose batches read `LIMIT` the smaller of 100 and
//! what the limit leaves. Go has no such option, so no Go test is ported
//! here; the store-independent cases run from `kit_tests.rs` through
//! `gotoes-testkit`'s `assert_all_stores`.

use std::num::NonZeroU32;

use gotoes::{EventBatch, QueryOptions, Start};

use super::{ReadTable, quote, seq};

fn count(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a test's count is 1 or more")
}

/// `count` quotes on delivery-1, in one batch: sequences 1 to `count`.
async fn quotes(table: &ReadTable, count: usize) {
    let batch: EventBatch = (1..=count)
        .map(|index| quote(&format!("quote-{index}"), "delivery-1"))
        .collect();
    table.store.add_event_batch(batch).await.expect("append");
}

fn names(range: std::ops::RangeInclusive<usize>) -> Vec<String> {
    range.map(|index| format!("quote-{index}")).collect()
}

#[tokio::test]
async fn given_250_events_when_read_with_limits_about_a_batch_then_exactly_the_first_that_many_are_read()
 {
    let table = ReadTable::new().await;
    quotes(&table, 250).await;
    for limit in [1, 99, 100, 101, 150, 200, 249, 250, 251, 1000] {
        let options = QueryOptions::default().with_limit(count(limit));
        let expected = names(1..=usize::try_from(limit.min(250)).expect("small"));
        assert_eq!(
            table.ids(Vec::new(), options).await,
            expected,
            "limit {limit}"
        );
    }
}

#[tokio::test]
async fn given_a_limit_after_a_sequence_with_an_upper_bound_then_whichever_comes_first_ends_it() {
    let table = ReadTable::new().await;
    quotes(&table, 250).await;
    let from = |after, to, limit| {
        QueryOptions::default()
            .with_start(Start::AfterSeq(seq(after)))
            .with_to_seq(seq(to))
            .with_limit(count(limit))
    };
    assert_eq!(
        table.ids(Vec::new(), from(50, 240, 120)).await,
        names(51..=170)
    );
    assert_eq!(
        table.ids(Vec::new(), from(50, 140, 120)).await,
        names(51..=140)
    );
}

#[tokio::test]
async fn given_a_limit_with_latest_n_then_the_oldest_of_the_latest_n_are_read() {
    let table = ReadTable::new().await;
    quotes(&table, 250).await;
    let latest = |n, limit| {
        QueryOptions::default()
            .with_start(Start::LatestN(count(n)))
            .with_limit(count(limit))
    };
    assert_eq!(
        table.ids(Vec::new(), latest(150, 120)).await,
        names(101..=220)
    );
    assert_eq!(
        table.ids(Vec::new(), latest(150, 400)).await,
        names(101..=250)
    );
    assert_eq!(table.ids(Vec::new(), latest(3, 1)).await, names(248..=248));
}
