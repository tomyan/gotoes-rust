//! What the start of a query's response must carry. New in slice Q2: Go
//! has no window (`GO-FINDINGS.md` 31). The window's own checks moved to
//! `gotoes_protocol`'s start tests in slice SQ4, with the test of
//! section 2's integers, which `gotoes_protocol` now reads.

use std::num::NonZeroU32;

use super::expected;
use crate::stream::resend::Asked;

fn n(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("not zero")
}

#[test]
fn given_a_limit_and_latest_n_then_the_window_is_at_most_the_smaller() {
    let asked = |latest_n: Option<u32>, limit: Option<u32>, at_time: bool| Asked {
        latest_n: latest_n.map(n),
        limit: limit.map(n),
        at_time,
    };
    let cases = [
        (asked(Some(3), None, false), Some(3)),
        (asked(Some(3), Some(3), false), Some(3)),
        (asked(Some(2), Some(5), false), Some(2)),
        (asked(Some(5), Some(2), false), Some(2)),
        (asked(None, Some(2), false), None),
    ];
    for (asked, window) in cases {
        let expected = expected(asked);
        assert_eq!(expected.window, window.map(n), "{asked:?}");
        assert!(!expected.from_time, "{asked:?}");
    }
    assert!(expected(asked(None, None, true)).from_time);
}
