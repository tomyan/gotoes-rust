//! The store's logic on a SQL database, shared by the `SQLite` store and the
//! Durable Object store: its statements and row mapping, its append, reads,
//! live reads and erasure, and the open's tables, schema version and
//! counter, over the [`Database`] each store implements (rusqlite in
//! `gotoes-sqlite`, a Durable Object's `SqlStorage` in
//! `gotoes-durableobject`).
//!
//! These files are compiled into both crates: `gotoes-sqlite` declares
//! this module, and `gotoes-durableobject` declares it by `#[path]`
//! (`MAPPING.md`, Area O, "How the SQL is shared"). Every item is
//! crate-private, and the code names the crate's own `Error` and
//! `OpenError` by the variants both crates' types have. Nothing here uses
//! rusqlite or `worker`; the text of the error for a column of the wrong
//! type follows rusqlite's words (`database.rs`), for the `SQLite` store's
//! sake.

/// The columns of the events table the store writes and reads, in the
/// order of a row ([`sql::row`]): one list for the read, the insert and the
/// open's check of the columns. A macro, so that the statements built from
/// it stay constants.
macro_rules! event_columns {
    () => {
        "seq, owner, namespace, aggregate_type, aggregate_id, id, schema_type, \
         created_seconds, created_nanos, created_offset, erasure, expires_seconds, \
         expires_nanos, expires_offset, actor, agent, data"
    };
}

pub(crate) mod append;
pub(crate) mod database;
mod erasure;
#[cfg(test)]
pub(crate) mod fixture_tests;
mod live;
pub(crate) mod open;
mod query;
mod snapshot;
pub(crate) mod sql;
pub(crate) mod store;
mod stream;

pub(crate) use database::{Database, Row, Value};
pub(crate) use erasure::erase_expired_at;
pub(crate) use open::prepare;
pub(crate) use store::{Settings, Store};
pub(crate) use stream::SharedStream;
