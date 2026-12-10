//! The inputs of a store's health: what the store already tracks, recorded
//! where it happens, with the time each condition began and a detail fixed
//! when it is first recorded. Go: `health_inputs.go`, the shared reader's
//! part of `health_reader_conditions.go`, and `problemOf` and
//! `refusedSource` (`reader_error_class.go`) at commit d9c89c7.

use std::collections::BTreeMap;

pub(crate) use super::conditions::{Hole, Lag};
use super::details::{erasure_overdue, first_failure, sqlstate_of};
use super::endpoint::EndpointDown;
use crate::error_class::{ErrorFacts, is_write_refusal};
use crate::reader_error_log::erasure_overdue_alerting;
use crate::reader_problem::Timestamp;
use crate::{ReaderFailure, ReaderStep};

/// Where the store is in its lifecycle. Go: `healthPhase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    NotStarted,
    Started,
    Closed,
}

/// One of the store's three problems. Go: `problemKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProblemKind {
    /// Failed advances, at the read or the fill step.
    Delivery,
    /// Failed checks of the checkpoint.
    Checkpoint,
    /// Failed erasure runs (slice E7).
    Erasure,
}

/// A source of `writes_refused`: `start`'s check, or one kind of write the
/// store makes for itself, in the order the detail names them. Go:
/// `writeSource` and `writeSources`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum WriteSource {
    Start,
    Fill,
    Checkpoint,
    Erase,
}

impl WriteSource {
    /// Go's name for the source.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Fill => "fill",
            Self::Checkpoint => "checkpoint",
            Self::Erase => "erase",
        }
    }
}

/// A condition's start and its fixed detail. Go: `trackedReason`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tracked {
    pub(crate) since: Timestamp,
    pub(crate) detail: String,
}

/// Everything the evaluation reads. Go: `healthInputs`, less the replica
/// and missed-read inputs (phase G).
#[derive(Debug, Clone)]
pub(crate) struct HealthInputs {
    pub(crate) phase: Phase,
    pub(crate) created_at: Timestamp,
    pub(crate) closed_at: Option<Timestamp>,
    /// The delivery problem in progress, with its first failure described.
    pub(crate) delivery: Option<Tracked>,
    /// The checkpoint problem in progress, likewise.
    pub(crate) checkpoint: Option<Tracked>,
    /// Set while the last failed erasure run is one the default log logs at
    /// Error.
    pub(crate) erasure_overdue: Option<Tracked>,
    /// The sources of `writes_refused` that are set.
    pub(crate) refusals: BTreeMap<WriteSource, Tracked>,
    pub(crate) hole: Option<Hole>,
    pub(crate) lag: Option<Lag>,
    /// The unrecoverable failure that ended the reader.
    pub(crate) stopped: Option<Tracked>,
    /// The endpoint while it is down. Go: `unreachable`.
    pub(crate) endpoint_down: Option<EndpointDown>,
}

/// The problem an attempt at `step` belongs to. Go: `problemOf`.
pub(crate) const fn problem_of(step: ReaderStep) -> ProblemKind {
    match step {
        ReaderStep::Checkpoint => ProblemKind::Checkpoint,
        ReaderStep::Erase(_) => ProblemKind::Erasure,
        ReaderStep::Read | ReaderStep::Fill => ProblemKind::Delivery,
    }
}

/// The source of `writes_refused` a failed attempt sets: a write the server
/// refused (25006 or 42501) at the fill, checkpoint or erase step. Go:
/// `refusedSource`.
pub(crate) fn refused_source(failure: &ReaderFailure) -> Option<WriteSource> {
    let facts = ErrorFacts {
        sqlstate: failure
            .cause
            .sqlstate()
            .map(tokio_postgres::error::SqlState::code),
        kinds: &[],
    };
    if !is_write_refusal(&facts) {
        return None;
    }
    match failure.step {
        ReaderStep::Fill => Some(WriteSource::Fill),
        ReaderStep::Checkpoint => Some(WriteSource::Checkpoint),
        ReaderStep::Erase(_) => Some(WriteSource::Erase),
        ReaderStep::Read => None,
    }
}

/// The two moments a failure carries.
const fn since_of(failure: &ReaderFailure) -> Timestamp {
    Timestamp {
        wall: failure.since,
        monotonic: failure.since_instant,
    }
}

const fn at_of(failure: &ReaderFailure) -> Timestamp {
    Timestamp {
        wall: failure.at,
        monotonic: failure.at_instant,
    }
}

impl HealthInputs {
    /// The inputs of a store built at `created_at`, not started. Go:
    /// `newHealthInputs`.
    pub(crate) const fn new(created_at: Timestamp) -> Self {
        Self {
            phase: Phase::NotStarted,
            created_at,
            closed_at: None,
            delivery: None,
            checkpoint: None,
            erasure_overdue: None,
            refusals: BTreeMap::new(),
            hole: None,
            lag: None,
            stopped: None,
            endpoint_down: None,
        }
    }

    /// Moves the inputs to started, with the refusal `start` found, if
    /// any. Go: `begin` for a store declared writable.
    pub(crate) fn begin(&mut self, refused_at_start: Option<String>, now: Timestamp) {
        self.phase = Phase::Started;
        if let Some(detail) = refused_at_start {
            self.refusals
                .insert(WriteSource::Start, Tracked { since: now, detail });
        }
    }

    /// Records a failed attempt of one of the problems, and the refusal of
    /// a write it carries; reports whether an input changed. A problem's
    /// detail is its first failure's. Go: `recordFailure`.
    pub(crate) fn record_failure(&mut self, failure: &ReaderFailure) -> bool {
        let problem = match problem_of(failure.step) {
            ProblemKind::Delivery => Some(&mut self.delivery),
            ProblemKind::Checkpoint => Some(&mut self.checkpoint),
            ProblemKind::Erasure => None,
        };
        let mut changed = false;
        if let Some(problem) = problem
            && problem.is_none()
        {
            *problem = Some(Tracked {
                since: since_of(failure),
                detail: first_failure(failure),
            });
            changed = true;
        }
        if problem_of(failure.step) == ProblemKind::Erasure {
            changed = self.record_erasure_run(failure);
        }
        if let Some(source) = refused_source(failure) {
            let detail = sqlstate_of(&failure.cause);
            changed = self.record_refusal(source, detail, at_of(failure)) || changed;
        }
        changed
    }

    /// Sets `erasure_overdue`, since the problem began, when the failed run
    /// is one the default log logs at Error and it is not set, and clears
    /// it when the run is not; reports whether it changed. Go:
    /// `recordErasureRun`.
    fn record_erasure_run(&mut self, failure: &ReaderFailure) -> bool {
        let alerting = erasure_overdue_alerting(failure);
        match (alerting, self.erasure_overdue.is_some()) {
            (true, false) => {
                self.erasure_overdue = Some(Tracked {
                    since: since_of(failure),
                    detail: erasure_overdue(failure),
                });
                true
            }
            (false, true) => {
                self.erasure_overdue = None;
                true
            }
            _ => false,
        }
    }

    /// Sets `source` at `at`, unless it is set. Go: `recordRefusal`.
    pub(crate) fn record_refusal(
        &mut self,
        source: WriteSource,
        detail: String,
        at: Timestamp,
    ) -> bool {
        if self.refusals.contains_key(&source) {
            return false;
        }
        self.refusals.insert(source, Tracked { since: at, detail });
        true
    }

    /// Ends a problem, and clears the source its success clears. Go:
    /// `endProblem`.
    pub(crate) fn end_problem(&mut self, kind: ProblemKind) -> bool {
        match kind {
            ProblemKind::Delivery => {
                let cleared = self.clear(WriteSource::Fill);
                self.delivery.take().is_some() || cleared
            }
            ProblemKind::Checkpoint => {
                let cleared = self.clear(WriteSource::Checkpoint);
                self.checkpoint.take().is_some() || cleared
            }
            ProblemKind::Erasure => {
                let erase = self.clear(WriteSource::Erase);
                let start = self.clear(WriteSource::Start);
                self.erasure_overdue.take().is_some() || erase || start
            }
        }
    }

    /// Records a write the server accepted: it clears start, and a
    /// checkpoint clears checkpoint too. Go: `writeAccepted`.
    pub(crate) fn write_accepted(&mut self, source: WriteSource) -> bool {
        let start = self.clear(WriteSource::Start);
        if source == WriteSource::Checkpoint {
            return self.clear(WriteSource::Checkpoint) || start;
        }
        start
    }

    /// Records the unrecoverable failure that ended the reader; its
    /// problems are no longer reported as failing. Go: `stop`.
    pub(crate) fn stop(&mut self, detail: String, at: Timestamp) -> bool {
        if self.stopped.is_some() {
            return false;
        }
        self.stopped = Some(Tracked { since: at, detail });
        self.delivery = None;
        self.checkpoint = None;
        true
    }

    /// Unsets `source`, and reports whether it was set. Go: `clear`.
    fn clear(&mut self, source: WriteSource) -> bool {
        self.refusals.remove(&source).is_some()
    }
}
