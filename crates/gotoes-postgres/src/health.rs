//! A store's health: its inputs, the evaluation that turns them into a
//! `Health`, and the tracker that holds the `Health` last published. Go:
//! `health.go`, `health_inputs.go`, `health_evaluate.go`,
//! `health_details.go`, `health_reader_conditions.go` and
//! `health_callback.go` at commit d9c89c7.

mod conditions;
pub(crate) mod details;
pub(crate) mod endpoint;
pub(crate) mod evaluate;
pub(crate) mod inputs;
mod tracker;

pub(crate) use tracker::{HealthTracker, Started};

#[cfg(test)]
mod tests;
