//! The resolved start cases' own tests (slice R1): each case refuses a
//! store that breaks it. Not in Go: no Go store reports its start.

use gotoes::Delivery;

use super::super::faulty_tests::{Fault, NoSequenceStart};
use super::super::resolved_start;
use super::{Plain, Run, failure};

/// Fails unless `run` fails on a store under each of `faults`, with a
/// failure that names the case `name`.
fn refused_under(faults: &[Fault], name: &str, run: Run<Plain>) {
    for fault in faults {
        let failure = failure(Plain::new(*fault), run);
        let failure = failure.unwrap_or_else(|| panic!("the case passed under {fault:?}"));
        assert!(failure.contains(&format!("{name}:")), "{failure}");
    }
}

// A `LatestN` start reported as none, or one too high, fails the case
// with matches on either delivery.
#[test]
fn latest_n_with_matches_refuses_a_wrong_start() {
    let faults = [Fault::LatestNStartNone, Fault::StartAboveByOne];
    refused_under(
        &faults,
        "ResolvedStart/Historical/LatestNWithMatches",
        |f| {
            Box::pin(resolved_start::latest_n_with_matches(
                f,
                Delivery::default(),
            ))
        },
    );
    refused_under(&faults, "ResolvedStart/Live/LatestNWithMatches", |f| {
        Box::pin(resolved_start::latest_n_with_matches(f, Delivery::Live))
    });
}

// A `LatestN` start reported as none where nothing matches, or one too
// high on an empty store, fails the case without matches.
#[test]
fn latest_n_without_matches_refuses_a_wrong_start() {
    let faults = [Fault::LatestNStartNone, Fault::StartAboveByOne];
    refused_under(
        &faults,
        "ResolvedStart/Historical/LatestNWithoutMatches",
        |f| {
            Box::pin(resolved_start::latest_n_without_matches(
                f,
                Delivery::default(),
            ))
        },
    );
    refused_under(&faults, "ResolvedStart/Live/LatestNWithoutMatches", |f| {
        Box::pin(resolved_start::latest_n_without_matches(f, Delivery::Live))
    });
}

// No start time for a time start, or one for another start, fails the
// start time case.
#[test]
fn start_time_refuses_a_wrong_time() {
    let faults = [Fault::StartTimeAlwaysNone, Fault::StartTimeNeverNone];
    refused_under(&faults, "ResolvedStart/Historical/StartTime", |f| {
        Box::pin(resolved_start::start_time(f, Delivery::default()))
    });
    refused_under(&faults, "ResolvedStart/Live/StartTime", |f| {
        Box::pin(resolved_start::start_time(f, Delivery::Live))
    });
}

// A start by schema type reported as none, or as a sequence when no
// filter accepts an event of the type, fails the case.
#[test]
fn latest_of_schema_type_refuses_a_wrong_start() {
    let faults = [
        Fault::StartAlwaysNone,
        Fault::StartAtOne(NoSequenceStart::LatestOfSchemaType),
    ];
    refused_under(
        &faults,
        "ResolvedStart/Historical/LatestOfSchemaType",
        |f| {
            Box::pin(resolved_start::latest_of_schema_type(
                f,
                Delivery::default(),
            ))
        },
    );
    refused_under(&faults, "ResolvedStart/Live/LatestOfSchemaType", |f| {
        Box::pin(resolved_start::latest_of_schema_type(f, Delivery::Live))
    });
}

// A stream opened again from a start reported wrongly delivers other
// events than the stream kept. Each fault here reopens from an earlier
// start, which fails at once; one that reopens from a later start fails at
// the case's 5 s deadline, and the cases above refuse it.
#[test]
fn each_reopened_case_refuses_a_wrong_start() {
    refused_under(
        &[Fault::StartTimeAlwaysNone],
        "ResolvedStart/Live/ReopenedFromAnInterval",
        |f| Box::pin(resolved_start::reopened::reopened_from_an_interval(f)),
    );
    refused_under(
        &[Fault::StartAlwaysNone],
        "ResolvedStart/Live/ReopenedFromASchemaType",
        |f| Box::pin(resolved_start::reopened::reopened_from_a_schema_type(f)),
    );
    refused_under(
        &[Fault::LatestNStartNone],
        "ResolvedStart/Live/ReopenedFromTheLatestN",
        |f| Box::pin(resolved_start::reopened::reopened_from_the_latest_n(f)),
    );
}

// A store that refuses the start fails each case with the refusal, not as a start that did not
// come.
#[test]
fn a_refused_start_fails_with_the_refusal() {
    let failure = failure(Plain::new(Fault::StartAlwaysRefused), |f| {
        Box::pin(resolved_start::latest_n_with_matches(f, Delivery::Live))
    });
    let failure = failure.expect("the case failed");
    assert!(failure.contains("the start refused"), "{failure}");
}

// The suite runs its cases, and the reopened cases' runner runs each.
refused!(resolved_start_runs_its_cases: Plain(Fault::LatestNStartNone), resolved_start::resolved_start);
refused!(reopened_runs_each_case: Plain(Fault::StartTimeAlwaysNone), resolved_start::reopened::each_case);

// The suite keeps the memory store.
kept!(resolved_start_keeps_the_memory_store: Plain(Fault::Nothing), resolved_start::resolved_start);
