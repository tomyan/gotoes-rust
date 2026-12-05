//! How long a live stream's connection may send nothing: three heartbeat
//! intervals, the interval read from `GoToES-Heartbeat-Ms`.

use std::time::Duration;

use super::quiet;

fn stated(value: &str) -> Duration {
    let response = http::Response::builder()
        .header("gotoes-heartbeat-ms", value)
        .body(())
        .expect("a response");
    quiet(&response)
}

#[test]
fn given_each_stated_interval_then_three_of_it_are_waited_bounded_to_15_minutes() {
    let table = [
        ("50", Duration::from_millis(150)),
        ("1", Duration::from_millis(3)),
        ("15000", Duration::from_secs(45)),
        ("300000", Duration::from_mins(15)),
        ("300001", Duration::from_mins(15)),
        ("9007199254740992", Duration::from_mins(15)),
        ("99999999999999999999999", Duration::from_mins(15)),
        ("0", Duration::from_secs(45)),
        ("-50", Duration::from_secs(45)),
        ("+50", Duration::from_secs(45)),
        ("50ms", Duration::from_secs(45)),
        ("", Duration::from_secs(45)),
    ];
    for (value, expected) in table {
        assert_eq!(stated(value), expected, "{value:?}");
    }
    let response = http::Response::builder().body(()).expect("a response");
    assert_eq!(quiet(&response), Duration::from_secs(45));
}
