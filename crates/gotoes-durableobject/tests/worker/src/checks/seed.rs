//! A store seeded after S (founder decision 97): its first event is
//! S + 1, the sequences up to S read as erased ones, and an open with
//! another seed, or one above `SEQ_LIMIT`, is refused.

use gotoes::{EventStore, QueryOptions, Start};
use gotoes_durableobject::{DurableObjectStore, Error, OpenError, OpenOptions, SEQ_LIMIT};
use worker::State;

use super::Call;
use super::queries::at_least;
use super::reopen::mismatch;
use super::support::{Outcome, add, ensure, quote, read, same, seq};
use crate::FORK_SEED;

/// On a `Fork` object, seeded after [`FORK_SEED`] by its constructor.
pub(crate) async fn seeded(call: &Call<'_>) -> Outcome {
    let first = add(call.store, quote("delivery-1", "quote-1", "acme", "12.50")).await?;
    same(first, FORK_SEED + 1, "the first sequence of a seeded store")?;
    before_the_seed(call.store).await?;
    refused_opens(call.state)?;
    let next = add(call.store, quote("delivery-1", "quote-2", "acme", "12.75")).await?;
    same(next, FORK_SEED + 2, "the sequence after the refused opens")?;
    Ok(format!(
        "first event {}, sequences up to {FORK_SEED} read as erased",
        FORK_SEED + 1
    ))
}

/// The sequences up to the seed: not found, assigned, and not refused by a
/// read that must include them.
async fn before_the_seed(store: &DurableObjectStore) -> Result<(), String> {
    for before in [1, FORK_SEED] {
        let read = store.event_by_seq(seq(before)?).await;
        ensure(matches!(read, Err(Error::EventNotFound(_))), || {
            format!("event_by_seq({before}) at or below the seed: {read:?}")
        })?;
    }
    let waited = store.wait_for_sequence(seq(FORK_SEED)?).await;
    ensure(waited.is_ok(), || {
        format!("wait_for_sequence of the seed: {waited:?}")
    })?;
    let cases = [
        (
            "AfterSeq(5)",
            QueryOptions::default().with_start(Start::AfterSeq(seq(5)?)),
        ),
        ("at_least(the seed)", at_least(seq(FORK_SEED)?)),
    ];
    for (name, options) in cases {
        same(
            read(store, Vec::new(), options).await?,
            vec![FORK_SEED + 1],
            name,
        )?;
    }
    Ok(())
}

/// An open with another seed is a mismatch; one with a seed above
/// `SEQ_LIMIT` is out of range.
fn refused_opens(state: &State) -> Result<(), String> {
    let other = OpenOptions::new()
        .seeded_after(seq(FORK_SEED - 1)?)
        .open(state.storage());
    ensure(mismatch(&other, FORK_SEED - 1), || {
        format!("an open with another seed: {other:?}")
    })?;
    let above = seq(SEQ_LIMIT + 1)?;
    let refused = OpenOptions::new().seeded_after(above).open(state.storage());
    ensure(
        matches!(&refused, Err(OpenError::SeedOutOfRange { seed }) if *seed == above),
        || format!("an open with a seed above SEQ_LIMIT: {refused:?}"),
    )
}
