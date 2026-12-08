//! Erasure: the SQL text of the statements that delete expired events and
//! the events of one aggregate, with their parameters, and the rules about
//! their arguments. Nothing here runs a statement.
//!
//! Ported from Go's `postgresstore/erase_expired.go`,
//! `postgresstore/erase_aggregate.go` and `postgresstore/shared_reader_erasure.go`
//! (the batch size), and from `internal/store/erase.go` and
//! `internal/store/erase_expired.go`, whose rules Go shares with its memory
//! store (`expiry` below; the scope is `gotoes::EraseScope`).
//!
//! Every statement takes the table name as Go does: written into the SQL
//! unquoted. The caller passes a name the table-name check has accepted.

pub(crate) mod aggregate;
pub(crate) mod expired;
pub(crate) mod expiry;

#[cfg(test)]
mod aggregate_tests;
#[cfg(test)]
mod expired_tests;
#[cfg(test)]
mod expiry_tests;
#[cfg(test)]
mod golden_tests;
