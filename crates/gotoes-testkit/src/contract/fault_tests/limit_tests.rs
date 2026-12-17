//! The limit cases' own tests (slice Q1): each case refuses a store that
//! leaves out a query's limit, or asks for one event more, or ignores
//! what the case combines the limit with; and the cases keep the memory
//! store. Not in Go, which has no limit.

use super::super::faulty_tests::Fault;
use super::super::limit;
use super::{Plain, failure};

refused!(alone_refuses_an_ignored_limit: Plain(Fault::IgnoreLimit), limit::alone);
refused!(alone_refuses_a_limit_above_by_one: Plain(Fault::LimitAboveByOne), limit::alone);
refused!(each_start_refuses_an_ignored_limit: Plain(Fault::IgnoreLimit), limit::with_each_start);
refused!(each_start_refuses_a_limit_above_by_one: Plain(Fault::LimitAboveByOne), limit::with_each_start);
refused!(each_start_refuses_an_ignored_start: Plain(Fault::IgnoreStart), limit::with_each_start);
refused!(latest_n_refuses_an_ignored_limit: Plain(Fault::IgnoreLimit), limit::with_latest_n);
refused!(latest_n_refuses_a_limit_above_by_one: Plain(Fault::LimitAboveByOne), limit::with_latest_n);
refused!(latest_n_refuses_an_ignored_start: Plain(Fault::IgnoreStart), limit::with_latest_n);
refused!(upper_bound_refuses_an_ignored_limit: Plain(Fault::IgnoreLimit), limit::with_an_upper_bound);
refused!(upper_bound_refuses_an_ignored_bound: Plain(Fault::IgnoreToSeq), limit::with_an_upper_bound);
refused!(live_from_the_beginning_refuses_an_ignored_limit: Plain(Fault::IgnoreLimit), limit::live_from_the_beginning);
refused!(live_from_the_beginning_refuses_a_limit_above_by_one: Plain(Fault::LimitAboveByOne), limit::live_from_the_beginning);
refused!(live_from_the_beginning_refuses_live_as_historical: Plain(Fault::LiveAsHistorical), limit::live_from_the_beginning);
refused!(live_from_now_refuses_an_ignored_limit: Plain(Fault::IgnoreLimit), limit::live_from_now);
refused!(live_from_now_refuses_the_newest_event_before_it: Plain(Fault::NowWithTheNewest), limit::live_from_now);
refused!(live_from_now_waits_for_the_reader: Plain(Fault::CaughtUpPanics), limit::live_from_now);
kept!(limit_keeps_the_memory_store: Plain(Fault::Nothing), limit::limit);
refused!(all_stores_runs_the_limit_cases: Plain(Fault::IgnoreLimit), crate::assert_all_stores);

// The suite runs the limit cases, which its failure names.
#[test]
fn all_stores_names_a_limit_case() {
    let failure = failure(Plain::new(Fault::LimitAboveByOne), |factory| {
        Box::pin(crate::assert_all_stores(factory))
    });
    let failure = failure.expect("the suite failed");
    assert!(failure.contains("Limit/Alone"), "{failure}");
}
