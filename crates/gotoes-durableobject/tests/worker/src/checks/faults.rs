//! The store when the storage refuses part of its work: a batch whose
//! second insert the storage refuses is rolled back whole, with the alarm
//! already asked for before it ran; a `run_alarm` whose read fails sets
//! the alarm one `INTERVAL` on; an append whose alarm the storage refuses
//! is refused and stores nothing; tables the store did not write are
//! refused at open.

use std::time::Duration;

use gotoes::expired_erasure::INTERVAL;
use gotoes::{Clock, ErasureConfig, EventBatch, EventStore, QueryOptions};
use gotoes_durableobject::{DurableObjectStore, Error, OpenError, UnusableDatabase, WorkersClock};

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
    let refusal = "Invalid column type Real at index: 1, name: expires_nanos";
    ensure(
        matches!(&ran, Err(Error::Storage { detail }) if detail == refusal),
        || format!("run_alarm on a damaged row gave {ran:?}"),
    )?;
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

/// An expiry whose alarm workerd refuses: `setAlarm` throws "This API
/// doesn't support dates after 2189." (workerd under wrangler 4.177.0,
/// slice T26).
const PAST_2189: time::OffsetDateTime = time::macros::datetime!(9999-12-31 23:50 UTC);

/// An append of an event expiring at [`PAST_2189`], whose alarm the
/// storage refuses: the append is `Error::Storage` with the storage's
/// text, nothing is stored and no alarm is set; the store then reads the
/// alarm again, and the next append is given 1. The only way found to
/// make workerd refuse `setAlarm` (`TIDY.md`, "2027-01-01, slice T26":
/// V25 and N11 of `reviews/DO3/adversary.md`). Whether an expiry past 2189
/// should be refused on Durable Objects is the founder's (same entry).
pub(crate) async fn alarm_refused(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    let params = quote("delivery-1", "quote-1", "acme", "12.50");
    let refused = store
        .add_event(params.with_erasure(ErasureConfig::at(PAST_2189)))
        .await;
    ensure(
        matches!(&refused, Err(Error::Storage { detail }) if detail.contains("dates after 2189")),
        || format!("the append whose alarm is refused gave {refused:?}"),
    )?;
    same(
        read(store, Vec::new(), QueryOptions::default()).await?,
        vec![],
        "the events stored",
    )?;
    same(counter(state)?, (0, None), "the counter and seed")?;
    same(alarm(state).await?, None, "the alarm")?;
    same(
        add(store, quote("delivery-1", "quote-1", "acme", "12.50")).await?,
        1,
        "the next sequence",
    )?;
    Ok(format!(
        "the append whose alarm the storage refused gave {refused:?} and stored nothing"
    ))
}

/// The store's refusals of tables it did not write, on workerd's storage
/// (slice SQ3): the events table without the column `agent` is refused at
/// a second open as `MissingColumn`, read with `PRAGMA table_info`; with
/// the column back and the schema version 2, as `UnknownSchemaVersion`.
pub(crate) async fn unusable(call: &Call<'_>) -> Outcome {
    let state = call.state;
    add(call.store, quote("delivery-1", "quote-1", "acme", "12.50")).await?;
    sql(
        state,
        "ALTER TABLE gotoes_events DROP COLUMN agent",
        Vec::new(),
    )?;
    let refused = DurableObjectStore::open(state.storage());
    let missing = UnusableDatabase::MissingColumn {
        table: "gotoes_events",
        column: "agent",
    };
    ensure(
        matches!(&refused, Err(OpenError::Unusable(reason)) if *reason == missing),
        || format!("the open of the table without `agent` gave {refused:?}"),
    )?;
    sql(
        state,
        "ALTER TABLE gotoes_events ADD COLUMN agent TEXT",
        Vec::new(),
    )?;
    sql(
        state,
        "UPDATE gotoes_schema_version SET version = 2",
        Vec::new(),
    )?;
    let later = DurableObjectStore::open(state.storage());
    let version = UnusableDatabase::UnknownSchemaVersion { found: 2 };
    ensure(
        matches!(&later, Err(OpenError::Unusable(reason)) if *reason == version),
        || format!("the open of version 2 gave {later:?}"),
    )?;
    Ok("a missing column and a later schema version were refused at open".to_owned())
}
