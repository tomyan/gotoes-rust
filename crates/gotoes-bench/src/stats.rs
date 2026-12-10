//! The summary of a case's samples: the median, the 90th and 99th
//! percentiles and the maximum, in nanoseconds. The Go harness
//! (`bench/go/stats.go`) computes the same summary the same way.

use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// The summary of one case's samples, in nanoseconds. A sample may be
/// below zero: a live delivery can arrive before its append returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Summary {
    /// How many samples there were.
    pub(crate) count: usize,
    /// The 50th percentile.
    pub(crate) median: i64,
    /// The 90th percentile.
    pub(crate) p90: i64,
    /// The 99th percentile.
    pub(crate) p99: i64,
    /// The largest sample.
    pub(crate) max: i64,
}

impl Summary {
    /// The summary of `samples`, or `None` when there are none.
    ///
    /// Each percentile is by the nearest-rank method: the sample at rank
    /// `ceil(p / 100 * n)` of the `n` samples sorted in ascending order,
    /// counting from 1. Nothing is interpolated, so every figure is a
    /// sample that was measured.
    pub(crate) fn of(samples: &[i64]) -> Option<Self> {
        let mut sorted = samples.to_vec();
        sorted.sort_unstable();
        let max = *sorted.last()?;
        Some(Self {
            count: sorted.len(),
            median: nearest_rank(&sorted, 50),
            p90: nearest_rank(&sorted, 90),
            p99: nearest_rank(&sorted, 99),
            max,
        })
    }
}

/// The sample at rank `ceil(percent / 100 * n)` of the non-empty ascending
/// `sorted`, counting from 1.
fn nearest_rank(sorted: &[i64], percent: usize) -> i64 {
    let rank = (percent * sorted.len()).div_ceil(100);
    sorted[rank.max(1) - 1]
}

/// `duration` in nanoseconds; `i64::MAX` for a duration longer than
/// about 292 years, which no sample here can be.
pub(crate) fn nanos(duration: Duration) -> i64 {
    i64::try_from(duration.as_nanos()).unwrap_or(i64::MAX)
}

/// The time from `from` to `to` in nanoseconds: below zero when `to` is
/// before `from`.
pub(crate) fn signed_nanos(from: Instant, to: Instant) -> i64 {
    match to.checked_duration_since(from) {
        Some(after) => nanos(after),
        None => -nanos(from.duration_since(to)),
    }
}
