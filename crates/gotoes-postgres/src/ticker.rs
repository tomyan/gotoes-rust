//! The waits of a loop that runs at whole periods from its start, as Go's
//! `time.Ticker` paces one: `wait_for_sequence`'s looks (founder decision
//! 61) and the erasure loop's runs.

use std::time::{Duration, Instant};

/// The wait from `now` to the next tick, and that tick: the first one
/// `period` after `last`; when `now` is past it, no wait, and the tick is
/// the last one passed, so that ticks missed while the loop's work ran are
/// dropped. Go's ticker keeps one tick for a late receiver and drops the
/// rest. A `period` of zero is not given.
pub(crate) fn next_tick(last: Instant, now: Instant, period: Duration) -> (Duration, Instant) {
    let tick = last + period;
    if let Some(wait) = tick.checked_duration_since(now) {
        return (wait, tick);
    }
    let behind = now.duration_since(tick).as_nanos() / period.as_nanos().max(1);
    let skipped = u32::try_from(behind).unwrap_or(u32::MAX);
    (Duration::ZERO, tick + period.saturating_mul(skipped))
}
