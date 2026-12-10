//! A failed measurement. The harness stops at the first failure and
//! reports it; it never reports a figure from a case that failed.

use std::fmt;

/// Why a measurement failed, in a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BenchError(String);

impl BenchError {
    /// A failure described by `sentence`.
    pub(crate) fn new(sentence: impl Into<String>) -> Self {
        Self(sentence.into())
    }
}

impl fmt::Display for BenchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BenchError {}
