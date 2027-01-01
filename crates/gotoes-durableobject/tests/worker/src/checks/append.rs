//! Appends of events and batches, their idempotency, reads by sequence,
//! the snapshot append, and the erasure of one aggregate.

use futures_util::StreamExt;
use gotoes::{
    ConsistentSnapshotStore, EraseScope, EraserStore, EventBatch, EventStore, Filter, Health,
    HealthReporter, HealthState, QueryOptions,
};
use gotoes_durableobject::{DurableObjectStore, Error};
use time::{Date, Month};

use super::support::{
    Outcome, add, add_batch, ensure, get, quote, read, request, same, seq, within,
};

/// An event, then a batch, are given the next sequences in order, and each
/// reads back by its sequence as it was written.
pub(crate) async fn append(store: &DurableObjectStore) -> Outcome {
    same(
        add(store, quote("delivery-1", "quote-1", "acme", "12.50")).await?,
        1,
        "the first sequence",
    )?;
    let mut batch = EventBatch::new();
    batch.push(request("delivery-2", "request-2"));
    batch.push(quote("delivery-2", "quote-2", "fastline", "9.99"));
    batch.push(quote("delivery-2", "quote-3", "acme", "11.00"));
    same(
        add_batch(store, batch).await?,
        vec![2, 3, 4],
        "the batch's sequences",
    )?;
    let event = get(store, 3).await?;
    let metadata = &event.metadata;
    let read_back = [
        metadata.aggregate_id.as_str(),
        metadata.id.as_str(),
        metadata.schema_type.as_str(),
        metadata.owner.as_str(),
        event.data.get(),
    ];
    let written = [
        "delivery-2",
        "quote-2",
        "quote_received_v1",
        "default",
        r#"{"carrier":"fastline","price":"9.99"}"#,
    ];
    same(read_back, written, "event 3 read back")?;
    assigned(store).await?;
    reported(store)?;
    Ok("sequences 1 to 4 given in order and read back".to_owned())
}

/// The store's health is `Ok` with no reasons since Go's zero time,
/// 0001-01-01 00:00 UTC, and its `Debug` is `DurableObjectStore { .. }`,
/// as their docs say.
fn reported(store: &DurableObjectStore) -> Result<(), String> {
    let zero = Date::from_calendar_date(1, Month::January, 1)
        .map_err(|error| format!("0001-01-01: {error}"))?
        .midnight()
        .assume_utc();
    same(
        store.health(),
        Health::new(HealthState::Ok, Vec::new(), zero),
        "the health",
    )?;
    same(
        format!("{store:?}").as_str(),
        "DurableObjectStore { .. }",
        "the store's Debug",
    )
}

/// Of four events: sequence 5 is neither found nor assigned; 4 is.
async fn assigned(store: &DurableObjectStore) -> Result<(), String> {
    let missing = store.event_by_seq(seq(5)?).await;
    ensure(matches!(missing, Err(Error::EventNotFound(_))), || {
        format!("event_by_seq(5) of four events: {missing:?}")
    })?;
    let waited = store.wait_for_sequence(seq(4)?).await;
    ensure(waited.is_ok(), || {
        format!("wait_for_sequence(4) of four events: {waited:?}")
    })?;
    let unassigned = store.wait_for_sequence(seq(5)?).await;
    ensure(
        matches!(unassigned, Err(Error::SequenceNotAvailable { .. })),
        || format!("wait_for_sequence(5) of four events: {unassigned:?}"),
    )
}

/// An identical retry is refused as already stored, with the stored
/// sequence; a changed one as a conflict; a batch that repeats a key within
/// itself, or holds a stored event, is refused whole, and nothing of it is
/// stored.
pub(crate) async fn duplicates(store: &DurableObjectStore) -> Outcome {
    add(store, quote("delivery-1", "quote-1", "acme", "12.50")).await?;
    retries(store).await?;
    refused_batches(store).await?;
    same(
        read(store, Vec::new(), QueryOptions::default()).await?,
        vec![1],
        "the events after the refusals",
    )?;
    let next = add(store, quote("delivery-2", "quote-2", "fastline", "9.99")).await?;
    same(next, 2, "the sequence after the refusals")?;
    Ok("retries refused as stored or conflicting; refused batches stored nothing".to_owned())
}

/// An identical retry of the event at 1 is refused as already stored, a
/// changed one as a conflict.
async fn retries(store: &DurableObjectStore) -> Result<(), String> {
    let stored = Some(seq(1)?);
    let retry = store
        .add_event(quote("delivery-1", "quote-1", "acme", "12.50"))
        .await;
    ensure(
        matches!(&retry, Err(Error::EventAlreadyExists(exists)) if exists.seq == stored),
        || format!("an identical retry: {retry:?}"),
    )?;
    let changed = store
        .add_event(quote("delivery-1", "quote-1", "acme", "13.00"))
        .await;
    ensure(
        matches!(&changed, Err(Error::IdempotencyConflict(conflict)) if conflict.seq == stored),
        || format!("a changed retry: {changed:?}"),
    )
}

/// A batch repeating a key is a conflict with no stored sequence; a batch
/// holding the stored event is refused as already stored.
async fn refused_batches(store: &DurableObjectStore) -> Result<(), String> {
    let mut batch = EventBatch::new();
    batch.push(quote("delivery-2", "quote-2", "fastline", "9.99"));
    batch.push(quote("delivery-2", "quote-2", "fastline", "10.99"));
    let repeated = store.add_event_batch(batch).await;
    ensure(
        matches!(&repeated, Err(Error::IdempotencyConflict(conflict)) if conflict.seq.is_none()),
        || format!("a batch repeating a key: {repeated:?}"),
    )?;
    let mut batch = EventBatch::new();
    batch.push(quote("delivery-3", "quote-3", "acme", "8.00"));
    batch.push(quote("delivery-1", "quote-1", "acme", "12.50"));
    let holding = store.add_event_batch(batch).await;
    let stored = Some(seq(1)?);
    ensure(
        matches!(&holding, Err(Error::EventAlreadyExists(exists)) if exists.seq == stored),
        || format!("a batch holding a stored event: {holding:?}"),
    )
}

/// The erasure of one aggregate deletes its events and no other's, and its
/// event IDs can be appended again.
pub(crate) async fn erase(store: &DurableObjectStore) -> Outcome {
    let mut batch = EventBatch::new();
    batch.push(quote("delivery-1", "quote-1", "acme", "12.50").with_namespace("quotes"));
    batch.push(quote("delivery-2", "quote-2", "fastline", "9.99").with_namespace("quotes"));
    batch.push(quote("delivery-1", "quote-3", "fastline", "10.50").with_namespace("quotes"));
    add_batch(store, batch).await?;
    let scope = EraseScope::new("default", "quotes", "delivery", "delivery-1")
        .map_err(|error| format!("the scope: {error:?}"))?;
    let erased = store
        .erase_aggregate_events(&scope)
        .await
        .map_err(|error| format!("the erasure: {error:?}"))?;
    same(erased, 2, "the events erased")?;
    same(
        read(store, Vec::new(), QueryOptions::default()).await?,
        vec![2],
        "the events left",
    )?;
    let again = add(
        store,
        quote("delivery-1", "quote-1", "acme", "12.50").with_namespace("quotes"),
    )
    .await?;
    same(again, 4, "the sequence of the ID appended again")?;
    Ok(format!(
        "erased {erased} events of one aggregate; the other's kept"
    ))
}

/// The snapshot append hands its builder the events the filters accept
/// and appends what it builds.
pub(crate) async fn snapshot(store: &DurableObjectStore) -> Outcome {
    let mut batch = EventBatch::new();
    batch.push(quote("delivery-1", "quote-1", "acme", "12.50"));
    batch.push(quote("delivery-2", "quote-2", "fastline", "9.99"));
    batch.push(quote("delivery-1", "quote-3", "fastline", "10.50"));
    add_batch(store, batch).await?;
    let filter = Filter::default().with_aggregate_ids(["delivery-1"]);
    let appended = store
        .append_event_from_snapshot(vec![filter], |mut snapshot| async move {
            let mut count = 0_u32;
            while let Some(item) = within(snapshot.next(), "the snapshot").await? {
                item.map_err(|error| format!("the snapshot: {error:?}"))?;
                count += 1;
            }
            Ok::<_, String>(quote(
                "delivery-1",
                "summary-1",
                "quotes",
                &count.to_string(),
            ))
        })
        .await
        .map_err(|error| format!("the snapshot append: {error:?}"))?;
    same(appended.get(), 4, "the snapshot's sequence")?;
    let summary = get(store, 4).await?;
    same(
        summary.data.get(),
        r#"{"carrier":"quotes","price":"2"}"#,
        "the summary built from two events",
    )?;
    Ok("the snapshot's builder saw two events and its event was appended".to_owned())
}
