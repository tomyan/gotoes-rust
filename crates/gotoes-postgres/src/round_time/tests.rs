//! Tests of rounding a start by time. Go's `Round` is checked here at the
//! values that decide it; no Go test of `roundFromTime` on its own.

use gotoes::{Seq, Start};
use time::macros::datetime;

use super::round_time_start;

fn rounded(time: time::OffsetDateTime) -> Start {
    round_time_start(Start::Time(time))
}

#[test]
fn given_a_time_then_it_is_rounded_to_the_nearest_microsecond_a_half_up() {
    let cases = [
        (
            datetime!(2026-12-05 09:00:00.000_001_499 UTC),
            datetime!(2026-12-05 09:00:00.000_001 UTC),
        ),
        (
            datetime!(2026-12-05 09:00:00.000_001_500 UTC),
            datetime!(2026-12-05 09:00:00.000_002 UTC),
        ),
        (
            datetime!(2026-12-05 09:00:00.000_001_999 UTC),
            datetime!(2026-12-05 09:00:00.000_002 UTC),
        ),
        (
            datetime!(2026-12-05 09:00:00.000_002 UTC),
            datetime!(2026-12-05 09:00:00.000_002 UTC),
        ),
        (
            datetime!(1969-12-31 23:59:59.999_999_400 UTC),
            datetime!(1969-12-31 23:59:59.999_999 UTC),
        ),
        (
            datetime!(1969-12-31 23:59:59.999_999_500 UTC),
            datetime!(1970-01-01 00:00:00 UTC),
        ),
    ];
    for (time, want) in cases {
        assert_eq!(rounded(time), Start::Time(want), "{time}");
    }
}

#[test]
fn given_another_start_then_it_is_kept() {
    let after = Start::AfterSeq(Seq::try_from(7).expect("a sequence"));
    assert_eq!(round_time_start(after.clone()), after);
    assert_eq!(round_time_start(Start::Now), Start::Now);
}
