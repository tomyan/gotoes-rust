//! The tests of the append, which is the shared code's
//! (`crate::common`): the memory store's tests, compiled from its files.

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/batch_tests.rs"]
mod batch_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/idempotency_tests.rs"]
mod idempotency_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/random_seq_ref_tests.rs"]
mod random_seq_ref_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/seq_ref_tests.rs"]
mod seq_ref_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/append/tests.rs"]
mod tests;
