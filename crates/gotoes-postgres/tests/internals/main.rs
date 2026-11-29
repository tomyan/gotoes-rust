//! Tests of the crate's items that are not public yet: the default
//! handler's log record, the retry delay and the record of a problem.
//!
//! Nothing in the library calls those items until the store is added, so
//! `lib.rs` declares their modules with `#[expect(dead_code)]`. Unit tests
//! inside the library would use them in its test build and not in its
//! ordinary build, and the expectation would then fail one of the two. So
//! this test crate compiles the same two source files as modules of its
//! own and tests them here. When the store uses a module, its expectation
//! stops holding, the gate says so, and its tests can move beside it.

use gotoes_postgres::{ReaderError, ReaderErrorCause, ReaderStep};

#[path = "../../src/reader_error_log.rs"]
mod reader_error_log;
#[path = "../../src/reader_failure.rs"]
mod reader_failure;

// The test modules. `#[cfg(test)]` is what tells the lints that their
// helpers are test code and may panic; the two library modules above are
// declared without it and are linted as library code.
#[cfg(test)]
mod failure;
#[cfg(test)]
mod failure_table;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod log;
#[cfg(test)]
mod log_table;
#[cfg(test)]
mod steps;
