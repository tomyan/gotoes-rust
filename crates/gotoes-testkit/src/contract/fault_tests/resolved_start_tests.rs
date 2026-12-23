//! The resolved start cases' own tests (slice R1): each case refuses a
//! store that breaks it. Not in Go: no Go store reports its start.

use gotoes::Delivery;

use super::super::faulty_tests::{Fault, NoSequenceStart};
use super::super::resolved_start;
use super::{Plain, Run, failure};

/// Fails unless `run` fails on a store under each of `faults`.
fn refused_under(faults: &[Fault], run: Run<Plain>) {
    for fault in faults {
        let failure = failure(Plain::new(*fault), run);
        assert!(failure.is_some(), "the case passed under {fault:?}");
    }
}

// A `LatestN` start reported as none, or one too high, fails the case
// with matches on either delivery.
#[test]
fn latest_n_with_matches_refuses_a_wrong_start() {
    let faults = [Fault::LatestNStartNone, Fault::StartAboveByOne];
    refused_under(&faults, |f| {
        Box::pin(resolved_start::latest_n_with_matches(
            f,
            Delivery::default(),
        ))
    });
    refused_under(&faults, |f| {
        Box::pin(resolved_start::latest_n_with_matches(f, Delivery::Live))
    });
}

// A `LatestN` start reported as none where nothing matches, or one too
// high on an empty store, fails the case without matches.
#[test]
fn latest_n_without_matches_refuses_a_wrong_start() {
    let faults = [Fault::LatestNStartNone, Fault::StartAboveByOne];
    refused_under(&faults, |f| {
        Box::pin(resolved_start::latest_n_without_matches(
            f,
            Delivery::default(),
        ))
    });
    refused_under(&faults, |f| {
        Box::pin(resolved_start::latest_n_without_matches(f, Delivery::Live))
    });
}

// No start time for a time start, or one for another start, fails the
// start time case.
#[test]
fn start_time_refuses_a_wrong_time() {
    let faults = [Fault::StartTimeAlwaysNone, Fault::StartTimeNeverNone];
    refused_under(&faults, |f| {
        Box::pin(resolved_start::start_time(f, Delivery::default()))
    });
    refused_under(&faults, |f| {
        Box::pin(resolved_start::start_time(f, Delivery::Live))
    });
}

// A start by schema type reported as none with one filter, or as a
// sequence with two, fails the case.
#[test]
fn latest_of_schema_type_refuses_a_wrong_start() {
    let faults = [
        Fault::StartAlwaysNone,
        Fault::StartAtOne(NoSequenceStart::LatestOfSchemaType),
    ];
    refused_under(&faults, |f| {
        Box::pin(resolved_start::latest_of_schema_type(
            f,
            Delivery::default(),
        ))
    });
    refused_under(&faults, |f| {
        Box::pin(resolved_start::latest_of_schema_type(f, Delivery::Live))
    });
}

// A stream opened again from a start reported wrongly delivers other
// events than the stream kept. Each fault here reopens from an earlier
// start, which fails at once; one that reopens from a later start fails at
// the case's 5 s deadline, and the cases above refuse it.
#[test]
fn each_reopened_case_refuses_a_wrong_start() {
    refused_under(&[Fault::StartTimeAlwaysNone], |f| {
        Box::pin(resolved_start::reopened::reopened_from_an_interval(f))
    });
    refused_under(&[Fault::StartAlwaysNone], |f| {
        Box::pin(resolved_start::reopened::reopened_from_a_schema_type(f))
    });
    refused_under(&[Fault::LatestNStartNone], |f| {
        Box::pin(resolved_start::reopened::reopened_from_the_latest_n(f))
    });
}

// The suite keeps the memory store.
kept!(resolved_start_keeps_the_memory_store: Plain(Fault::Nothing), resolved_start::resolved_start);
