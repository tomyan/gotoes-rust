//! GoToES for Rust: a prototype event store on `SQLite`, written for spike
//! SQ0 (`docs/research/2026-12-26-sqlite-store.md`). It is not for `main`.
//!
//! The store, [`SqliteStore`], implements the store traits of `gotoes` as
//! the memory store does, with the events in a `SQLite` database: one table
//! of events whose `seq` is the row id, and a one-row counter of the next
//! sequence, updated in the transaction of each append. One lock
//! serialises every statement, as a Durable Object's single thread would,
//! and a commit wakes the store's live streams in memory. Every SQL
//! statement is in one module, `sql`.

mod append;
mod erasure;
mod error;
mod latest_schema;
mod lifecycle;
mod live;
mod query;
mod selection;
mod sql;
mod store;
mod stream;
mod traits;
mod visibility;
mod window;

pub use error::Error;
pub use lifecycle::StartError;
pub use store::SqliteStore;
pub use stream::QueryStream;

#[cfg(test)]
mod filter_contract_tests;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod limit_tests;
