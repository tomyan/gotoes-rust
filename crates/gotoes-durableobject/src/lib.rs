//! GoToES for Rust: an event store in a Cloudflare Durable Object's `SQLite`
//! storage, for an application's own Durable Object (founder decision
//! 101). This first part is the store's clock on Workers, [`WorkersClock`],
//! whose sleep waits on JavaScript's `setTimeout`.
//!
//! The crate is built for wasm32-unknown-unknown. It also builds natively,
//! for the workspace's checks, but no Durable Object exists there.

mod clock;

pub use clock::{WorkersClock, WorkersSleep};
