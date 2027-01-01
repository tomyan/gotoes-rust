//! The limits a Durable Object puts on the store: the size of an event's
//! row (founder decision 100), and the sequences, which stop at
//! `SEQ_LIMIT`, 2^53 − 1, the largest integer a JavaScript number holds
//! exactly.

use gotoes::{Event, EventBatch, EventStore, QueryOptions, Seq, Start};
use gotoes_durableobject::{DurableObjectStore, EVENT_SIZE_LIMIT, Error, SEQ_LIMIT};
use worker::{SqlStorageValue, State};

use super::Call;
use super::support::{Outcome, add, add_batch, ensure, get, quote, read, same, seq, sql};

/// An event's size as `EVENT_SIZE_LIMIT` counts it: the bytes of its text
/// columns and 8 for each of its eight integer columns
/// (`gotoes-durableobject/src/limits.rs`).
fn row_size(event: &Event) -> usize {
    let metadata = &event.metadata;
    let texts = [
        metadata.owner.as_str(),
        metadata.namespace.as_str(),
        metadata.aggregate_type.as_str(),
        metadata.aggregate_id.as_str(),
        metadata.id.as_str(),
        metadata.schema_type.as_str(),
        metadata.origin.actor.as_str(),
        metadata.origin.agent.as_deref().unwrap_or(""),
        event.data.get(),
    ];
    texts.iter().map(|text| text.len()).sum::<usize>() + 64
}

/// An event of exactly [`EVENT_SIZE_LIMIT`] bytes is stored and read back
/// whole; a batch whose second event is one byte over is refused as
/// `EventTooLarge` at position 1, and nothing of it is stored.
pub(crate) async fn size(call: &Call<'_>) -> Outcome {
    let store = call.store;
    let small = get(
        store,
        add(store, quote("delivery-1", "event-0", "acme", "1")).await?,
    )
    .await?;
    let largest = format!("acme{}", "x".repeat(EVENT_SIZE_LIMIT - row_size(&small)));
    let read_back = get(
        store,
        add(store, quote("delivery-1", "event-1", &largest, "1")).await?,
    )
    .await?;
    same(
        row_size(&read_back),
        EVENT_SIZE_LIMIT,
        "the size of the event read back",
    )?;
    let expected = format!(r#"{{"carrier":"{largest}","price":"1"}}"#);
    ensure(read_back.data.get() == expected, || {
        format!(
            "the event of the limit's payload read back differs ({} bytes)",
            read_back.data.get().len()
        )
    })?;
    one_over(store, &format!("{largest}x")).await?;
    same(
        read(store, Vec::new(), QueryOptions::default()).await?,
        vec![1, 2],
        "the events stored",
    )?;
    let lengths = string_limit(call.state);
    Ok(format!(
        "an event of {EVENT_SIZE_LIMIT} bytes stored and read back; one byte over refused; {lengths}"
    ))
}

/// A batch whose second event, a quote from `carrier`, is one byte over
/// the limit is refused as `EventTooLarge` at position 1.
async fn one_over(store: &DurableObjectStore, carrier: &str) -> Result<(), String> {
    let mut batch = EventBatch::new();
    batch.push(quote("delivery-1", "event-2", "acme", "2"));
    batch.push(quote("delivery-1", "event-3", carrier, "1"));
    let refused = store.add_event_batch(batch).await;
    ensure(
        matches!(
            refused,
            Err(Error::EventTooLarge { position: 1, size, limit: EVENT_SIZE_LIMIT }) if size == EVENT_SIZE_LIMIT + 1
        ),
        || format!("a batch with an event one byte over the limit: {refused:?}"),
    )
}

/// What workerd does with strings around the limits Cloudflare's page may
/// mean (2 MB, 8 × 10^6 and 8 × 2^20 bytes), reported, not judged
/// (`TIDY.md`, "2026-12-31, slice DO2", item 4).
fn string_limit(state: &State) -> String {
    [2_000_001_usize, 8_000_001, 8_388_609]
        .iter()
        .map(|&bytes| {
            let text = SqlStorageValue::String("x".repeat(bytes));
            match sql(state, "SELECT length(?)", vec![text]) {
                Ok(rows) => format!("a string of {bytes} bytes: {rows:?}"),
                Err(error) => format!("a string of {bytes} bytes: refused ({error})"),
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// A batch of quotes for `delivery-1`, one for each event ID.
fn quotes(ids: &[&str]) -> EventBatch {
    let mut batch = EventBatch::new();
    for id in ids {
        batch.push(quote("delivery-1", id, "acme", "12.50"));
    }
    batch
}

/// On a `NearCap` object, seeded three sequences below [`SEQ_LIMIT`]: a
/// batch that needs four sequences is refused whole; three events are
/// given the last three sequences, read back exactly; the next append is
/// refused.
pub(crate) async fn cap(store: &DurableObjectStore) -> Outcome {
    exhausted(store, &["quote-1", "quote-2", "quote-3", "quote-4"]).await?;
    same(
        read(store, Vec::new(), QueryOptions::default()).await?,
        vec![],
        "the events after the refusal",
    )?;
    let first = add_batch(store, quotes(&["quote-1", "quote-2"])).await?;
    same(
        first,
        vec![SEQ_LIMIT - 2, SEQ_LIMIT - 1],
        "the batch's sequences",
    )?;
    let last = add(store, quote("delivery-1", "quote-3", "acme", "12.50")).await?;
    same(
        get(store, last).await?.metadata.seq.get(),
        SEQ_LIMIT,
        "the last event's sequence read back",
    )?;
    exhausted(store, &["quote-4"]).await?;
    cap_reads(store).await?;
    Ok("the last three sequences given and read back exactly; the next refused".to_owned())
}

/// A batch of quotes with the event IDs `ids` is refused: no sequences are
/// left for it.
async fn exhausted(store: &DurableObjectStore, ids: &[&str]) -> Result<(), String> {
    let refused = store.add_event_batch(quotes(ids)).await;
    ensure(matches!(refused, Err(Error::SequencesExhausted)), || {
        format!(
            "a batch of {} past the sequences left: {refused:?}",
            ids.len()
        )
    })
}

/// Reads of the last three sequences.
async fn cap_reads(store: &DurableObjectStore) -> Result<(), String> {
    let below = seq(SEQ_LIMIT - 1)?;
    let cases = [
        (
            "AfterSeq(SEQ_LIMIT - 1)",
            QueryOptions::default().with_start(Start::AfterSeq(below)),
            vec![SEQ_LIMIT],
        ),
        (
            "to_seq(SEQ_LIMIT - 1)",
            QueryOptions::default().with_to_seq(below),
            vec![SEQ_LIMIT - 2, SEQ_LIMIT - 1],
        ),
        (
            "Now",
            QueryOptions::default().with_start(Start::Now),
            vec![],
        ),
    ];
    for (name, options, expected) in cases {
        same(read(store, Vec::new(), options).await?, expected, name)?;
    }
    Ok(())
}

/// 2^53 + 1, the first integer above [`SEQ_LIMIT`] a JavaScript number
/// does not hold exactly: a number rounds it to 2^53.
const ABOVE: i64 = SEQ_LIMIT + 2;

/// On a `NearCap` object: sequences above [`SEQ_LIMIT`] are compared
/// exactly, not rounded to a number. A copy of the store's last row is put
/// at sequence 2^53 + 1 by the object's own SQL: `AfterSeq(2^53 + 1)`
/// selects nothing, where a rounded bound would select the copy, and
/// `AfterSeq(2^53)` reaches the copy, whose sequence the storage gives as
/// a number, refused as `Real` in the `seq` column; 2^53 is neither found
/// nor assigned.
pub(crate) async fn integers(call: &Call<'_>) -> Outcome {
    let store = call.store;
    let seqs = add_batch(store, quotes(&["quote-1", "quote-2", "quote-3"])).await?;
    same(
        seqs,
        vec![SEQ_LIMIT - 2, SEQ_LIMIT - 1, SEQ_LIMIT],
        "the sequences",
    )?;
    sql(call.state, &copy_to(ABOVE), Vec::new())?;
    let above = Seq::try_from(ABOVE).map_err(|error| format!("{ABOVE}: {error}"))?;
    let after_above = QueryOptions::default().with_start(Start::AfterSeq(above));
    same(
        read(store, Vec::new(), after_above).await?,
        vec![],
        "AfterSeq(2^53 + 1) with a row at 2^53 + 1",
    )?;
    let two_53 = seq(ABOVE - 1)?;
    let reached = read(
        store,
        Vec::new(),
        QueryOptions::default().with_start(Start::AfterSeq(two_53)),
    )
    .await;
    let refusal = "a historical read failed: Storage { detail: \"Invalid column type Real at index: 0, name: seq\" }";
    ensure(
        reached.as_ref().err().map(String::as_str) == Some(refusal),
        || format!("AfterSeq(2^53) gave {reached:?}, not the copied row's refusal"),
    )?;
    unassigned(store, two_53).await?;
    let raw = remove_copy(call.state)?;
    Ok(format!(
        "sequences above SEQ_LIMIT compared exactly; the row at 2^53 + 1 read by the store: {}; by the object's SQL: {raw}",
        reached.err().unwrap_or_default()
    ))
}

/// The copy at [`ABOVE`] as the object's SQL reads it, then deleted.
fn remove_copy(state: &State) -> Result<String, String> {
    let raw = sql(
        state,
        &format!("SELECT seq FROM gotoes_events WHERE seq > {SEQ_LIMIT}"),
        Vec::new(),
    );
    sql(
        state,
        &format!("DELETE FROM gotoes_events WHERE seq = {ABOVE}"),
        Vec::new(),
    )?;
    Ok(format!("{raw:?}"))
}

/// The statement that copies the row at [`SEQ_LIMIT`] to `seq`, with
/// another event ID.
fn copy_to(seq: i64) -> String {
    format!(
        "INSERT INTO gotoes_events SELECT {seq}, owner, namespace, aggregate_type, aggregate_id, \
         'copy', schema_type, created_seconds, created_nanos, created_offset, erasure, \
         expires_seconds, expires_nanos, expires_offset, actor, agent, data \
         FROM gotoes_events WHERE seq = {SEQ_LIMIT}"
    )
}

/// `seq`, above the store's sequences, is neither found nor assigned.
async fn unassigned(store: &DurableObjectStore, seq: Seq) -> Result<(), String> {
    let missing = store.event_by_seq(seq).await;
    ensure(matches!(missing, Err(Error::EventNotFound(_))), || {
        format!("event_by_seq({seq}): {missing:?}")
    })?;
    let waited = store.wait_for_sequence(seq).await;
    ensure(
        matches!(waited, Err(Error::SequenceNotAvailable { .. })),
        || format!("wait_for_sequence({seq}): {waited:?}"),
    )
}
