//! Tests of the health inputs, their evaluation and the tracker, which
//! need no database: ports of Go's internal health tests at commit
//! d9c89c7.

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Health, HealthCondition, HealthReason, HealthState, Seq};
use time::OffsetDateTime;
use time::macros::datetime;

use super::evaluate::evaluate_health;
use super::inputs::HealthInputs;
use crate::reader_failure::golden_tests::{cause, timestamp};
use crate::reader_problem::Timestamp;
use crate::table_name::tests::table_name;
use crate::{Next, ReaderFailure, ReaderStep};

mod condition_tests;
mod endpoint_tests;
mod erasure_tests;
mod input_tests;
mod tracker_tests;

/// Go's tests' moment, 2026-10-16 12:00 UTC.
const FIRST: OffsetDateTime = datetime!(2026-10-16 12:00:00 UTC);

/// `FIRST` moved on by `by`, with its monotonic reading.
fn at(by: Duration) -> Timestamp {
    timestamp(FIRST + by)
}

/// `FIRST` moved on by `by` less a nanosecond.
fn just_before(by: Duration) -> Timestamp {
    timestamp(FIRST + by - Duration::from_nanos(1))
}

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

/// Started inputs. Go: `startedHealthInputs`.
fn started_inputs(at: Timestamp) -> HealthInputs {
    let mut inputs = HealthInputs::new(at);
    inputs.begin(None, at);
    inputs
}

/// A recoverable failure at `step` with `text` as its cause, whose problem
/// began at `since` and which ended at `ended`.
fn failure(step: ReaderStep, text: &str, since: Timestamp, ended: Timestamp) -> ReaderFailure {
    ReaderFailure {
        table: table_name("health_events"),
        cause: cause(text),
        watermark: None,
        since: since.wall,
        at: ended.wall,
        attempt: NonZeroU32::MIN,
        step,
        next: Next::RetryIn(Duration::from_secs(1)),
        since_instant: since.monotonic,
        at_instant: ended.monotonic,
    }
}

/// The conditions of `health`'s reasons, in order.
fn conditions(health: &Health) -> Vec<HealthCondition> {
    health
        .reasons
        .iter()
        .map(|reason| reason.condition)
        .collect()
}

/// The one reason of `health`.
fn only_reason(health: &Health) -> &HealthReason {
    let [reason] = health.reasons.as_slice() else {
        panic!("one reason: {health:?}");
    };
    reason
}

/// A reason as a tuple, to compare whole.
type Reason = (HealthCondition, OffsetDateTime, String);

/// `health` as its state, its `since` and its reasons, to compare whole.
fn summary(health: &Health) -> (HealthState, OffsetDateTime, Vec<Reason>) {
    let reasons = health
        .reasons
        .iter()
        .map(|reason| (reason.condition, reason.since, reason.detail.clone()))
        .collect();
    (health.state, health.since, reasons)
}

/// A reason's tuple.
fn reason(condition: HealthCondition, since: Timestamp, detail: &str) -> Reason {
    (condition, since.wall, detail.to_owned())
}

/// The state of `inputs` at `now`.
fn state_at(inputs: &HealthInputs, now: Timestamp) -> HealthState {
    evaluate_health(inputs, now).state
}
