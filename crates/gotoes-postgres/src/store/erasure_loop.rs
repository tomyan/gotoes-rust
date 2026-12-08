//! The store's time-based erasure: a run every minute between `start` and
//! `close`, each failed run reported to the reader failure handler as an
//! attempt of the erasure problem, with how long the oldest row due for
//! erasure has waited. Go: `erasureProblem`, `eraseExpiredLoop` and
//! `eraseExpiredAndReport` (`shared_reader_erasure.go`) and
//! `store.RunExpiredErasure` (`internal/store/erase_expired.go`) at commit
//! d9c89c7.

use std::time::{Duration, Instant};

use gotoes::Clock;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

use super::Store;
use crate::erasure::expiry::EXPIRED_ERASURE_INTERVAL;
use crate::health::inputs::ProblemKind;
use crate::reader_problem::{FailedAttempt, ReaderProblem, Retry};
use crate::ticker::next_tick;
use crate::{
    ConnectionSource, ErasureOverdue, ErasureReport, Next, ReaderFailureCause, ReaderStep,
};

/// The time from `start` to the first run and between runs, one minute,
/// as the waits on the clock take it.
fn interval() -> Duration {
    EXPIRED_ERASURE_INTERVAL.unsigned_abs()
}

/// The erasure problem, and the overdue age its last failed run measured,
/// which the next failed run carries as its `previous`. Go:
/// `erasureProblem`.
#[derive(Debug, Default)]
pub(crate) struct ErasureProblem {
    problem: ReaderProblem,
    last_overdue: Option<ErasureOverdue>,
}

impl<S, C> Store<S, C>
where
    S: ConnectionSource + Clone + 'static,
    C: Clock + Clone + 'static,
{
    /// Spawns, on `runtime`, the task that makes a run every
    /// [`EXPIRED_ERASURE_INTERVAL`], the first one interval after it is
    /// spawned, until it is dropped, which drops a run in progress. Go:
    /// `eraseExpiredLoop` under `begin`.
    pub(super) fn spawn_erasure(&self, runtime: &Handle) -> JoinHandle<()> {
        let store = self.handle();
        // Read here, so that the runs are counted from the start, however
        // late the task first runs.
        let started = self.parts.clock.instant();
        runtime.spawn(async move { store.erase_expired_loop(started).await })
    }

    /// Makes a run at each whole interval from `started`, on the store's
    /// clock: a run that outlasts an interval is followed at once by the
    /// next, and the intervals missed meanwhile are dropped, as Go's ticker
    /// drops them. Go: `store.RunExpiredErasure`.
    async fn erase_expired_loop(&self, started: Instant) {
        let clock = &self.parts.clock;
        let mut problem = ErasureProblem::default();
        let mut tick = started;
        loop {
            let (wait, next) = next_tick(tick, clock.instant(), interval());
            tick = next;
            if !wait.is_zero() {
                clock.sleep(wait).await;
            }
            self.erase_expired_and_report(&mut problem).await;
        }
    }
}

impl<S: ConnectionSource + 'static, C: Clock> Store<S, C> {
    /// Makes one run. A successful run ends `problem` and the health's
    /// erasure problem. A failed run measures how long the oldest row due
    /// for erasure has waited, joins the measurement's failure to the
    /// run's, and is recorded on `problem`, given to the health and then
    /// to the reader failure handler, to be tried again at the next run.
    /// A run whose future is dropped, which `close` does, reports nothing.
    /// Go: `eraseExpiredAndReport`.
    pub(crate) async fn erase_expired_and_report(&self, problem: &mut ErasureProblem) {
        let Err(error) = self.erase_expired_run().await else {
            *problem = ErasureProblem::default();
            self.health()
                .problem_ended(ProblemKind::Erasure, self.timestamp());
            return;
        };
        let run_text = error.to_string();
        let (overdue, cause) = match self.erasure_overdue(self.parts.clock.now()).await {
            Ok(overdue) => (overdue, ReaderFailureCause::new(run_text, error)),
            Err(measure) => {
                let measure_text = format!("measure the oldest row due for erasure: {measure}");
                let cause = ReaderFailureCause::joined(&run_text, error, &measure_text, measure);
                (ErasureOverdue::Unknown, cause)
            }
        };
        let attempt = FailedAttempt {
            table_name: self.parts.table_name.clone(),
            cause,
            watermark: self.buffer_stats().and_then(|stats| stats.watermark),
            step: ReaderStep::Erase(ErasureReport {
                overdue,
                previous: problem.last_overdue,
            }),
            retry: Retry::Then(Next::RetryIn(interval())),
        };
        let report = problem.problem.record(attempt, self.timestamp(), false);
        problem.last_overdue = Some(overdue);
        self.health().problem_failed(&report, self.timestamp());
        self.report(report).await;
    }
}
