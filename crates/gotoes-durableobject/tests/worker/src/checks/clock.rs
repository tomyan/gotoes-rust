//! The clocks on workerd: `WorkersClock`'s time, monotonic time and sleep,
//! and `gotoes::SystemClock`'s time and monotonic time on wasm32 (`TIDY.md`,
//! "2026-12-31, slice DO1", items 1, 6 and 9 / V9).

use std::time::Duration;

use futures_util::FutureExt;

use gotoes::{Clock, SystemClock};
use gotoes_durableobject::WorkersClock;
use time::OffsetDateTime;
use worker::js_sys::{Date, Reflect, global};
use worker::wasm_bindgen::JsValue;

use super::support::{Outcome, ensure};

/// How far a clock's time may be from JavaScript's `Date.now()` read beside
/// it: both read the same clock, so only the time between the two reads
/// separates them; a second is far above that.
const TOLERANCE: Duration = Duration::from_secs(1);

/// The sleep the check waits: short, and long enough to be measured in
/// whole milliseconds.
const SLEEP: Duration = Duration::from_millis(50);

/// How much longer than [`SLEEP`] the sleep may take: it took 0 to 1 ms
/// longer in slice DO3's runs, and 400 ms leaves room for a loaded machine
/// while staying under a whole second, so a sleep rounded up to seconds
/// fails.
const SLEEP_SLACK: Duration = Duration::from_millis(400);

/// JavaScript's `Date.now()` as a time.
fn date_now() -> Result<OffsetDateTime, String> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Date.now() is a whole number of milliseconds since 1970, far inside i128"
    )]
    let millis = Date::now() as i128;
    OffsetDateTime::from_unix_timestamp_nanos(millis * 1_000_000)
        .map_err(|error| format!("Date.now(): {error}"))
}

/// `Ok` when `time` is within [`TOLERANCE`] of `Date.now()`.
fn near_date(time: OffsetDateTime, what: &str) -> Result<(), String> {
    let date = date_now()?;
    let apart = (time - date).unsigned_abs();
    ensure(apart <= TOLERANCE, || {
        format!("{what}: {time} is {apart:?} from Date.now() {date}")
    })
}

/// `performance.now()` and `performance.timeOrigin`, as workerd gives
/// them, for the report: the origin of the monotonic time (`TIDY.md`,
/// "2026-12-31, slice DO1", item 6).
fn performance() -> String {
    let read = |name: &str| -> Option<f64> {
        let performance = Reflect::get(&global(), &JsValue::from_str("performance")).ok()?;
        let value = Reflect::get(&performance, &JsValue::from_str(name)).ok()?;
        if let Some(number) = value.as_f64() {
            return Some(number);
        }
        let function = worker::js_sys::Function::from(value);
        function.call0(&performance).ok()?.as_f64()
    };
    format!(
        "performance.now() {:?}, performance.timeOrigin {:?}, Date.now() {}",
        read("now"),
        read("timeOrigin"),
        Date::now()
    )
}

/// `WorkersClock`: its time is `Date.now()`'s; its sleep of 50 ms waits at
/// least that long on both its monotonic time and `Date`, and less than
/// [`SLEEP_SLACK`] longer; a sleep of zero is ready at its first poll.
pub(crate) async fn workers() -> Outcome {
    let clock = WorkersClock;
    near_date(clock.now(), "WorkersClock::now")?;
    let started = clock.instant();
    let date_started = Date::now();
    clock.sleep(SLEEP).await;
    let waited = clock.instant().duration_since(started);
    let date_waited = Date::now() - date_started;
    ensure(waited >= SLEEP, || {
        format!("a sleep of {SLEEP:?} waited {waited:?} by the clock's instant")
    })?;
    ensure(waited < SLEEP + SLEEP_SLACK, || {
        format!("a sleep of {SLEEP:?} waited {waited:?}")
    })?;
    ensure(date_waited >= 50.0, || {
        format!("a sleep of {SLEEP:?} waited {date_waited} ms by Date.now()")
    })?;
    let zero = clock.instant();
    ensure(clock.sleep(Duration::ZERO).now_or_never().is_some(), || {
        "a sleep of zero was not ready at its first poll".to_owned()
    })?;
    near_date(clock.now(), "WorkersClock::now after the sleeps")?;
    let later = clock.instant();
    ensure(later >= zero, || "the clock's instant went back".to_owned())?;
    Ok(format!(
        "a sleep of {SLEEP:?} waited {waited:?} ({date_waited} ms by Date); {}",
        performance()
    ))
}

/// `SystemClock::now` and `SystemClock::instant` on wasm32: the time from
/// `Date`, through time's `wasm-bindgen` feature, and the monotonic time
/// from `performance.now()`, through `web-time`; neither panics.
pub(crate) fn system() -> Outcome {
    let clock = SystemClock;
    near_date(clock.now(), "SystemClock::now")?;
    let first = clock.instant();
    let second = clock.instant();
    ensure(second >= first, || {
        "SystemClock's instant went back".to_owned()
    })?;
    Ok(format!(
        "SystemClock::now and instant read on wasm32; {}",
        performance()
    ))
}
