//! What [`HealthState`] and [`HealthCondition`] share: a fixed list of
//! variants, each named by the string Go's constant holds, and parsed back
//! from exactly that string.

use super::{HealthCondition, HealthState};

/// An enum whose variants are named by Go's strings.
pub(super) trait GoName: Copy + 'static {
    /// Every variant, in Go's declaration order.
    const ALL: &'static [Self];

    /// The variant's name: the string Go's constant holds.
    fn go_name(self) -> &'static str;
}

/// The variant whose name is exactly `name`.
pub(super) fn parse_go_name<T: GoName>(name: &str) -> Option<T> {
    T::ALL
        .iter()
        .copied()
        .find(|variant| variant.go_name() == name)
}

impl GoName for HealthState {
    const ALL: &'static [Self] = &[Self::Ok, Self::Degraded, Self::Failed];

    fn go_name(self) -> &'static str {
        self.as_str()
    }
}

impl GoName for HealthCondition {
    const ALL: &'static [Self] = &[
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

    fn go_name(self) -> &'static str {
        self.as_str()
    }
}
