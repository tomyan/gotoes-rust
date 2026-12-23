//! The fault tests whose case fails at a deadline of its own: a store
//! call or a stream that never ends, which the case can tell from a slow
//! store only by waiting out its bound. Each runs on Tokio's paused clock
//! (slice T23), where the wait takes no real time and the time the case
//! took is read on that clock, so each bound is checked as before. Not in
//! Go.

use std::panic::{self, AssertUnwindSafe};
use std::thread;
use std::time::Duration;

use super::super::faulty_tests::Fault;
use super::super::{all_stores, lifecycle_close};
use super::{CASE_THREAD, Plain, Run, quiet_case_panics};

/// The panic message of `run` on `factory`, or `None` when it passed, and
/// how long it took on its runtime's clock. Run as [`super::failure`]
/// runs it, on a thread of its own, but on a runtime of one thread whose
/// clock is paused: Tokio moves that clock on to the next timer whenever
/// every task waits, so a deadline is reached as soon as nothing else can
/// happen. The faulty store's calls that never end are futures that stay
/// pending, so nothing waits outside the runtime.
pub(super) fn failure_on_paused_time<F: Send + 'static>(
    factory: F,
    run: Run<F>,
) -> (Option<String>, Duration) {
    quiet_case_panics();
    let case = thread::Builder::new().name(CASE_THREAD.to_owned());
    case.spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .expect("a runtime");
        let began = runtime.block_on(async { tokio::time::Instant::now() });
        let ran = panic::catch_unwind(AssertUnwindSafe(|| runtime.block_on(run(&factory))));
        let took = runtime.block_on(async { began.elapsed() });
        let failure = ran.err().map(|payload| {
            payload
                .downcast_ref::<String>()
                .cloned()
                .unwrap_or_else(|| "a panic with no text".to_owned())
        });
        (failure, took)
    })
    .expect("a thread for the case")
    .join()
    .expect("the case's thread returns")
}

/// Checks that `failure` is the failure of the case named `case` for
/// `reason`: on the paused clock a case that failed for another reason,
/// at a deadline reached early, must not count as refusing the fault.
fn failed_for(failure: Option<String>, case: &str, reason: &str) {
    let failure = failure.expect("the case passed on a store that breaks it");
    let expected = format!("contract case failed: {case}: {reason}");
    assert!(failure.starts_with(&expected), "{failure}");
}

/// The name of the close case that `Fault::StreamsOutliveClose` fails.
const BLOCKED_READ: &str = "Given a live stream blocked in Next, when the store is closed, then Next returns ErrStreamClosed within the wake bound and so does the next read";

/// What that case says of a blocked read the close did not wake within
/// `CLOSE_WAKE_BOUND`.
const NOT_WOKEN: &str = "the blocked read was not woken within 1s";

#[test]
fn snapshot_append_refuses_a_lock() {
    let (failure, took) = failure_on_paused_time(Plain::new(Fault::SnapshotLocks), |factory| {
        Box::pin(super::super::assert_snapshot_append(factory))
    });
    failed_for(
        failure,
        "Given a snapshot append whose builder is running, when another writer appends to the snapshot's scope, then that append completes before the builder returns",
        "an ordinary append made while the builder ran: did not return within 2s",
    );
    assert!(took <= SNAPSHOT_BOUND, "took {took:?}");
}

/// How long the snapshot append case may take with an append that never
/// returns: the 2 s its message names, `SNAPSHOT_WAIT_BOUND`, and no
/// more. On the paused clock the case takes exactly that (measured), since
/// nothing else in it waits on a timer, so an append given any longer
/// than its message says is refused (`reviews/T23/adversary.md`).
const SNAPSHOT_BOUND: Duration = Duration::from_secs(2);

#[test]
fn store_lifecycle_runs_its_close_cases() {
    let (failure, took) =
        failure_on_paused_time(Plain::new(Fault::StreamsOutliveClose), |factory| {
            Box::pin(super::super::assert_store_lifecycle(factory))
        });
    failed_for(failure, BLOCKED_READ, NOT_WOKEN);
    assert!(took <= CLOSE_BOUND, "took {took:?}");
}

#[test]
fn blocked_read_refuses_a_stream_that_outlives_the_close() {
    let (failure, took) =
        failure_on_paused_time(Plain::new(Fault::StreamsOutliveClose), |factory| {
            Box::pin(lifecycle_close::blocked_read_woken(factory))
        });
    failed_for(failure, BLOCKED_READ, NOT_WOKEN);
    assert!(took <= CLOSE_BOUND, "took {took:?}");
}

/// How long the lifecycle cases may take, up to the blocked read's
/// failure, with a stream that outlives the close: the 1 s wake bound its
/// message names, `CLOSE_WAKE_BOUND`, and no more. On the paused clock the
/// cases take exactly that (measured), since the earlier cases wait on no
/// timer, so a read given any longer than its message says is refused
/// (`reviews/T23/adversary.md`).
const CLOSE_BOUND: Duration = Duration::from_secs(1);

// Not in Go: Go joins its writer with no deadline; the port's join has one
// (CLAUDE.md: every wait has a deadline). The case takes the 2 s reading
// and the 2 s join, and not longer: a join that waits past the 2 s its
// message names is refused (`reviews/T18/adversary.md`, K4).
#[test]
fn streamed_reports_a_writer_whose_append_never_returns() {
    let (failure, took) = failure_on_paused_time(
        Plain::new(Fault::AppendHangs("stream-event-1")),
        |factory| Box::pin(all_stores::streamed(factory)),
    );

    let failure = failure.expect("the case failed");
    assert!(
        failure.starts_with("contract case failed: TestStreaming: the writer still runs after 2s"),
        "{failure}"
    );
    assert!(took < HUNG_WRITER_BOUND, "took {took:?}");
}

/// How long `TestStreaming` may take with a writer that never returns:
/// the 2 s reading and the 2 s join, and 1 s for the rest. Chosen: a join
/// that waited half as long again (3 s) would take the case past it.
const HUNG_WRITER_BOUND: Duration = Duration::from_secs(5);
