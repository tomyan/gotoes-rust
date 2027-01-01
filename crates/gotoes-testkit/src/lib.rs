//! GoToES for Rust: test support for the event stores. This crate is a
//! port of the Go packages `github.com/gotoesdev/gotoes/timeprovider`
//! (its `Mock`) and `internal/testutil` (its contract suites);
//! `MAPPING.md` at the repository root, Area T, lists each Go item and its
//! form here.
//!
//! - [`ManualClock`], a [`gotoes::Clock`] that stands still until a test
//!   moves it.
//! - The contract suites every store passes, generic over
//!   [`gotoes::EventStore`]: a store's tests implement [`StoreFactory`]
//!   (and [`LifecycleFactory`]) for the store and await each suite.
//!   [`assert_all_stores`] runs the tests Go runs on every store
//!   (`RunWithAllStores`).
//! - [`ForwardingStore`], a store for tests that forwards to another and
//!   changes one answer, and [`ScriptedStream`], a stream whose items and
//!   start the test gives.
//! - [`seq`], [`assert_value_type`], [`next_within`] and [`ready_now`],
//!   which the tests of several crates use.
//!
//! Every crate takes this one as a development dependency only. Its
//! failures are panics, which fail the test that called it.
#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test support: a failed check fails the test that runs it by panicking"
)]

mod clock;
mod contract;
mod factory;
mod forwarding;
mod helpers;
mod next_within;
mod scripted;

pub use clock::{ManualClock, ManualSleep};
pub use contract::{
    BEHIND_CONSUMER_BOUND_BYTES, assert_all_stores, assert_behind_consumer,
    assert_latest_schema_type, assert_query_start, assert_reserved_keys, assert_seq_ref_encoding,
    assert_snapshot_append, assert_start_position, assert_store_lifecycle, assert_stream_ordering,
    assert_time_erasure,
};
pub use factory::{Buffer, LifecycleFactory, NowStart, StoreFactory};
pub use forwarding::{Call, ForwardedStream, ForwardingStore, Method};
pub use helpers::{assert_value_type, ready_now, seq};
pub use next_within::{NextWithin, next_within};
pub use scripted::ScriptedStream;
