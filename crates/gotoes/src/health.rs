//! Store health: the answer a store gives to "is this store serving
//! correctly". The types are Go's `internal/health`, which the root package
//! aliases in `health.go`. Their wire form belongs to the protocol crate.

use std::fmt;
use std::str::FromStr;

use time::OffsetDateTime;

#[cfg(test)]
mod tests;

/// A store's answer to "is this store serving correctly": its state, one
/// [`HealthReason`] per condition that holds, and when the state last
/// changed. A store reports it from state it already tracks; asking runs no
/// query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    /// [`HealthState::Ok`], [`HealthState::Degraded`] or
    /// [`HealthState::Failed`].
    pub state: HealthState,
    /// One entry per condition that holds, ordered by the condition's
    /// string. It is empty when `state` is [`HealthState::Ok`].
    pub reasons: Vec<HealthReason>,
    /// When `state` last changed.
    pub since: OffsetDateTime,
}

/// A store's overall state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthState {
    /// No condition holds.
    Ok,
    /// The store keeps serving reads, which are correct and ordered and
    /// possibly behind, and retries its own writes; one or more conditions
    /// hold.
    Degraded,
    /// Live queries return an error.
    Failed,
}

impl HealthState {
    /// Every state, in Go's declaration order.
    const ALL: [Self; 3] = [Self::Ok, Self::Degraded, Self::Failed];

    /// The state's name: the string Go's constant holds.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Degraded => "degraded",
            Self::Failed => "failed",
        }
    }
}

impl fmt::Display for HealthState {
    /// Writes the name as a string is written: a width, fill, alignment or
    /// precision in the format is applied, as Go applies them to its string
    /// type.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(self.as_str())
    }
}

impl FromStr for HealthState {
    type Err = UnknownHealthState;

    /// The state whose name is exactly `name`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let known = Self::ALL.into_iter().find(|state| state.as_str() == name);
        known.ok_or_else(|| UnknownHealthState {
            name: name.to_owned(),
        })
    }
}

/// A string that is not the name of a [`HealthState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownHealthState {
    /// The string that was refused.
    pub name: String,
}

impl fmt::Display for UnknownHealthState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown health state {:?}", self.name)
    }
}

impl std::error::Error for UnknownHealthState {}

/// One condition that holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthReason {
    /// The condition that holds.
    pub condition: HealthCondition,
    /// When the underlying condition began, not when it crossed its
    /// threshold.
    pub since: OffsetDateTime,
    /// A sentence naming what the condition is about. It is fixed when the
    /// reason is first reported, except where a condition's documentation
    /// says otherwise.
    pub detail: String,
}

/// Names one condition a store reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthCondition {
    /// The store's erasure runs fail, and the oldest row due for erasure
    /// has been due for over an hour.
    ErasureOverdue,
    /// The shared reader's reads or its watermark checkpoints have been
    /// failing for five minutes or more.
    ReaderFailing,
    /// The shared reader stopped on a failure that retrying cannot fix; the
    /// state is [`HealthState::Failed`].
    ReaderStopped,
    /// A store declared a replica is on a connection that accepts writes.
    ReplicaOnWritableConnection,
    /// The server refuses writes the store makes for itself, on a store
    /// declared writable.
    WritesRefused,
    /// The store's primary could not be reached at start, or has not passed
    /// its checks since; the store retries it.
    PrimaryUnreachable,
    /// One or more replicas could not be reached at start, or have not
    /// passed their checks since; the store retries them and reads the
    /// endpoints that are up.
    ReplicaUnreachable,
    /// An endpoint that was down at start answered later and failed one of
    /// its checks: its table's schema, its server's role, for a replica its
    /// identity, or an error the server sent that is not a refusal of
    /// connections (a refused password, a missing database). The store
    /// keeps retrying the checks.
    EndpointCheckFailed,
    /// A read with `QueryOptions::at_least_sequence` found its replica
    /// behind when its deadline passed, and was served by the primary or
    /// returned an error saying the replica is behind. It clears once 60 s
    /// pass with no such read.
    ReplicaMissedReadDeadline,
    /// The shared reader has found the sequence directly above its
    /// watermark missing, with rows above it, for 30 s.
    HoleOpen,
    /// Rows have arrived more than one past the persisted watermark, and it
    /// has not risen, for 5 min.
    CheckpointsNotAdvancing,
    /// A replica in recovery has not been streaming WAL from its primary at
    /// any sample for 30 s.
    NotStreamingFromPrimary,
    /// The store has not been started, or starting it has not succeeded;
    /// the state is [`HealthState::Failed`].
    NotStarted,
    /// The store has been closed; the state is [`HealthState::Failed`].
    Closed,
}

impl HealthCondition {
    /// Every condition, in Go's declaration order.
    const ALL: [Self; 14] = [
        Self::ErasureOverdue,
        Self::ReaderFailing,
        Self::ReaderStopped,
        Self::ReplicaOnWritableConnection,
        Self::WritesRefused,
        Self::PrimaryUnreachable,
        Self::ReplicaUnreachable,
        Self::EndpointCheckFailed,
        Self::ReplicaMissedReadDeadline,
        Self::HoleOpen,
        Self::CheckpointsNotAdvancing,
        Self::NotStreamingFromPrimary,
        Self::NotStarted,
        Self::Closed,
    ];

    /// The condition's name: the string Go's constant holds.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ErasureOverdue => "erasure_overdue",
            Self::ReaderFailing => "reader_failing",
            Self::ReaderStopped => "reader_stopped",
            Self::ReplicaOnWritableConnection => "replica_on_writable_connection",
            Self::WritesRefused => "writes_refused",
            Self::PrimaryUnreachable => "primary_unreachable",
            Self::ReplicaUnreachable => "replica_unreachable",
            Self::EndpointCheckFailed => "endpoint_check_failed",
            Self::ReplicaMissedReadDeadline => "replica_missed_read_deadline",
            Self::HoleOpen => "hole_open",
            Self::CheckpointsNotAdvancing => "checkpoints_not_advancing",
            Self::NotStreamingFromPrimary => "not_streaming_from_primary",
            Self::NotStarted => "not_started",
            Self::Closed => "closed",
        }
    }
}

impl fmt::Display for HealthCondition {
    /// Writes the name as a string is written: a width, fill, alignment or
    /// precision in the format is applied, as Go applies them to its string
    /// type.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(self.as_str())
    }
}

impl FromStr for HealthCondition {
    type Err = UnknownHealthCondition;

    /// The condition whose name is exactly `name`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let known = Self::ALL
            .into_iter()
            .find(|condition| condition.as_str() == name);
        known.ok_or_else(|| UnknownHealthCondition {
            name: name.to_owned(),
        })
    }
}

/// A string that is not the name of a [`HealthCondition`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownHealthCondition {
    /// The string that was refused.
    pub name: String,
}

impl fmt::Display for UnknownHealthCondition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown health condition {:?}", self.name)
    }
}

impl std::error::Error for UnknownHealthCondition {}

/// A store that reports its [`Health`].
pub trait HealthReporter {
    /// The store's health now, from state it already tracks.
    fn health(&self) -> Health;
}
