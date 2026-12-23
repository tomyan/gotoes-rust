//! Go's contract suites (`internal/testutil`), generic over the store
//! traits. Each suite is an `async fn` that runs every case of its contract
//! on new stores from a [`StoreFactory`](crate::StoreFactory).

mod all_stores;
mod appends;
mod behind;
#[cfg(test)]
mod fault_tests;
#[cfg(test)]
mod faulty_store_tests;
#[cfg(test)]
mod faulty_stream_tests;
#[cfg(test)]
mod faulty_tests;
mod latest_schema;
mod lifecycle;
mod lifecycle_close;
mod limit;
mod ordering;
mod query_start;
mod resolved_start;
mod seq_ref;
mod seq_ref_random;
#[cfg(test)]
mod seq_ref_random_tests;
mod start_position;
mod start_race;
mod start_time;
mod support;
#[cfg(test)]
mod support_tests;
mod window;

pub use all_stores::assert_all_stores;
pub use appends::{assert_reserved_keys, assert_snapshot_append, assert_time_erasure};
pub use behind::{BEHIND_CONSUMER_BOUND_BYTES, assert_behind_consumer};
pub use latest_schema::assert_latest_schema_type;
pub use lifecycle::assert_store_lifecycle;
pub use ordering::assert_stream_ordering;
pub use query_start::assert_query_start;
pub use seq_ref::assert_seq_ref_encoding;
pub use start_position::assert_start_position;
