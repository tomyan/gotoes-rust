//! The erasure alarm (founder decision 99): an append whose events carry
//! an erasure time sets the object's alarm, only ever earlier; `run_alarm`
//! erases what is due and sets the alarm for the next expiry; and, in the
//! object's `alarm()` handler, `getAlarm` gives no alarm before
//! `run_alarm` sets the next (`TIDY.md`, "2026-12-31, slice DO2",
//! item 11).

use std::time::Duration;

use gotoes::expired_erasure::MARGIN;
use gotoes::{Clock, ErasureConfig, EventStore, QueryOptions};
use gotoes_durableobject::{DurableObjectStore, Error, OpenError, WorkersClock};
use time::OffsetDateTime;
use worker::{Response, Result, State};

use super::Call;

use super::support::{Outcome, add, alarm, quote, read, same};

/// The key of the object's key-value storage under which `alarm-arm`
/// keeps what the alarm is expected to do.
const EXPECTED: &str = "alarm-expected";

/// The key under which the `alarm()` handler keeps what it saw.
const RECORD: &str = "alarm-record";

/// How long after `alarm-arm` its first event becomes erasable, and so when
/// the alarm fires: long enough for the arm's request to have returned,
/// short enough that the check waits little.
const FIRES_AFTER: Duration = Duration::from_millis(1500);

/// The alarm time, in milliseconds since 1970, of an event that expires at
/// `expires`: the first whole millisecond after `expires` and the margin
/// (`MAPPING.md`, Area O, the `run_alarm` row).
pub(crate) fn alarm_for(expires: OffsetDateTime) -> i64 {
    let due = expires.unix_timestamp_nanos() + MARGIN.as_nanos().cast_signed();
    i64::try_from(due.div_euclid(1_000_000) + 1).unwrap_or(i64::MAX)
}

/// `time` in milliseconds since 1970.
pub(crate) fn millis(time: OffsetDateTime) -> i64 {
    i64::try_from(time.unix_timestamp_nanos().div_euclid(1_000_000)).unwrap_or(i64::MAX)
}

/// An append of a quote for `delivery-1` with the event ID `id`, expiring
/// at `expires` when given.
async fn append(
    store: &DurableObjectStore,
    id: &str,
    expires: Option<OffsetDateTime>,
) -> std::result::Result<i64, String> {
    let params = quote("delivery-1", id, "acme", "12.50");
    match expires {
        Some(expires) => add(store, params.with_erasure(ErasureConfig::at(expires))).await,
        None => add(store, params).await,
    }
}

/// An idle store sets no alarm; an append with an erasure time sets it;
/// a later expiry leaves it; an earlier one moves it earlier; `run_alarm`
/// with nothing due erases nothing and returns the alarm's time.
pub(crate) async fn set(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    same(alarm(state).await?, None, "the alarm after open")?;
    let now = WorkersClock.now();
    let [half, hour, two] = [1800, 3600, 7200].map(|seconds| now + Duration::from_secs(seconds));
    let steps = [
        ("no erasure time", None, None),
        ("an expiry in an hour", Some(hour), Some(hour)),
        ("a later expiry", Some(two), Some(hour)),
        ("an earlier expiry", Some(half), Some(half)),
    ];
    for (id, (what, expires, alarmed)) in steps.into_iter().enumerate() {
        append(store, &format!("quote-{id}"), expires).await?;
        same(
            alarm(state).await?,
            alarmed.map(alarm_for),
            &format!("the alarm after {what}"),
        )?;
    }
    nothing_due(call, alarm_for(half)).await?;
    Ok(format!(
        "the alarm set at {} and moved only earlier",
        alarm_for(half)
    ))
}

/// `run_alarm` with nothing due, on the four events of `set` whose alarm
/// is `at`: it erases nothing, returns `at` and leaves the alarm there.
async fn nothing_due(call: &Call<'_>, at: i64) -> std::result::Result<(), String> {
    let next = call
        .store
        .run_alarm()
        .await
        .map_err(|error| format!("run_alarm with nothing due: {error:?}"))?;
    same(next.map(millis), Some(at), "run_alarm's next time")?;
    same(
        alarm(call.state).await?,
        Some(at),
        "the alarm after run_alarm",
    )?;
    let kept = read(call.store, Vec::new(), QueryOptions::default()).await?;
    same(
        kept,
        vec![1, 2, 3, 4],
        "the events after run_alarm with nothing due",
    )
}

/// The application's own alarm: an earlier one is left by an append; a
/// later one, set behind the store's back, is brought earlier by
/// `run_alarm`, as the store's documentation tells the application to
/// call it.
pub(crate) async fn own(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    let now = WorkersClock.now();
    let own_time = millis(now + Duration::from_mins(10));
    set_alarm(state, own_time).await?;
    let hour = now + Duration::from_hours(1);
    append(store, "quote-1", Some(hour)).await?;
    same(
        alarm(state).await?,
        Some(own_time),
        "the application's earlier alarm after an append",
    )?;
    set_alarm(state, millis(now + Duration::from_hours(3))).await?;
    let next = store
        .run_alarm()
        .await
        .map_err(|error| format!("run_alarm after a later alarm was set: {error:?}"))?;
    same(
        next.map(millis),
        Some(alarm_for(hour)),
        "run_alarm's next time",
    )?;
    same(
        alarm(state).await?,
        Some(alarm_for(hour)),
        "the alarm after run_alarm",
    )?;
    Ok("the application's earlier alarm kept; a later one brought back".to_owned())
}

/// Sets the object's alarm to `at`, as an application's own code would.
pub(crate) async fn set_alarm(state: &State, at: i64) -> std::result::Result<(), String> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "an alarm time in milliseconds since 1970 is far below 2^53, held exactly"
    )]
    let at = at as f64;
    let date = worker::js_sys::Date::new(&worker::wasm_bindgen::JsValue::from_f64(at));
    state
        .storage()
        .set_alarm(worker::ScheduledTime::new(date))
        .await
        .map_err(|error| format!("setAlarm: {error}"))
}

/// What `alarm-arm` expects the alarm to do, kept for `alarm-record`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Expected {
    /// The sequence of the event erasable when the alarm fires.
    erased: i64,
    /// The sequences of the events it must keep.
    kept: Vec<i64>,
    /// The alarm time `run_alarm` is to return and set, if any.
    next: Option<i64>,
}

/// What the `alarm()` handler saw.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Record {
    /// `getAlarm` in the handler, before `run_alarm`.
    before: Option<i64>,
    /// `run_alarm`'s answer, in milliseconds, or its error.
    returned: std::result::Result<Option<i64>, String>,
    /// `getAlarm` in the handler, after `run_alarm`.
    after: Option<i64>,
    /// The sequences `event_by_seq` found, of those expected.
    found: Vec<i64>,
    /// The reads by sequence that failed.
    failures: Vec<String>,
}

/// Stores an event erasable [`FIRES_AFTER`] from now, so that the alarm
/// fires then, and one with no erasure time; with `?keep`, also one that
/// expires in an hour, whose alarm `run_alarm` is then to set.
pub(crate) async fn arm(call: &Call<'_>) -> Outcome {
    let (state, store) = (call.state, call.store);
    let now = WorkersClock.now();
    let erasable = now - MARGIN + FIRES_AFTER;
    let erased = append(store, "quote-1", Some(erasable)).await?;
    let mut kept = vec![append(store, "quote-2", None).await?];
    let keep = call.url.query_pairs().any(|(name, _)| name == "keep");
    let next = if keep {
        let hour = now + Duration::from_hours(1);
        kept.push(append(store, "quote-3", Some(hour)).await?);
        Some(alarm_for(hour))
    } else {
        None
    };
    same(
        alarm(state).await?,
        Some(alarm_for(erasable)),
        "the alarm after the arm",
    )?;
    let expected = Expected { erased, kept, next };
    state
        .storage()
        .put(EXPECTED, &expected)
        .await
        .map_err(|error| format!("keeping the expectation: {error}"))?;
    Ok(format!(
        "the alarm set for {}: {expected:?}",
        alarm_for(erasable)
    ))
}

/// The object's `alarm()` handler: runs `run_alarm`, reading the alarm
/// before and after it, and keeps what it saw for `alarm-record`.
pub(crate) async fn fired(
    state: &State,
    store: &std::result::Result<DurableObjectStore, OpenError>,
) -> Result<Response> {
    let before = alarm(state).await.unwrap_or(Some(-1));
    let returned = run(store).await;
    let after = alarm(state).await.unwrap_or(Some(-1));
    let (found, failures) = match (store, state.storage().get::<Expected>(EXPECTED).await) {
        (Ok(store), Ok(Some(expected))) => find(store, expected).await,
        (_, other) => (
            Vec::new(),
            vec![format!("no store, or no expectation: {other:?}")],
        ),
    };
    let record = Record {
        before,
        returned,
        after,
        found,
        failures,
    };
    state.storage().put(RECORD, &record).await?;
    Response::ok("")
}

/// `run_alarm`'s answer, in milliseconds, or its error.
async fn run(
    store: &std::result::Result<DurableObjectStore, OpenError>,
) -> std::result::Result<Option<i64>, String> {
    match store {
        Ok(store) => store
            .run_alarm()
            .await
            .map(|next| next.map(millis))
            .map_err(|error| format!("{error:?}")),
        Err(error) => Err(format!("the store did not open: {error:?}")),
    }
}

/// The sequences `expected` names that `store` finds, and the reads that
/// failed.
async fn find(store: &DurableObjectStore, expected: Expected) -> (Vec<i64>, Vec<String>) {
    let mut found = Vec::new();
    let mut failures = Vec::new();
    for candidate in std::iter::once(expected.erased).chain(expected.kept) {
        let read = match gotoes::Seq::try_from(candidate) {
            Ok(seq) => store.event_by_seq(seq).await.map(drop),
            Err(error) => Err(Error::Storage {
                detail: error.to_string(),
            }),
        };
        match read {
            Ok(()) => found.push(candidate),
            Err(Error::EventNotFound(_)) => {}
            Err(error) => failures.push(format!("event {candidate}: {error:?}")),
        }
    }
    (found, failures)
}

/// What the `alarm()` handler saw, against what `alarm-arm` expected: the
/// alarm read as none before `run_alarm`; the event due erased and the
/// others kept; the next alarm returned, set, and still set after the
/// handler returned. Fails with "not yet" until the handler has run.
pub(crate) async fn record(state: &State) -> Outcome {
    let storage = state.storage();
    let Some(record) = storage
        .get::<Record>(RECORD)
        .await
        .map_err(|error| format!("the record: {error}"))?
    else {
        return Err("not yet".to_owned());
    };
    let expected = storage
        .get::<Expected>(EXPECTED)
        .await
        .map_err(|error| format!("the expectation: {error}"))?
        .ok_or("no expectation was kept")?;
    as_expected(&record, &expected)?;
    same(
        alarm(state).await?,
        expected.next,
        "the alarm after the handler returned",
    )?;
    Ok(format!("the alarm() handler saw {record:?}"))
}

/// `Ok` when the handler saw what `expected` says.
fn as_expected(record: &Record, expected: &Expected) -> std::result::Result<(), String> {
    let saw = (
        record.before,
        record.returned.clone(),
        record.after,
        record.failures.clone(),
        record.found.clone(),
    );
    let before_run_alarm = None;
    let no_failures = Vec::new();
    let wanted = (
        before_run_alarm,
        Ok(expected.next),
        expected.next,
        no_failures,
        expected.kept.clone(),
    );
    same(
        saw,
        wanted,
        "the alarm() handler's (getAlarm before run_alarm, its answer, getAlarm after, failed reads, events found)",
    )
}
