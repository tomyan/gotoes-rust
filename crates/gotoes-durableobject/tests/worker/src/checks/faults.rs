//! The store when the storage refuses part of its work: a batch whose
//! second insert the storage refuses is rolled back whole, with the alarm
//! already asked for before it ran; a `run_alarm` whose read fails sets
//! the alarm one `INTERVAL` on.

use std::time::Duration;

use gotoes::expired_erasure::INTERVAL;
use gotoes::{Clock, ErasureConfig, EventBatch, EventStore, QueryOptions};
use gotoes_durableobject::{Error, WorkersClock};

use super::Call;
use super::alarm::{alarm_for, millis};
use super::reopen::counter;
use super::support::{Outcome, add, alarm, ensure, quote, read, same, sql};

/// A trigger that makes the storage refuse the insert of the event
/// `quote-2`, as a storage limit would refuse a row part way through a
/// batch.
const REFUSE: &str = "CREATE TRIGGER gotoes_check_refuse BEFORE INSERT ON gotoes_events \
     WHEN NEW.id = 'quote-2' BEGIN SELECT RAISE(ABORT, 'quote-2 refused'); END";

/// A batch of `quote-1`, expiring in two hours, and `quote-2`, whose
/// insert the storage refuses: the append is `Error::Storage`, no event is
/// stored and the counter is unchanged, so the next append is given 1;
/// the alarm for `quote-1`'s expiry was set before the append ran.
pub(crate) async fn rollback(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    sql(state, REFUSE, Vec::new())?;
    let expires = WorkersClock.now() + Duration::from_hours(2);
    let mut batch = EventBatch::new();
    batch.push(
        quote("delivery-1", "quote-1", "acme", "12.50").with_erasure(ErasureConfig::at(expires)),
    );
    batch.push(quote("delivery-1", "quote-2", "fastline", "9.99"));
    let refused = store.add_event_batch(batch).await;
    ensure(
        matches!(&refused, Err(Error::Storage { detail }) if detail.contains("quote-2 refused")),
        || format!("the refused batch gave {refused:?}"),
    )?;
    same(
        read(store, Vec::new(), QueryOptions::default()).await?,
        vec![],
        "the events stored",
    )?;
    same(counter(state)?, (0, None), "the counter and seed")?;
    same(alarm(state).await?, Some(alarm_for(expires)), "the alarm")?;
    sql(state, "DROP TRIGGER gotoes_check_refuse", Vec::new())?;
    same(
        add(store, quote("delivery-1", "quote-1", "acme", "12.50")).await?,
        1,
        "the next sequence",
    )?;
    Ok(
        "a batch refused at its second insert stored nothing; the alarm was asked for first"
            .to_owned(),
    )
}

/// An event expiring in an hour whose `expires_nanos` the object's own SQL
/// makes a real: `run_alarm` is `Error::Storage`, and the alarm is then
/// one `INTERVAL` from the time of the call, rounded up to the
/// millisecond, in place of the event's later alarm.
pub(crate) async fn retry(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    let expires = WorkersClock.now() + Duration::from_hours(1);
    let params = quote("delivery-1", "quote-1", "acme", "12.50");
    add(store, params.with_erasure(ErasureConfig::at(expires))).await?;
    sql(
        state,
        "UPDATE gotoes_events SET expires_nanos = 1.5",
        Vec::new(),
    )?;
    let interval = i64::try_from(INTERVAL.as_millis()).map_err(|error| error.to_string())?;
    let before = millis(WorkersClock.now());
    let ran = store.run_alarm().await;
    let after = millis(WorkersClock.now());
    ensure(matches!(ran, Err(Error::Storage { .. })), || {
        format!("run_alarm on a damaged row gave {ran:?}")
    })?;
    let set = alarm(state).await?;
    ensure(
        set.is_some_and(|at| (before + interval..=after + interval + 1).contains(&at)),
        || format!("the alarm after the failed run: {set:?}, not {interval} ms after {before}"),
    )?;
    sql(state, "DELETE FROM gotoes_events", Vec::new())?;
    Ok(format!(
        "run_alarm refused the damaged row ({ran:?}); the alarm set one interval on"
    ))
}
