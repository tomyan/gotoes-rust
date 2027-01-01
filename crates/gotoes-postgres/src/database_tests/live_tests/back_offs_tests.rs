//! Moving a store's manual clock past the back-offs its reader reports.

use std::time::Duration;

use super::{Reporting, polled};

/// Whether `done` says so within [`REPORTED`](super::REPORTED), looking
/// as [`polled`] does, while `reporting`'s clock is moved past each
/// back-off its reader reports meanwhile. A read or fill failure is
/// handed on before the reader asks the clock for the back-off
/// (`handle_read_failure`, then `wait_for_retry`), so for those the clock
/// is moved only once a sleep of that length has been asked for since the
/// failure: a move before the ask leaves the back-off its whole length to
/// wait, and `done` does not come within the deadline (slice T27; the
/// fault of finding 174 in another place). Each look reads the sleeps
/// asked for before the failures, so that a failure first seen at one
/// look was handed on after the sleeps the look before it read. Any other
/// step's back-off asks for no sleep of its length, and the clock is moved
/// as soon as the failure is seen: a checkpoint's is a time compared with
/// the clock (`checkpoint_if_due`), taken before the failure is handed on,
/// and an erasure run's is the erasure loop's next tick.
pub(super) async fn after_back_offs(reporting: &Reporting, mut done: impl FnMut() -> bool) -> bool {
    let mut seen = 0;
    let mut asked_before = 0;
    let mut back_off: Option<(usize, Duration)> = None;
    let found = polled(|| {
        let asked = reporting.clock.requested_sleeps();
        let failures = reporting.failures.all();
        if let Some(last) = failures.get(seen..).and_then(<[_]>::last)
            && let crate::Next::RetryIn(delay) = last.next
        {
            if matches!(last.step, crate::ReaderStep::Read | crate::ReaderStep::Fill) {
                back_off = Some((asked_before, delay));
            } else {
                reporting.clock.advance(delay);
            }
        }
        seen = failures.len();
        if let Some((from, delay)) = back_off
            && asked
                .get(from..)
                .is_some_and(|later| later.contains(&delay))
        {
            reporting.clock.advance(delay);
            back_off = None;
        }
        asked_before = asked.len();
        done().then_some(())
    });
    found.await.is_some()
}
