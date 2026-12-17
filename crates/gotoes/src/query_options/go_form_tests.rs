//! Go's `store.QueryOptions`, field for field, and the options of this crate
//! that a store treats as Go's stores treat it. The conversion stands in for
//! slice B1's conversion from the wire form; it is here so that the tests
//! can replay Go's tables, which are written in Go's form.
//!
//! What Go's stores do decides the conversion. `SinceSequence` of 0 or
//! below, and no start selector, both start at the first event (the memory
//! store's cursor starts at 0), and so does a `LatestN` of 0. An
//! `AtLeastSequence` of 0, and a `ToSequence` of 0 or below, have no form
//! here (`MAPPING.md`, `QueryOptions`; `TIDY.md`, "2026-12-03, slice I1",
//! items 1 and 2). Every combination Go's `ValidateQueryOptions` refuses has
//! no form.

use std::num::NonZeroU32;
use std::time::Duration;

use time::OffsetDateTime;

use super::tests::seq;
use super::{Delivery, HistoricalRead, QueryOptions, Start};
use crate::Seq;

/// Go's `store.QueryOptions` less `DisableNotifications`, which changes
/// nothing.
#[derive(Debug, Clone, Default)]
pub(super) struct GoOptions {
    pub(super) since_sequence: Option<i64>,
    pub(super) from_interval: Option<Duration>,
    pub(super) from_time: Option<OffsetDateTime>,
    pub(super) from_now: bool,
    pub(super) from_latest_schema_type: Option<String>,
    pub(super) stream: bool,
    pub(super) latest_n: Option<u32>,
    pub(super) to_sequence: Option<i64>,
    pub(super) from_primary: bool,
    pub(super) at_least_sequence: Option<i64>,
}

impl GoOptions {
    /// The options of this crate a store treats as Go's stores treat these,
    /// or `None` when they have no form here.
    pub(super) fn rust_form(&self) -> Option<QueryOptions> {
        Some(QueryOptions {
            start: self.start()?,
            delivery: self.delivery()?,
            to_seq: self.to_sequence.map(Seq::try_from).transpose().ok()?,
            limit: None,
        })
    }

    /// The one start, or `None` when Go counts more than one.
    fn start(&self) -> Option<Start> {
        let after = |since| Seq::try_from(since).map_or(Start::Beginning, Start::AfterSeq);
        let mut selectors: Vec<Start> = [
            self.since_sequence.map(after),
            self.from_time.map(Start::Time),
            self.from_interval.map(Start::Interval),
            self.from_now.then_some(Start::Now),
            self.from_latest_schema_type
                .clone()
                .map(Start::LatestOfSchemaType),
        ]
        .into_iter()
        .flatten()
        .collect();
        match (selectors.pop(), self.latest_n) {
            (Some(_), _) if !selectors.is_empty() => None,
            (Some(_), Some(_)) => None,
            (Some(selector), None) => Some(selector),
            (None, Some(latest)) => {
                Some(NonZeroU32::new(latest).map_or(Start::Beginning, Start::LatestN))
            }
            (None, None) => Some(Start::Beginning),
        }
    }

    /// The delivery, or `None` when Go refuses `FromPrimary` or
    /// `AtLeastSequence` with `Stream`, or a negative `AtLeastSequence`, or
    /// the `AtLeastSequence` is 0.
    fn delivery(&self) -> Option<Delivery> {
        if self.stream {
            let historical_only = self.from_primary || self.at_least_sequence.is_some();
            return (!historical_only).then_some(Delivery::Live);
        }
        let at_least = self.at_least_sequence.map(Seq::try_from).transpose().ok()?;
        Some(Delivery::Historical(HistoricalRead {
            from_primary: self.from_primary,
            at_least,
        }))
    }
}

#[test]
fn given_no_go_option_then_the_rust_form_is_the_default() {
    assert_eq!(
        GoOptions::default().rust_form(),
        Some(QueryOptions::default())
    );
}

#[test]
fn given_a_since_sequence_then_one_or_more_is_after_it_and_zero_or_below_is_the_beginning() {
    let since = |value| {
        let go = GoOptions {
            since_sequence: Some(value),
            ..GoOptions::default()
        };
        go.rust_form().map(|options| options.start)
    };
    assert_eq!(since(1), Some(Start::AfterSeq(seq(1))));
    assert_eq!(since(i64::MAX), Some(Start::AfterSeq(seq(i64::MAX))));
    for value in [0, -1, i64::MIN] {
        assert_eq!(since(value), Some(Start::Beginning), "{value}");
    }
}

#[test]
fn given_a_latest_n_then_one_or_more_is_kept_and_zero_is_the_beginning() {
    let latest = |value| {
        let go = GoOptions {
            latest_n: Some(value),
            ..GoOptions::default()
        };
        go.rust_form().map(|options| options.start)
    };
    assert_eq!(latest(0), Some(Start::Beginning));
    for value in [1, 2, u32::MAX] {
        let count = NonZeroU32::new(value).expect("not zero");
        assert_eq!(latest(value), Some(Start::LatestN(count)), "{value}");
    }
}

#[test]
fn given_bounds_at_and_below_zero_then_they_have_no_form() {
    let go = |at_least, to| GoOptions {
        at_least_sequence: at_least,
        to_sequence: to,
        ..GoOptions::default()
    };
    assert_eq!(go(Some(0), None).rust_form(), None);
    assert_eq!(go(Some(-1), None).rust_form(), None);
    assert_eq!(go(None, Some(0)).rust_form(), None);
    assert_eq!(go(None, Some(-1)).rust_form(), None);
    let one = go(Some(1), Some(1)).rust_form().expect("one has a form");
    assert_eq!(one.at_least_target(), Some(seq(1)));
}
