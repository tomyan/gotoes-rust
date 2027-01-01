//! Historical queries: each `Start`, the filters, `to_seq` and `limit`,
//! and the refusal of a read that asks for a sequence not yet assigned.

use std::num::NonZeroU32;
use std::time::Duration;

use futures_util::StreamExt;
use gotoes::{
    Delivery, EventBatch, EventStore, Filter, HistoricalRead, Owners, QueryOptions, Seq, Start,
};
use gotoes_durableobject::{DurableObjectStore, Error};
use time::OffsetDateTime;

use super::support::{Outcome, add_batch, ensure, get, quote, read, request, same, seq, within};

/// A query's name, its options, and the sequences it selects.
type Case = (&'static str, QueryOptions, Vec<i64>);

/// Four events: a request and a quote for `delivery-1`, then a quote and a
/// request for `delivery-2` in the namespace `quotes`, owned by `carrier`.
async fn four(store: &DurableObjectStore) -> Result<(), String> {
    let mut batch = EventBatch::new();
    batch.push(request("delivery-1", "request-1"));
    batch.push(quote("delivery-1", "quote-1", "acme", "12.50"));
    batch.push(
        quote("delivery-2", "quote-2", "fastline", "9.99")
            .with_namespace("quotes")
            .with_owner("carrier"),
    );
    batch.push(
        request("delivery-2", "request-2")
            .with_namespace("quotes")
            .with_owner("carrier"),
    );
    add_batch(store, batch).await.map(drop)
}

/// The options with `start`.
fn from(start: Start) -> QueryOptions {
    QueryOptions::default().with_start(start)
}

/// The sequences 1 to 5.
fn five() -> Result<[Seq; 5], String> {
    Ok([seq(1)?, seq(2)?, seq(3)?, seq(4)?, seq(5)?])
}

/// The counts 1 to 3.
fn three() -> Result<[NonZeroU32; 3], String> {
    let count = |value| NonZeroU32::new(value).ok_or_else(|| "a count of zero".to_owned());
    Ok([count(1)?, count(2)?, count(3)?])
}

/// A historical read that must include `at_least`.
pub(crate) fn at_least(at_least: Seq) -> QueryOptions {
    QueryOptions::default().with_delivery(Delivery::Historical(
        HistoricalRead::default().with_at_least(at_least),
    ))
}

/// Each `Start`, for events created at `created`.
fn start_cases(created: OffsetDateTime) -> Result<Vec<Case>, String> {
    let [_, two, _, four, _] = five()?;
    let [_, count_two, _] = three()?;
    let hour = Duration::from_hours(1);
    Ok(vec![
        ("Beginning", from(Start::Beginning), vec![1, 2, 3, 4]),
        ("AfterSeq(2)", from(Start::AfterSeq(two)), vec![3, 4]),
        ("AfterSeq(4)", from(Start::AfterSeq(four)), vec![]),
        (
            "Time(created)",
            from(Start::Time(created)),
            vec![1, 2, 3, 4],
        ),
        (
            "Time(an hour on)",
            from(Start::Time(created + hour)),
            vec![],
        ),
        (
            "Time(1970)",
            from(Start::Time(OffsetDateTime::UNIX_EPOCH)),
            vec![1, 2, 3, 4],
        ),
        (
            "Interval(an hour)",
            from(Start::Interval(hour)),
            vec![1, 2, 3, 4],
        ),
        ("Now", from(Start::Now), vec![]),
        ("LatestN(2)", from(Start::LatestN(count_two)), vec![3, 4]),
        (
            "LatestOfSchemaType(quote_received_v1)",
            from(Start::LatestOfSchemaType("quote_received_v1".to_owned())),
            vec![3, 4],
        ),
        (
            "LatestOfSchemaType(none stored)",
            from(Start::LatestOfSchemaType("quote_withdrawn_v1".to_owned())),
            vec![1, 2, 3, 4],
        ),
    ])
}

/// `to_seq`, `limit` and `at_least`, alone and with a start.
fn bound_cases() -> Result<Vec<Case>, String> {
    let [one, _, three_seq, four, _] = five()?;
    let [count_one, count_two, count_three] = three()?;
    Ok(vec![
        (
            "to_seq(3)",
            QueryOptions::default().with_to_seq(three_seq),
            vec![1, 2, 3],
        ),
        (
            "limit(2)",
            QueryOptions::default().with_limit(count_two),
            vec![1, 2],
        ),
        (
            "AfterSeq(1), to_seq(3), limit(1)",
            from(Start::AfterSeq(one))
                .with_to_seq(three_seq)
                .with_limit(count_one),
            vec![2],
        ),
        (
            "LatestN(3), limit(2)",
            from(Start::LatestN(count_three)).with_limit(count_two),
            vec![2, 3],
        ),
        (
            "LatestN(2), to_seq(3)",
            from(Start::LatestN(count_two)).with_to_seq(three_seq),
            vec![2, 3],
        ),
        ("at_least(4)", at_least(four), vec![1, 2, 3, 4]),
    ])
}

/// Each `Start`, `to_seq` and `limit`, alone and together, and a read with
/// `at_least` of a sequence not assigned, refused on every poll.
pub(crate) async fn starts(store: &DurableObjectStore) -> Outcome {
    four(store).await?;
    let created = get(store, 3).await?.metadata.created;
    for (name, options, expected) in start_cases(created)?.into_iter().chain(bound_cases()?) {
        same(read(store, Vec::new(), options).await?, expected, name)?;
    }
    ahead(store).await?;
    Ok("every start, to_seq and limit selected as expected".to_owned())
}

/// A read with `at_least` of sequence 5, of four events, is refused on
/// every poll.
async fn ahead(store: &DurableObjectStore) -> Result<(), String> {
    let mut refused = store.query_events(Vec::new(), at_least(seq(5)?)).await;
    for poll in 1..=2 {
        let item = within(refused.next(), "a read ahead of the store").await?;
        ensure(
            matches!(item, Some(Err(Error::SequenceNotCommitted(_)))),
            || format!("poll {poll} of a read with at_least(5) of four events: {item:?}"),
        )?;
    }
    Ok(())
}

/// Each filter field, and a list of filters read as one stream.
fn filter_cases() -> Vec<(&'static str, Vec<Filter>, Vec<i64>)> {
    let ids = |id: &str| Filter::default().with_aggregate_ids([id.to_owned()]);
    vec![
        ("no filter", vec![], vec![1, 2, 3, 4]),
        ("aggregate IDs", vec![ids("delivery-2")], vec![3, 4]),
        (
            "schema types",
            vec![Filter::default().with_schema_types(["quote_requested_v1"])],
            vec![1, 4],
        ),
        (
            "aggregate type",
            vec![Filter::default().with_aggregate_type("delivery")],
            vec![1, 2, 3, 4],
        ),
        (
            "another aggregate type",
            vec![Filter::default().with_aggregate_type("carrier")],
            vec![],
        ),
        (
            "namespace",
            vec![Filter::default().with_namespace("quotes")],
            vec![3, 4],
        ),
        (
            "owners",
            vec![Filter::default().with_owners(Owners::Only(vec!["carrier".to_owned()]))],
            vec![3, 4],
        ),
        (
            "two filters",
            vec![
                ids("delivery-1").with_schema_types(["quote_received_v1"]),
                ids("delivery-2").with_schema_types(["quote_requested_v1"]),
            ],
            vec![2, 4],
        ),
    ]
}

/// Each filter field, and a list of filters read as one stream.
pub(crate) async fn filters(store: &DurableObjectStore) -> Outcome {
    four(store).await?;
    for (name, filters, expected) in filter_cases() {
        same(
            read(store, filters, QueryOptions::default()).await?,
            expected,
            name,
        )?;
    }
    Ok("every filter selected as expected".to_owned())
}
