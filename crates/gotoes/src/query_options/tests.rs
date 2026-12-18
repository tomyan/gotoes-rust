//! Tests for query options: their default, the `with_*` methods, resolving
//! a start by time and the target of `at_least`. The rules are Go's
//! `internal/store/query_options.go`; Go's validation rules are types here,
//! and `table_tests.rs` checks them against Go's table.

use std::num::NonZeroU32;
use std::time::Duration;

use time::macros::datetime;
use time::{OffsetDateTime, UtcOffset};

use super::{Delivery, HistoricalRead, QueryOptions, Start};

pub(super) use crate::fixture_tests::seq;

/// The count `value`, which the test knows is 1 or more.
fn latest(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("a test's count is 1 or more")
}

/// Every start, each with a value.
fn every_start() -> Vec<Start> {
    vec![
        Start::Beginning,
        Start::AfterSeq(seq(3)),
        Start::Time(OffsetDateTime::UNIX_EPOCH),
        Start::Interval(Duration::from_mins(1)),
        Start::Now,
        Start::LatestOfSchemaType("quote_received".to_owned()),
        Start::LatestN(latest(2)),
    ]
}

/// A historical read asking for `at_least`, with `to_seq` as its upper
/// bound.
fn historical(at_least: Option<i64>, to_seq: Option<i64>) -> QueryOptions {
    QueryOptions {
        delivery: Delivery::Historical(HistoricalRead {
            from_primary: false,
            at_least: at_least.map(seq),
        }),
        to_seq: to_seq.map(seq),
        ..QueryOptions::default()
    }
}

// Go's zero QueryOptions: no start selector, not a stream, not from the
// primary, no AtLeastSequence and no ToSequence.
#[test]
fn given_the_default_then_it_is_a_historical_read_from_the_beginning_with_no_bound() {
    let options = QueryOptions::default();
    assert_eq!(options.start, Start::Beginning);
    assert_eq!(
        options.delivery,
        Delivery::Historical(HistoricalRead {
            from_primary: false,
            at_least: None
        })
    );
    assert_eq!(options.to_seq, None);
    assert_eq!(options.limit, None);
    assert_eq!(Start::default(), Start::Beginning);
    assert_eq!(Delivery::default(), options.delivery);
    assert_eq!(
        HistoricalRead::default(),
        HistoricalRead {
            from_primary: false,
            at_least: None,
        }
    );
}

#[test]
fn given_each_with_method_then_it_sets_its_field_and_keeps_the_others() {
    let delivery = Delivery::Historical(HistoricalRead {
        from_primary: true,
        at_least: Some(seq(7)),
    });
    let options = QueryOptions::default()
        .with_to_seq(seq(9))
        .with_limit(latest(5))
        .with_delivery(delivery)
        .with_start(Start::Now);
    assert_eq!(
        options,
        QueryOptions {
            start: Start::Now,
            delivery,
            to_seq: Some(seq(9)),
            limit: Some(latest(5)),
        }
    );
    let replaced = options
        .with_start(Start::LatestN(latest(4)))
        .with_delivery(Delivery::Live)
        .with_to_seq(seq(12))
        .with_limit(latest(6));
    assert_eq!(replaced.start, Start::LatestN(latest(4)));
    assert_eq!(replaced.delivery, Delivery::Live);
    assert_eq!(replaced.to_seq, Some(seq(12)));
    assert_eq!(replaced.limit, Some(latest(6)));
}

#[test]
fn given_each_historical_read_method_then_it_sets_its_field_and_keeps_the_other() {
    let read = HistoricalRead::default()
        .with_at_least(seq(7))
        .with_from_primary(true);
    assert_eq!(
        read,
        HistoricalRead {
            from_primary: true,
            at_least: Some(seq(7)),
        }
    );
    let replaced = read.with_from_primary(false).with_at_least(seq(1));
    assert_eq!(
        replaced,
        HistoricalRead {
            from_primary: false,
            at_least: Some(seq(1)),
        }
    );
}

// Go: internal/store/query_options_test.go,
// TestResolveTimeStart_GivenATimeSelector_WhenResolved_ThenItUsesOneUTCInstant, case FromTime.
#[test]
fn given_a_start_by_time_when_resolved_then_it_is_the_same_instant_in_utc() {
    let options = QueryOptions::default().with_start(Start::Time(datetime!(2026-07-19 5:30 -7)));
    let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00 +2));
    assert_eq!(resolved.start, Start::Time(datetime!(2026-07-19 12:30 UTC)));
    let Start::Time(start) = resolved.start else {
        panic!("a start by time stays one");
    };
    assert_eq!(start.offset(), UtcOffset::UTC);
}

// Go: the same test, case FromInterval.
#[test]
fn given_a_start_by_interval_when_resolved_then_it_is_the_query_start_less_the_interval_in_utc() {
    let options = QueryOptions::default().with_start(Start::Interval(Duration::from_mins(45)));
    let resolved = options.resolve_time_start(datetime!(2026-07-19 12:00 +2));
    assert_eq!(resolved.start, Start::Time(datetime!(2026-07-19 9:15 UTC)));
    let Start::Time(start) = resolved.start else {
        panic!("a start by interval becomes a time");
    };
    assert_eq!(start.offset(), UtcOffset::UTC);
}

#[test]
fn given_a_start_that_is_not_by_time_when_resolved_then_the_options_are_unchanged() {
    for start in every_start() {
        if matches!(start, Start::Time(_) | Start::Interval(_)) {
            continue;
        }
        for delivery in [Delivery::Live, Delivery::default()] {
            let options = QueryOptions::default()
                .with_start(start.clone())
                .with_delivery(delivery)
                .with_to_seq(seq(9));
            let resolved = options
                .clone()
                .resolve_time_start(datetime!(2026-07-19 12:00 +2));
            assert_eq!(resolved, options);
        }
    }
}

#[test]
fn given_at_least_when_the_target_is_asked_then_it_is_the_lower_of_it_and_to_seq() {
    let cases = [
        (None, None, None),
        (None, Some(5), None),
        (Some(9), None, Some(9)),
        (Some(9), Some(5), Some(5)),
        (Some(5), Some(9), Some(5)),
        (Some(5), Some(5), Some(5)),
        (Some(1), Some(i64::MAX), Some(1)),
        (Some(i64::MAX), Some(1), Some(1)),
        (Some(i64::MAX), None, Some(i64::MAX)),
    ];
    for (at_least, to_seq, wanted) in cases {
        let target = historical(at_least, to_seq).at_least_target();
        assert_eq!(target, wanted.map(seq), "{at_least:?} {to_seq:?}");
    }
}

#[test]
fn given_at_least_with_each_start_and_from_primary_then_the_target_ignores_them() {
    for start in every_start() {
        for from_primary in [false, true] {
            let options = QueryOptions::default()
                .with_start(start.clone())
                .with_delivery(Delivery::Historical(HistoricalRead {
                    from_primary,
                    at_least: Some(seq(7)),
                }))
                .with_to_seq(seq(30));
            assert_eq!(options.at_least_target(), Some(seq(7)), "{start:?}");
        }
    }
}

#[test]
fn given_a_live_query_then_it_has_no_target_whatever_its_bound() {
    for to_seq in [None, Some(seq(1)), Some(seq(9))] {
        let options = QueryOptions {
            delivery: Delivery::Live,
            to_seq,
            ..QueryOptions::default()
        };
        assert_eq!(options.at_least_target(), None);
    }
}
