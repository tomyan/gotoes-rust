//! The window suite's own tests (slice Q2): each case refuses a store
//! that breaks it, and the suite runs each case on both deliveries. Not
//! in Go: Go has no window.

use gotoes::Delivery;

use super::super::faulty_tests::Fault;
use super::super::window;
use super::{Plain, failure};

/// Fails unless `run` fails on a store under `fault` with the failure of
/// the case named `case`.
fn fails_in(fault: Fault, run: super::Run<Plain>, case: &str) {
    let failure = failure(Plain::new(fault), run).expect("the suite failed");
    assert!(
        failure.starts_with(&format!("contract case failed: {case}: ")),
        "under {fault:?}: {failure}"
    );
}

// A store that reports no window fails each case of a `LatestN` query.
#[test]
fn each_latest_n_case_refuses_no_window() {
    let cases: [super::Run<Plain>; 12] = [
        |f| Box::pin(window::fewer_than_n(f, Delivery::default())),
        |f| Box::pin(window::exactly_n(f, Delivery::default())),
        |f| Box::pin(window::more_than_n(f, Delivery::default())),
        |f| Box::pin(window::with_a_limit(f, Delivery::default())),
        |f| Box::pin(window::with_filters(f, Delivery::default())),
        |f| Box::pin(window::none_stored(f, Delivery::default())),
        |f| Box::pin(window::fewer_than_n(f, Delivery::Live)),
        |f| Box::pin(window::exactly_n(f, Delivery::Live)),
        |f| Box::pin(window::more_than_n(f, Delivery::Live)),
        |f| Box::pin(window::with_a_limit(f, Delivery::Live)),
        |f| Box::pin(window::with_filters(f, Delivery::Live)),
        |f| Box::pin(window::none_stored(f, Delivery::Live)),
    ];
    for (index, run) in cases.into_iter().enumerate() {
        let failure = failure(Plain::new(Fault::WindowAlwaysNone), run);
        assert!(failure.is_some(), "case {index} passed with no window");
    }
}

// A store that reports a window for a query without `latest_n` fails the
// case of one.
#[test]
fn without_latest_n_refuses_a_window() {
    fails_in(
        Fault::WindowAlwaysEmpty,
        |f| Box::pin(window::without_latest_n(f, Delivery::default())),
        "Window/Historical/WithoutLatestN",
    );
    fails_in(
        Fault::WindowAlwaysEmpty,
        |f| Box::pin(window::without_latest_n(f, Delivery::Live)),
        "Window/Live/WithoutLatestN",
    );
}

// The suite runs the cases on a historical delivery first, then on a
// live one, and the window suite runs among every store's cases.
#[test]
fn the_suite_runs_each_delivery() {
    fails_in(
        Fault::WindowAlwaysNone,
        |f| Box::pin(window::on(f, Delivery::Live)),
        "Window/Live/FewerThanN",
    );
    fails_in(
        Fault::WindowAlwaysNone,
        |f| Box::pin(window::window(f)),
        "Window/Historical/FewerThanN",
    );
    fails_in(
        Fault::WindowAlwaysNone,
        |f| Box::pin(crate::assert_all_stores(f)),
        "Window/Historical/FewerThanN",
    );
}

// A store whose start is reported but wrong fails the cases on both
// deliveries, with events stored and with none (adversary, slice Q2, K6,
// K2 and K1).
#[test]
fn each_delivery_refuses_a_wrong_start() {
    let cases: [(super::Run<Plain>, &str); 4] = [
        (
            |f| Box::pin(window::more_than_n(f, Delivery::default())),
            "Window/Historical/MoreThanN",
        ),
        (
            |f| Box::pin(window::more_than_n(f, Delivery::Live)),
            "Window/Live/MoreThanN",
        ),
        (
            |f| Box::pin(window::none_stored(f, Delivery::default())),
            "Window/Historical/NoneStored",
        ),
        (
            |f| Box::pin(window::none_stored(f, Delivery::Live)),
            "Window/Live/NoneStored",
        ),
    ];
    for (run, case) in cases {
        fails_in(Fault::StartAboveByOne, run, case);
    }
}
