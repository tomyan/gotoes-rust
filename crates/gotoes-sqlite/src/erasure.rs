//! The tests of erasure, which is the shared code's (`crate::common`): the
//! memory store's tests, compiled from its files.

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/erasure/aggregate_tests.rs"]
mod aggregate_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/erasure/expired_tests.rs"]
mod expired_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/erasure/tests.rs"]
mod tests;

/// The erasure of expired events at `now` on the store's connection
/// (`crate::common`'s), for the erasure loop and the tests that run it
/// directly.
pub(crate) fn erase_expired_at(
    connection: &mut rusqlite::Connection,
    now: time::OffsetDateTime,
) -> Result<u64, crate::Error> {
    crate::common::erase_expired_at(connection, now)
}
