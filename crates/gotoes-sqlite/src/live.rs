//! The tests of live streams, which are the shared code's
//! (`crate::common`): the memory store's tests, compiled from its files.

#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/contract_tests.rs"]
mod contract_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/race_tests.rs"]
mod race_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/reported_start_tests.rs"]
mod reported_start_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/start_tests.rs"]
mod start_tests;
#[cfg(test)]
#[path = "../../gotoes-memorystore/src/live/tests.rs"]
mod tests;
