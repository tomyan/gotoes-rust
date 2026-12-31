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
//! `OpenError` by the variants both crates' types have. Nothing here names
//! rusqlite or `worker`.

pub(crate) mod append;
pub(crate) mod database;
mod erasure;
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
