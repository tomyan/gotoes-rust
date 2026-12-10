//! Append latency: the time one call to append takes, from the call to its
//! return, for one event at a time or for a batch. The calls are made one
//! after another, never two at once.

use std::time::Instant;

use gotoes::{EventStore, Seq};

use crate::deadline::within;
use crate::error::BenchError;
use crate::quote::{batch, quote};
use crate::stats::nanos;

#[cfg(test)]
mod tests;

/// The duration in nanoseconds of each of `count` appends of `size`
/// events to `store`, after `warmup` appends that are made the same way
/// and not counted. A size of 1 appends with `add_event`, any other with
/// `add_event_batch`.
///
/// The events are made before the clock starts, so a sample is the call
/// alone. Each call has the deadline
/// [`CALL_DEADLINE`](crate::deadline::CALL_DEADLINE): its deadline is set
/// before the clock starts, and Tokio makes and registers its timer the
/// first time the call waits, which is inside the span timed. Each call must return as many
/// sequences as it appended, each above the last sequence returned before
/// it; otherwise the measurement fails, as it does at the first error.
pub(crate) async fn measure_appends<S: EventStore>(
    store: &S,
    size: usize,
    warmup: usize,
    count: usize,
) -> Result<Vec<i64>, BenchError> {
    let mut samples = Vec::with_capacity(count);
    let mut last = None;
    for call in 0..warmup + count {
        let (sequences, took) = timed_append(store, call * size, size).await?;
        last = check_sequences(last, &sequences, size)?;
        if call >= warmup {
            samples.push(took);
        }
    }
    Ok(samples)
}

/// Appends the `size` quotes numbered from `first` and returns their
/// sequences with the call's duration in nanoseconds.
async fn timed_append<S: EventStore>(
    store: &S,
    first: usize,
    size: usize,
) -> Result<(Vec<Seq>, i64), BenchError> {
    let failed = |error: S::Error| BenchError::new(format!("an append failed: {error}"));
    if size == 1 {
        let params = quote(first);
        let (seq, took) = within("an append", async {
            let started = Instant::now();
            let seq = store.add_event(params).await;
            (seq, nanos(started.elapsed()))
        })
        .await?;
        Ok((vec![seq.map_err(failed)?], took))
    } else {
        let events = batch(first, size);
        let (sequences, took) = within("an append", async {
            let started = Instant::now();
            let sequences = store.add_event_batch(events).await;
            (sequences, nanos(started.elapsed()))
        })
        .await?;
        Ok((sequences.map_err(failed)?, took))
    }
}

/// The last of `sequences`, when they are `size` sequences each above the
/// one before, the first above `last`.
fn check_sequences(
    last: Option<Seq>,
    sequences: &[Seq],
    size: usize,
) -> Result<Option<Seq>, BenchError> {
    if sequences.len() != size {
        return Err(BenchError::new(format!(
            "an append of {size} events returned {} sequences",
            sequences.len()
        )));
    }
    let mut previous = last;
    for &seq in sequences {
        if previous.is_some_and(|before| seq <= before) {
            return Err(BenchError::new(format!(
                "an append returned sequence {seq} after {previous:?}"
            )));
        }
        previous = Some(seq);
    }
    Ok(previous)
}
