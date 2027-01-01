//! The report of the erasure of expired events through health: the rule of
//! the PostgreSQL store's `erasure_overdue` condition, for the store's own
//! erasure loop (`MAPPING.md`, Area Q, the trait row). Go:
//! `eraseExpiredAndReport` and `erasureOverdue`
//! (`postgresstore/shared_reader_erasure.go`, `erase_expired.go`),
//! `recordErasureRun` (`health_inputs.go`) and `erasureOverdueAlerting`
//! (`health_evaluate.go`), at commit 8fb72a1.

use std::time::Duration;

use gotoes::expired_erasure::erasable_before;
use gotoes::{Health, HealthCondition, HealthReason, HealthState, Instant};
use rusqlite::Connection;
use time::OffsetDateTime;
use time::macros::datetime;

use crate::Error;
use crate::common::database::{Columns, Database, Value};
use crate::common::sql::row;

#[cfg(test)]
mod tests;
mod text;

/// How long the oldest event due for erasure may have been due, at this
/// failed run and the one before it, before `erasure_overdue` is set: one
/// hour. Go's `erasureOverdueAlert`, which it says was chosen, not
/// measured: sixty runs of the loop (founder decision 2026-10-14).
const ERASURE_OVERDUE_ALERT: Duration = Duration::from_hours(1);

/// The earliest expiry before a time, of the events whose expiry is set,
/// over the expiry index. Go: the `min(erasure_expires_at)` of
/// `erasureOverdue`.
const OLDEST_DUE: &str = concat!(
    "SELECT expires_seconds, expires_nanos FROM ",
    table!(events),
    " WHERE expires_seconds IS NOT NULL AND (expires_seconds, expires_nanos) < (?1, ?2)
     ORDER BY expires_seconds, expires_nanos LIMIT 1"
);

/// The erasure runs' report: the problem of the failed runs since the last
/// run that succeeded, the `erasure_overdue` condition, and when the
/// health state last changed.
#[derive(Debug)]
pub(crate) struct ErasureReport {
    problem: Option<Problem>,
    condition: Option<HealthReason>,
    state_since: OffsetDateTime,
}

/// The erasure problem: when its first failed run was recorded, and the
/// overdue age its last failed run measured. Go: `erasureProblem`.
#[derive(Debug)]
struct Problem {
    since: OffsetDateTime,
    since_instant: Instant,
    /// The age the last failed run measured; zero when it measured none,
    /// as Go's `lastOverdue` is then.
    last: Duration,
}

impl Default for ErasureReport {
    /// No problem, no condition, and Go's zero time, 0001-01-01 00:00 UTC,
    /// as the state's change: the state has not changed.
    fn default() -> Self {
        Self {
            problem: None,
            condition: None,
            state_since: datetime!(0001-01-01 00:00 UTC),
        }
    }
}

impl ErasureReport {
    /// A run that succeeded at `now`: the problem ends and the condition
    /// clears. Go: `problemEnded(problemErasure)`.
    pub(crate) fn succeeded(&mut self, now: OffsetDateTime) {
        self.problem = None;
        self.clear(now);
    }

    /// A run that failed, recorded at `at` and `at_instant`: `overdue` is
    /// the age the store measured after the failure, `None` when the
    /// measure failed too. Sets `erasure_overdue` when the rule holds
    /// ([`alerting`]) and it is not set, and clears it when the rule does
    /// not hold. Go: `eraseExpiredAndReport` and `recordErasureRun`.
    pub(crate) fn failed(
        &mut self,
        overdue: Option<Duration>,
        at: OffsetDateTime,
        at_instant: Instant,
    ) {
        let problem = self.problem.get_or_insert(Problem {
            since: at,
            since_instant: at_instant,
            last: Duration::ZERO,
        });
        let previous = problem.last;
        let lasted = at_instant.saturating_duration_since(problem.since_instant);
        problem.last = overdue.unwrap_or(Duration::ZERO);
        let since = problem.since;
        match (
            alerting(overdue, previous, lasted),
            self.condition.is_some(),
        ) {
            (true, false) => {
                let detail = text::erasure_overdue(overdue, previous, since);
                self.condition = Some(HealthReason::new(
                    HealthCondition::ErasureOverdue,
                    since,
                    detail,
                ));
                self.state_since = at;
            }
            (false, true) => self.clear(at),
            _ => {}
        }
    }

    /// The store closed at `now`: the problem ends and the condition
    /// clears, as Go's health stops tracking at `Close`.
    pub(crate) fn closed(&mut self, now: OffsetDateTime) {
        self.succeeded(now);
    }

    /// The store's health: [`HealthState::Degraded`] with the condition
    /// while it holds, otherwise [`HealthState::Ok`] with no reasons.
    pub(crate) fn health(&self) -> Health {
        match &self.condition {
            Some(reason) => Health::new(
                HealthState::Degraded,
                vec![reason.clone()],
                self.state_since,
            ),
            None => Health::new(HealthState::Ok, Vec::new(), self.state_since),
        }
    }

    /// Clears the condition, the state changing at `now` when it was set.
    fn clear(&mut self, now: OffsetDateTime) {
        if self.condition.take().is_some() {
            self.state_since = now;
        }
    }
}

/// Whether a failed run sets `erasure_overdue`: when it measured an age,
/// that age and the one the failed run before it in the problem measured
/// (`previous`, zero when there was none or it measured none) are both
/// over [`ERASURE_OVERDUE_ALERT`]; when it measured none, the problem has
/// `lasted` over it. Go: `erasureOverdueAlerting`.
fn alerting(overdue: Option<Duration>, previous: Duration, lasted: Duration) -> bool {
    match overdue {
        Some(age) => age > ERASURE_OVERDUE_ALERT && previous > ERASURE_OVERDUE_ALERT,
        None => lasted > ERASURE_OVERDUE_ALERT,
    }
}

/// How long the oldest event due for erasure at `now` has been due: from
/// the moment it became erasable to [`erasable_before`]`(now)`, the
/// earliest expiry before it; zero when no event is due, as Go's
/// `erasureOverdue` returns 0 then. Go: `erasureOverdue`.
pub(crate) fn overdue(connection: &Connection, now: OffsetDateTime) -> Result<Duration, Error> {
    let before = erasable_before(now);
    let (seconds, nanos, _) = row::time(before);
    let parameters = [Value::Integer(seconds), Value::Integer(nanos)];
    let answer = Database::query(connection, OLDEST_DUE, &parameters)?;
    let Some(oldest) = answer.into_iter().next() else {
        return Ok(Duration::ZERO);
    };
    let mut columns = Columns::new(oldest);
    let oldest = row::at((columns.integer()?, columns.integer()?, 0))?;
    Ok((before - oldest).unsigned_abs())
}
