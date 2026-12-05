//! The parts of a query's request that are not JSON's: an interval in
//! milliseconds and the percent-encoding of the live route's parameter.

use std::time::Duration;

use super::{percent_encode, whole_milliseconds};

#[test]
fn given_intervals_then_each_is_whole_milliseconds_rounded_up_at_most_i64_max() {
    let table = [
        (Duration::ZERO, 0),
        (Duration::from_nanos(1), 1),
        (Duration::from_millis(1), 1),
        (Duration::from_nanos(1_000_001), 2),
        (Duration::from_secs(90), 90_000),
        (Duration::from_millis(u64::MAX), i64::MAX),
        (Duration::from_millis(i64::MAX as u64), i64::MAX),
        (Duration::from_millis(i64::MAX as u64 - 1), i64::MAX - 1),
        (Duration::MAX, i64::MAX),
    ];
    for (interval, expected) in table {
        assert_eq!(whole_milliseconds(interval), expected, "{interval:?}");
    }
}

#[test]
fn given_bytes_then_only_unreserved_characters_are_written_as_they_are() {
    assert_eq!(percent_encode(b"AZaz09-._~"), "AZaz09-._~");
    assert_eq!(
        percent_encode("{\"q\": \"a&b=c/d?%+\u{e9}\"}".as_bytes()),
        "%7B%22q%22%3A%20%22a%26b%3Dc%2Fd%3F%25%2B%C3%A9%22%7D"
    );
    assert_eq!(percent_encode(b"\x00\x0a\xff"), "%00%0A%FF");
}
