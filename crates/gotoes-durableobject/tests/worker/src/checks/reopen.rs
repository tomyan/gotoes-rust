//! A store reopened on the same storage by a new object instance: the
//! runner calls `reopen-write`, restarts workerd on the same persisted
//! storage, and calls `reopen-read` on the same `Fork` object, whose
//! constructor has opened its store again.

use futures_util::StreamExt;
use gotoes::{Delivery, EventStore, QueryOptions, Start};
use gotoes_durableobject::{DurableObjectStore, OpenError, OpenOptions, QueryStream};
use worker::{SqlStorageValue, State};

use super::Call;
use super::support::{Outcome, add, ensure, quote, read, same, seq, sql, within};
use crate::FORK_SEED;

/// The last sequence the client of `reopen-read` was given before the
/// restart.
const SAVED: i64 = FORK_SEED + 2;

/// Three events appended to a fork seeded after [`FORK_SEED`]: sequences
/// [`FORK_SEED`] + 1 to + 3. A client is taken to have seen up to
/// [`SAVED`].
pub(crate) async fn write(call: &Call<'_>) -> Outcome {
    for id in ["quote-1", "quote-2", "quote-3"] {
        add(call.store, quote("delivery-1", id, "acme", "12.50")).await?;
    }
    same(
        counter(call.state)?,
        (FORK_SEED + 3, Some(FORK_SEED)),
        "the counter and seed",
    )?;
    Ok(format!(
        "three events stored after {FORK_SEED}; the client saw up to {SAVED}"
    ))
}

/// The counter's highest sequence given and its seed, as stored.
pub(crate) fn counter(state: &State) -> Result<(i64, Option<i64>), String> {
    let rows = sql(
        state,
        "SELECT last_seq, seed FROM gotoes_sequence_counter",
        Vec::new(),
    )?;
    match rows.as_slice() {
        [row] => match row.as_slice() {
            [
                SqlStorageValue::Integer(last),
                SqlStorageValue::Integer(seed),
            ] => Ok((*last, Some(*seed))),
            [SqlStorageValue::Integer(last), SqlStorageValue::Null] => Ok((*last, None)),
            other => Err(format!("the counter's row: {other:?}")),
        },
        other => Err(format!("the counter's rows: {other:?}")),
    }
}

/// After the restart: the schema version, the counter and the seed read
/// back; the seed is checked, not applied, at a second open; a read and a
/// live read from `AfterSeq(saved)` give exactly the events after it.
pub(crate) async fn read_back(call: &Call<'_>) -> Outcome {
    let saved = call
        .url
        .query_pairs()
        .find(|(name, _)| name == "saved")
        .and_then(|(_, value)| value.parse::<i64>().ok());
    same(saved, Some(SAVED), "the saved sequence the runner gives")?;
    reopened(call.state)?;
    resumed(call.store).await?;
    let all = read(call.store, Vec::new(), QueryOptions::default()).await?;
    same(
        all,
        (FORK_SEED + 1..=FORK_SEED + 4).collect(),
        "every event",
    )?;
    Ok("the version, counter, seed and events read back after the restart".to_owned())
}

/// A read, then a live read, from `AfterSeq(SAVED)`: the one event the
/// client has not seen, then one appended after the restart.
async fn resumed(store: &DurableObjectStore) -> Result<(), String> {
    let after = QueryOptions::default().with_start(Start::AfterSeq(seq(SAVED)?));
    same(
        read(store, Vec::new(), after.clone()).await?,
        vec![FORK_SEED + 3],
        "AfterSeq(saved)",
    )?;
    let mut live = store
        .query_events(Vec::new(), after.with_delivery(Delivery::Live))
        .await;
    next_is(&mut live, FORK_SEED + 3, "the unseen event").await?;
    let appended = add(store, quote("delivery-1", "quote-4", "acme", "12.50")).await?;
    same(appended, FORK_SEED + 4, "the sequence after the restart")?;
    next_is(&mut live, appended, "the event appended after the restart").await
}

/// `Ok` when the next event of `live` has the sequence `expected`.
async fn next_is(live: &mut QueryStream, expected: i64, what: &str) -> Result<(), String> {
    let next = within(live.next(), what).await?;
    ensure(
        matches!(&next, Some(Ok(item)) if item.event.metadata.seq.get() == expected),
        || format!("{what}: {next:?}"),
    )
}

/// The schema version, counter and seed as stored; then a second open of
/// the storage: with the same seed, or none, it is taken;
/// with another, it is refused as a mismatch, and nothing is changed.
fn reopened(state: &State) -> Result<(), String> {
    let version = sql(
        state,
        "SELECT version FROM gotoes_schema_version",
        Vec::new(),
    )?;
    same(
        format!("{version:?}"),
        "[[Integer(1)]]".to_owned(),
        "the schema version",
    )?;
    same(
        counter(state)?,
        (FORK_SEED + 3, Some(FORK_SEED)),
        "the counter and seed",
    )?;
    let same_seed = OpenOptions::new()
        .seeded_after(seq(FORK_SEED)?)
        .open(state.storage());
    ensure(same_seed.is_ok(), || {
        format!("a second open with the same seed: {same_seed:?}")
    })?;
    let no_seed = OpenOptions::new().open(state.storage());
    ensure(no_seed.is_ok(), || {
        format!("a second open with no seed: {no_seed:?}")
    })?;
    let other = OpenOptions::new()
        .seeded_after(seq(FORK_SEED + 1)?)
        .open(state.storage());
    ensure(mismatch(&other, FORK_SEED + 1), || {
        format!("a second open with another seed: {other:?}")
    })?;
    same(
        counter(state)?,
        (FORK_SEED + 3, Some(FORK_SEED)),
        "the counter after the refused open",
    )
}

/// Whether `open` was refused as a mismatch of `seed` with [`FORK_SEED`].
pub(crate) fn mismatch(open: &Result<DurableObjectStore, OpenError>, seed: i64) -> bool {
    matches!(
        open,
        Err(OpenError::SeedMismatch { seed: asked, stored })
            if asked.get() == seed && stored.map(gotoes::Seq::get) == Some(FORK_SEED)
    )
}
