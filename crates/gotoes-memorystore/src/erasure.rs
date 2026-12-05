//! Erasure: of one aggregate's events, and of the events whose expiry has
//! passed. Go: `memorystore/erase_aggregate.go`, `eraseExpired` and
//! `erasable` of `memorystore/erase_expired.go`, and `ValidateEraseScope`,
//! `ErasableBefore` and `ExpiredErasureMargin` of `internal/store`.
//!
//! The rules of `internal/store` are private copies of `gotoes-postgres`'s
//! (`erasure::expiry`, `erasure::scope`); both belong in `gotoes`
//! (`TIDY.md`, "2026-12-05, slice M1", item 2).

use std::fmt;

use gotoes::{Event, StoreError, StoreErrorKind};
use time::{Duration, OffsetDateTime, PrimitiveDateTime};

use crate::append::key_of;
use crate::store::State;
use crate::{Error, MemoryStore};

#[cfg(test)]
mod aggregate_tests;
#[cfg(test)]
mod expired_tests;
#[cfg(test)]
mod tests;

/// How long past its expiry an event is kept before it is erased, so that
/// an event that has only just expired is not removed under a reader that
/// judged it live a moment before. Go: `store.ExpiredErasureMargin`, which
/// says it was chosen, not measured.
const EXPIRED_ERASURE_MARGIN: Duration = Duration::minutes(5);

/// An erasure scope with an empty parameter: the first, in the order owner,
/// namespace, aggregate type, aggregate ID. Go returns an untyped error
/// from `store.ValidateEraseScope`.
///
/// # Examples
///
/// ```
/// use gotoes_memorystore::{AggregateScope, EraseScopeError, Error, MemoryStore};
///
/// let store = MemoryStore::new();
/// let refused = store.erase_aggregate_events(AggregateScope {
///     owner: "team:demo",
///     namespace: "quotes",
///     aggregate_type: "delivery",
///     aggregate_id: "",
/// });
/// assert_eq!(refused, Err(Error::EraseScope(EraseScopeError::AggregateIdRequired)));
/// assert_eq!(
///     refused.unwrap_err().to_string(),
///     "erase aggregate ID is required"
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EraseScopeError {
    /// The owner is empty.
    OwnerRequired,
    /// The namespace is empty.
    NamespaceRequired,
    /// The aggregate type is empty.
    AggregateTypeRequired,
    /// The aggregate ID is empty.
    AggregateIdRequired,
}

impl fmt::Display for EraseScopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parameter = match self {
            Self::OwnerRequired => "owner",
            Self::NamespaceRequired => "namespace",
            Self::AggregateTypeRequired => "aggregate type",
            Self::AggregateIdRequired => "aggregate ID",
        };
        write!(formatter, "erase {parameter} is required")
    }
}

impl std::error::Error for EraseScopeError {}

impl StoreError for EraseScopeError {
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// The aggregate an erasure names: its owner, namespace, aggregate type
/// and aggregate ID, each matched exactly. Go: the four parameters of
/// `EraseAggregateEvents`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AggregateScope<'a> {
    /// The owner.
    pub owner: &'a str,
    /// The namespace.
    pub namespace: &'a str,
    /// The aggregate type.
    pub aggregate_type: &'a str,
    /// The aggregate instance.
    pub aggregate_id: &'a str,
}

impl MemoryStore {
    /// Removes every event of exactly this owner, namespace, aggregate type
    /// and aggregate ID, with its idempotency key, so that its ID can be
    /// appended again, and returns the number removed. Go:
    /// `Store.EraseAggregateEvents`.
    ///
    /// # Errors
    ///
    /// [`Error::EraseScope`] when a parameter is empty; nothing is removed.
    pub fn erase_aggregate_events(&self, scope: AggregateScope<'_>) -> Result<u64, Error> {
        check_erase_scope(scope)?;
        Ok(remove(&mut self.write(), |event| {
            let metadata = &event.metadata;
            metadata.owner == scope.owner
                && metadata.namespace == scope.namespace
                && metadata.aggregate_type == scope.aggregate_type
                && metadata.aggregate_id == scope.aggregate_id
        }))
    }

    /// Removes every event whose expiry is more than five minutes before
    /// the time read at the call, with its idempotency key, so that its ID
    /// can be appended again, and returns the number removed. Go: the
    /// memory store's `eraseExpired`, which its erasure loop runs, and the
    /// PostgreSQL store's `EraseExpiredEvents`.
    #[expect(
        clippy::must_use_candidate,
        reason = "the call is made to erase; a caller may ignore the count"
    )]
    pub fn erase_expired_events(&self) -> u64 {
        self.erase_expired_at(OffsetDateTime::now_utc())
    }

    /// [`erase_expired_events`](Self::erase_expired_events) at `now`. Go:
    /// `eraseExpired`.
    pub(crate) fn erase_expired_at(&self, now: OffsetDateTime) -> u64 {
        let before = erasable_before(now);
        remove(&mut self.write(), |event| erasable(event, before))
    }
}

/// Refuses a scope with an empty parameter. Go: `store.ValidateEraseScope`.
fn check_erase_scope(scope: AggregateScope<'_>) -> Result<(), EraseScopeError> {
    let AggregateScope {
        owner,
        namespace,
        aggregate_type,
        aggregate_id,
    } = scope;
    let parameters = [
        (owner, EraseScopeError::OwnerRequired),
        (namespace, EraseScopeError::NamespaceRequired),
        (aggregate_type, EraseScopeError::AggregateTypeRequired),
        (aggregate_id, EraseScopeError::AggregateIdRequired),
    ];
    match parameters.into_iter().find(|(value, _)| value.is_empty()) {
        Some((_, refusal)) => Err(refusal),
        None => Ok(()),
    }
}

/// Removes the events `erased` accepts, with their keys, and returns how
/// many.
fn remove(state: &mut State, erased: impl Fn(&Event) -> bool) -> u64 {
    let State { events, keys, .. } = state;
    let before = events.len();
    events.retain(|event| {
        let keep = !erased(event);
        if !keep {
            keys.remove(&key_of(&event.metadata));
        }
        keep
    });
    u64::try_from(before - events.len()).unwrap_or(u64::MAX)
}

/// The expiry before which an event may be erased at `now`: the margin
/// before it. Go: `store.ErasableBefore`. A result before the earliest time
/// `OffsetDateTime` holds is that time, and one after the latest is the
/// latest.
fn erasable_before(now: OffsetDateTime) -> OffsetDateTime {
    let instant = now.unix_timestamp_nanos() - EXPIRED_ERASURE_MARGIN.whole_nanoseconds();
    OffsetDateTime::from_unix_timestamp_nanos(instant).unwrap_or(if instant.is_negative() {
        PrimitiveDateTime::MIN.assume_utc()
    } else {
        PrimitiveDateTime::MAX.assume_utc()
    })
}

/// Whether `event`'s expiry is before `before`. Go: `erasable`.
fn erasable(event: &Event, before: OffsetDateTime) -> bool {
    event
        .metadata
        .erasure
        .as_ref()
        .and_then(|erasure| erasure.expires_at)
        .is_some_and(|expires_at| expires_at < before)
}
