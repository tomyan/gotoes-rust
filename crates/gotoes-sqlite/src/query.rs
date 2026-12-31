//! The tests of queries, which are the shared code's (`crate::common`): the
//! memory store's tests, compiled from its files.

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/query/at_least_tests.rs"]
mod at_least_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/query/latest_schema_tests.rs"]
mod latest_schema_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/query/start_tests.rs"]
mod start_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/query/tests.rs"]
mod tests;
