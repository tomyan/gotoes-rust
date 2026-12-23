//! The query start suite's own tests (slice T21): each case refuses a
//! store that breaks it, and the suite keeps the memory store. Not in Go.

use std::time::Duration;

use super::super::faulty_tests::{Fault, NoSequenceStart};
use super::super::query_start;
use super::deadline_tests::failure_on_paused_time;
use super::{Plain, failure};

refused!(from_now_on_an_empty_store_refuses_a_start_reported: Plain(Fault::StartAboveByOne), query_start::from_now_on_an_empty_store);
refused!(from_now_on_an_empty_store_refuses_no_delivery: Plain(Fault::StopAfter(0)), query_start::from_now_on_an_empty_store);
refused!(after_a_sequence_refuses_another_sequence: Plain(Fault::StartAboveByOne), query_start::after_a_sequence);
refused!(after_a_sequence_refuses_no_start: Plain(Fault::StartAlwaysNone), query_start::after_a_sequence);
refused!(starts_with_no_sequence_refuses_a_start_reported: Plain(Fault::StartAboveByOne), query_start::starts_with_no_sequence);
refused!(not_started_refuses_a_start_reported: Plain(Fault::StartNeverRefused), query_start::not_started);
refused!(not_started_refuses_another_kind: Plain(Fault::ErrorsAsOther), query_start::not_started);
refused!(historical_refuses_another_start: Plain(Fault::StartAboveByOne), query_start::historical);
refused!(historical_refuses_no_start: Plain(Fault::LatestNStartNone), query_start::historical);
refused!(historical_refuses_a_refused_start: Plain(Fault::StartAlwaysRefused), query_start::historical);
refused!(historical_refuses_no_delivery: Plain(Fault::StopAfter(0)), query_start::historical);
kept!(query_start_keeps_the_memory_store: Plain(Fault::Nothing), crate::assert_query_start);
refused!(after_a_sequence_refuses_a_start_clamped_to_the_newest: Plain(Fault::StartAtMostTwo), query_start::after_a_sequence);
refused!(starts_with_no_sequence_refuses_a_start_by_time: Plain(Fault::StartAtOne(NoSequenceStart::Time)), query_start::starts_with_no_sequence);
refused!(starts_with_no_sequence_refuses_a_start_from_the_beginning: Plain(Fault::StartAtOne(NoSequenceStart::Beginning)), query_start::starts_with_no_sequence);
refused!(starts_with_no_sequence_refuses_a_start_by_interval: Plain(Fault::StartAtOne(NoSequenceStart::Interval)), query_start::starts_with_no_sequence);
refused!(starts_with_no_sequence_refuses_a_start_by_schema_type: Plain(Fault::StartAtOne(NoSequenceStart::LatestOfSchemaType)), query_start::starts_with_no_sequence);
refused!(starts_with_no_sequence_waits_for_the_reader: Plain(Fault::CaughtUpPanics), query_start::starts_with_no_sequence);
refused!(starts_with_no_sequence_refuses_the_readers_position: Plain(Fault::StartAtCaughtUp), query_start::starts_with_no_sequence);
refused!(not_started_refuses_a_start_with_another_text: Plain(Fault::NotStartedRetold), query_start::not_started);
refused!(not_started_refuses_a_refusal_that_is_not_polled: Plain(Fault::RefusalEndsStream), query_start::not_started);
refused!(from_now_on_an_empty_store_refuses_a_refused_start: Plain(Fault::StartAlwaysRefused), query_start::from_now_on_an_empty_store);
refused!(after_a_sequence_refuses_a_refused_start: Plain(Fault::StartAlwaysRefused), query_start::after_a_sequence);
refused!(starts_with_no_sequence_refuses_a_refused_start: Plain(Fault::StartAlwaysRefused), query_start::starts_with_no_sequence);

// The suite runs each case, which its failure names.
#[test]
fn query_start_runs_each_case() {
    let cases = [
        (
            Fault::StartAboveByOne,
            "from now on an empty store reports no start",
        ),
        (
            Fault::StartAtMostTwo,
            "after a sequence reports that sequence",
        ),
        (
            Fault::StartAtOne(NoSequenceStart::Interval),
            "a start by time, by schema type or from the first event reports no start",
        ),
        (
            Fault::RefusalEndsStream,
            "a store not started gives its refusal",
        ),
        (
            Fault::LatestNStartNone,
            "a historical stream reports its start",
        ),
    ];
    for (fault, case) in cases {
        let failure = failure(Plain::new(fault), |factory| {
            Box::pin(crate::assert_query_start(factory))
        });
        let failure = failure.expect("the suite failed");
        assert!(
            failure.starts_with(&format!("contract case failed: {case}: ")),
            "under {fault:?}: {failure}"
        );
    }
}

/// How long a case may take, on its clock, to fail on a start that never
/// comes: its deadline for a start, `DEADLINE`, the 5 s its message names,
/// and no more. On the paused clock the case takes exactly that
/// (measured), since nothing else in it waits on a timer, so a case that
/// waits past the deadline its message names fails this test
/// (`reviews/T23/adversary.md`, round 2, N4).
const NEVER_STARTED_BOUND: Duration = Duration::from_secs(5);

// A start that never comes fails the case at its deadline. On the paused
// clock (`deadline_tests.rs`), which reads the time the case took.
#[test]
fn from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline() {
    let (failure, took) = failure_on_paused_time(Plain::new(Fault::StartNeverReturns), |factory| {
        Box::pin(query_start::from_now_on_an_empty_store(factory))
    });

    let failure = failure.expect("the case failed");
    assert!(failure.contains("no start reported within 5s"), "{failure}");
    assert!(took <= NEVER_STARTED_BOUND, "took {took:?}");
}
