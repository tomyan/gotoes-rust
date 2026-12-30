//! The latest schema type suite's own tests for the cases of founder
//! decisions 103 and 106 (slice LB1): each case refuses a store that breaks
//! it. Not in Go: Go's suites have no tests of their own.

use super::super::faulty_tests::Fault;
use super::super::latest_schema::{delivery, filter_list, resolution, resumed};
use super::{Plain, failure};
use crate::contract::latest_schema;

refused!(a_filter_without_a_boundary_refuses_an_ignored_start: Plain(Fault::IgnoreStart), filter_list::a_filter_without_a_boundary);
refused!(live_later_boundary_refuses_an_ignored_start: Plain(Fault::IgnoreStart), filter_list::live_later_boundary);
refused!(live_later_boundary_refuses_a_duplicate: Plain(Fault::DuplicateFirst), filter_list::live_later_boundary);
refused!(requested_quote_not_delivered_refuses_ignored_filters: Plain(Fault::IgnoreFilters), delivery::requested_quote_not_delivered);
refused!(requested_quote_not_delivered_refuses_an_ignored_start: Plain(Fault::IgnoreStart), delivery::requested_quote_not_delivered);
refused!(live_requested_quote_not_delivered_refuses_ignored_filters: Plain(Fault::IgnoreFilters), delivery::live_requested_quote_not_delivered);
refused!(live_requested_quote_not_delivered_refuses_a_duplicate: Plain(Fault::DuplicateSecond), delivery::live_requested_quote_not_delivered);
refused!(boundary_outside_the_filter_refuses_ignored_filters: Plain(Fault::IgnoreFilters), resolution::boundary_outside_the_filter);
refused!(live_boundary_outside_the_filter_refuses_ignored_filters: Plain(Fault::IgnoreFilters), resolution::live_boundary_outside_the_filter);
refused!(live_boundary_outside_the_filter_refuses_a_duplicate: Plain(Fault::DuplicateFirst), resolution::live_boundary_outside_the_filter);
refused!(to_seq_below_a_later_boundary_refuses_an_ignored_to_seq: Plain(Fault::IgnoreToSeq), resolution::to_seq_below_a_later_boundary);
refused!(boundary_refused_by_every_filter_refuses_a_start_above: Plain(Fault::StartAboveByOne), resumed::boundary_refused_by_every_filter);
refused!(boundary_refused_by_every_filter_refuses_no_start: Plain(Fault::StartAlwaysNone), resumed::boundary_refused_by_every_filter);
refused!(boundary_refused_by_every_filter_refuses_an_ignored_start: Plain(Fault::IgnoreStart), resumed::boundary_refused_by_every_filter);
refused!(boundary_accepted_by_a_filter_refuses_a_start_above: Plain(Fault::StartAboveByOne), resumed::boundary_accepted_by_a_filter);
refused!(boundary_accepted_by_a_filter_refuses_no_start: Plain(Fault::StartAlwaysNone), resumed::boundary_accepted_by_a_filter);
refused!(one_filter_refusing_the_boundary_refuses_a_start_above: Plain(Fault::StartAboveByOne), resumed::one_filter_refusing_the_boundary);
refused!(one_filter_refusing_the_boundary_refuses_no_start: Plain(Fault::StartAlwaysNone), resumed::one_filter_refusing_the_boundary);
refused!(one_filter_refusing_the_boundary_refuses_an_ignored_start: Plain(Fault::IgnoreStart), resumed::one_filter_refusing_the_boundary);
refused!(no_boundary_refuses_a_start_reported: Plain(Fault::StartAtOne(super::super::faulty_tests::NoSequenceStart::LatestOfSchemaType)), resumed::no_boundary);
refused!(no_boundary_refuses_a_duplicate: Plain(Fault::DuplicateFirst), resumed::no_boundary);

kept!(latest_schema_type_keeps_the_memory_store: Plain(Fault::Nothing), crate::assert_latest_schema_type);
refused!(filter_list_cases_refuse_an_ignored_start: Plain(Fault::IgnoreStart), latest_schema::filter_list_cases);
refused!(filter_list_each_case_refuses_an_ignored_start: Plain(Fault::IgnoreStart), filter_list::each_case);
refused!(delivery_cases_refuse_ignored_filters: Plain(Fault::IgnoreFilters), latest_schema::delivery_cases);
refused!(delivery_each_case_refuses_ignored_filters: Plain(Fault::IgnoreFilters), delivery::each_case);
// The live half of a resumed case: a live query read as historical ends
// before the quotes appended after it.
refused!(boundary_refused_by_every_filter_refuses_live_as_historical: Plain(Fault::LiveAsHistorical), resumed::boundary_refused_by_every_filter);

// The historical half of a resumed case is checked first: a start one
// above is refused by the historical query's start, before the live one.
#[test]
fn a_resumed_case_checks_the_historical_start_first() {
    let failure = failure(Plain::new(Fault::StartAboveByOne), |factory| {
        Box::pin(resumed::boundary_refused_by_every_filter(factory))
    });
    let failure = failure.expect("the case failed");
    assert!(
        failure.contains(": the start reported: Some(Seq(3)), want Some(Seq(2))"),
        "{failure}"
    );
}

// The suite runs each case of decisions 103 and 106, which its failure
// names.
#[test]
fn latest_schema_type_runs_the_cases_of_one_boundary() {
    let cases = [
        (
            Fault::StartAlwaysNone,
            "Given two carriers' filters and the latest requested quote refused by both when queried from it then it is not delivered and a query after the start reported reads the same",
        ),
        (
            Fault::IgnoreToSeq,
            "Given ToSequence below a later boundary event when queried from the latest schema type then the stream starts at the latest boundary event at or below ToSequence",
        ),
    ];
    for (fault, case) in cases {
        let failure = failure(Plain::new(fault), |factory| {
            Box::pin(crate::assert_latest_schema_type(factory))
        });
        let failure = failure.expect("the suite failed");
        assert!(
            failure.starts_with(&format!("contract case failed: {case}: ")),
            "under {fault:?}: {failure}"
        );
    }
}
