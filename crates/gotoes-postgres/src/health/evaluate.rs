//! Turns a store's tracked inputs into its `Health`. Go: `evaluateHealth`,
//! `failedWith`, `heldReasons`, `readerFailing`, `writesRefused` and
//! `nextThresholdCrossing` (`health_evaluate.go`), and the shared reader's
//! two thresholds (`health_reader_conditions.go`) at commit d9c89c7.

use std::time::{Duration, Instant};

use gotoes::{Health, HealthCondition, HealthReason, HealthState};

use super::inputs::{HealthInputs, Phase, Tracked};
use crate::reader_error_log::{READER_ERROR_ESCALATION, problem_escalated};
use crate::reader_problem::Timestamp;

/// How long the sequence directly above the shared reader's watermark
/// must stay missing, with rows above it, before `hole_open` is reported.
/// Go: `holeOpenAfter`, chosen, not measured (founder decision
/// 2026-10-14): an append holds its sequence for the length of its
/// transaction, which is milliseconds unless something is wrong.
pub(crate) const HOLE_OPEN_AFTER: Duration = Duration::from_secs(30);

/// How long rows must have been more than one past the persisted
/// watermark, with no rise of it, before `checkpoints_not_advancing` is
/// reported. Go: `checkpointsStalledAfter`, chosen, not measured (founder
/// decision 2026-10-14): a writable store records one at least every
/// minute while rows arrive.
pub(crate) const CHECKPOINTS_STALLED_AFTER: Duration = Duration::from_mins(5);

/// The `Health` of `inputs` at `now`. Its `since` is `now`'s wall time;
/// the tracker sets the `since` it publishes, which depends on what it
/// published before. Before `start` and after `close` the store is
/// `Failed` with `not_started` or `closed`; once the reader has stopped it
/// is `Failed`; otherwise `Degraded` while any condition holds, and `Ok`
/// with no reasons when none does. Go: `evaluateHealth`.
pub(crate) fn evaluate_health(inputs: &HealthInputs, now: Timestamp) -> Health {
    match inputs.phase {
        Phase::NotStarted => {
            return failed_with(
                HealthCondition::NotStarted,
                inputs.created_at,
                "Start has not succeeded; live queries return an error",
            );
        }
        Phase::Closed => {
            return failed_with(
                HealthCondition::Closed,
                inputs.closed_at.unwrap_or(now),
                "Close was called; live queries return an error",
            );
        }
        Phase::Started => {}
    }
    let mut reasons = held_reasons(inputs, now);
    reasons.sort_by(|a, b| a.condition.as_str().cmp(b.condition.as_str()));
    let state = if inputs.stopped.is_some() {
        HealthState::Failed
    } else if reasons.is_empty() {
        HealthState::Ok
    } else {
        HealthState::Degraded
    };
    Health::new(state, reasons, now.wall)
}

/// A `Failed` health with one reason. Go: `failedWith`.
fn failed_with(condition: HealthCondition, since: Timestamp, detail: &str) -> Health {
    let reason = HealthReason::new(condition, since.wall, detail.to_owned());
    Health::new(HealthState::Failed, vec![reason], since.wall)
}

/// One reason per condition that holds at `now`. Go: `heldReasons`, less
/// the replica and missed-read conditions.
fn held_reasons(inputs: &HealthInputs, now: Timestamp) -> Vec<HealthReason> {
    let held = [
        (HealthCondition::ReaderStopped, inputs.stopped.clone()),
        (
            HealthCondition::ReaderFailing,
            reader_failing(inputs, now.monotonic),
        ),
        (
            HealthCondition::ErasureOverdue,
            inputs.erasure_overdue.clone(),
        ),
        (HealthCondition::WritesRefused, writes_refused(inputs)),
        (HealthCondition::HoleOpen, hole_open(inputs, now.monotonic)),
        (
            HealthCondition::CheckpointsNotAdvancing,
            checkpoints_not_advancing(inputs, now.monotonic),
        ),
        (
            HealthCondition::PrimaryUnreachable,
            inputs.endpoint_reason(false),
        ),
        (
            HealthCondition::EndpointCheckFailed,
            inputs.endpoint_reason(true),
        ),
    ];
    held.into_iter()
        .filter_map(|(condition, reason)| {
            reason.map(|reason| HealthReason::new(condition, reason.since.wall, reason.detail))
        })
        .collect()
}

/// The earlier of two reasons' starts, on the monotonic clock.
fn earlier(held: Option<Timestamp>, since: Timestamp) -> Timestamp {
    held.filter(|held| held.monotonic <= since.monotonic)
        .unwrap_or(since)
}

/// `reader_failing`: the delivery and checkpoint problems that have lasted
/// five minutes at `now`, since the earliest of their starts, each named
/// with its first failure. Go: `readerFailing`.
fn reader_failing(inputs: &HealthInputs, now: Instant) -> Option<Tracked> {
    let problems = [
        ("delivery", &inputs.delivery),
        ("checkpoint", &inputs.checkpoint),
    ];
    let mut since = None;
    let mut details = Vec::new();
    for (name, problem) in problems {
        let Some(problem) = problem else { continue };
        if !problem_escalated(problem.since.monotonic, now) {
            continue;
        }
        since = Some(earlier(since, problem.since));
        details.push(format!("{name}: {}", problem.detail));
    }
    since.map(|since| Tracked {
        since,
        detail: details.join("; "),
    })
}

/// `writes_refused`: since the oldest set source was set, naming every set
/// source with its cause, in Go's order. Go: `writesRefused`.
fn writes_refused(inputs: &HealthInputs) -> Option<Tracked> {
    let mut since = None;
    let mut named = Vec::new();
    for (source, refusal) in &inputs.refusals {
        since = Some(earlier(since, refusal.since));
        named.push(format!("{} ({})", source.as_str(), refusal.detail));
    }
    since.map(|since| Tracked {
        since,
        detail: format!("refused at: {}", named.join(", ")),
    })
}

/// `hole_open` at `now`. Go: `trackedHole.heldAt`.
fn hole_open(inputs: &HealthInputs, now: Instant) -> Option<Tracked> {
    let hole = inputs.hole?;
    (now.saturating_duration_since(hole.since.monotonic) >= HOLE_OPEN_AFTER).then(|| Tracked {
        since: hole.since,
        detail: format!("sequence {} missing with rows above it", hole.seq),
    })
}

/// `checkpoints_not_advancing` at `now`. Go: `trackedLag.heldAt`.
fn checkpoints_not_advancing(inputs: &HealthInputs, now: Instant) -> Option<Tracked> {
    let lag = inputs.lag?;
    (now.saturating_duration_since(lag.since.monotonic) >= CHECKPOINTS_STALLED_AFTER).then(|| {
        Tracked {
            since: lag.since,
            detail: format!(
                "rows above sequence {} have arrived, and the persisted watermark has stayed at {}",
                lag.persisted.saturating_add(1),
                lag.persisted
            ),
        }
    })
}

/// The earliest time after `now` at which a condition that does not hold
/// at `now` will, with the inputs unchanged; `None` when there is none or
/// the store is not started. A time past `Instant`'s range is never. Go:
/// `nextThresholdCrossing`, less the missed-read clearing (phase G).
pub(crate) fn next_threshold_crossing(inputs: &HealthInputs, now: Instant) -> Option<Instant> {
    if inputs.phase != Phase::Started {
        return None;
    }
    let starts = [
        inputs.hole.map(|hole| (hole.since, HOLE_OPEN_AFTER)),
        inputs.lag.map(|lag| (lag.since, CHECKPOINTS_STALLED_AFTER)),
        inputs
            .delivery
            .as_ref()
            .map(|problem| (problem.since, READER_ERROR_ESCALATION)),
        inputs
            .checkpoint
            .as_ref()
            .map(|problem| (problem.since, READER_ERROR_ESCALATION)),
    ];
    starts
        .into_iter()
        .flatten()
        .filter_map(|(since, after)| since.monotonic.checked_add(after))
        .filter(|crossing| *crossing > now)
        .min()
}
