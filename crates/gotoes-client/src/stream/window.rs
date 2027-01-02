//! What the start of a query's response must carry, as a historical
//! response's start line (`PROTOCOL.md` section 6) and a live stream's
//! start frame (section 7) are read by `gotoes_protocol`'s start types
//! (`MAPPING.md`, slices Q2, R1 and SQ4).

use std::num::NonZeroU32;

use gotoes_protocol::StartExpected;

use super::resend::Asked;

#[cfg(test)]
mod tests;

/// What the start of the answer to a request that asked `asked` must
/// carry: a window of at most the smaller of its `latest_n` and its
/// `limit` when it has `latest_n`, and `from_time` when it starts at a
/// time.
pub(super) fn expected(asked: Asked) -> StartExpected {
    let mut expected = StartExpected::default();
    if let Some(latest_n) = asked.latest_n {
        expected = expected.with_window(smaller_of(latest_n, asked.limit));
    }
    if asked.at_time {
        expected = expected.with_from_time();
    }
    expected
}

/// The most events a query of the latest `latest_n` with `limit` gives:
/// the smaller of the two.
pub(super) fn smaller_of(latest_n: NonZeroU32, limit: Option<NonZeroU32>) -> NonZeroU32 {
    limit.map_or(latest_n, |limit| limit.min(latest_n))
}
