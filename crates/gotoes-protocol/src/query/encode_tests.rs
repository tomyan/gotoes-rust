//! What `encode_query` writes for each field, and what it refuses because
//! the wire form has no value for it.

use std::time::Duration;

use gotoes::{Filter, QueryOptions, QueryOptionsError};
use serde_json::{Value, json};
use time::{PrimitiveDateTime, UtcOffset};

use super::tests::{full_filter, half_past, to_the_nanosecond};
use super::{QueryDecodeError, QueryEncodeError, decode_query, encode_query};

#[test]
fn given_every_field_set_when_encoded_then_each_is_under_the_documents_name() {
    let options = QueryOptions {
        since_sequence: Some(100),
        from_interval: Some(Duration::from_millis(1500)),
        from_time: Some(half_past()),
        from_now: true,
        from_latest_schema_type: Some("quote_received_v1".to_owned()),
        stream: false,
        latest_n: Some(5),
        to_sequence: Some(500),
        from_primary: true,
        at_least_sequence: Some(450),
    };
    let text = encode_query(&[full_filter(), Filter::default()], &options).expect("encodes");
    let expected = json!({
        "filters": [
            {
                "owners": ["team:demo", "team:ops"],
                "namespace": "delivery",
                "schema_types": ["quote_received_v1", "quote_accepted_v1"],
                "aggregate_type": "quote",
                "aggregate_ids": ["quote-1", "quote-2", "quote-3"]
            },
            {}
        ],
        "options": {
            "since_sequence": 100,
            "from_time": "2026-11-29T10:15:30.5Z",
            "from_interval_ms": 1500,
            "from_now": true,
            "from_latest_schema_type": "quote_received_v1",
            "latest_n": 5,
            "to_sequence": 500,
            "from_primary": true,
            "at_least_sequence": 450
        }
    });
    assert_eq!(
        serde_json::from_str::<Value>(&text).expect("JSON"),
        expected
    );
}

#[test]
fn given_nothing_set_when_encoded_then_both_fields_are_written_empty() {
    let text = encode_query(&[], &QueryOptions::default()).expect("encodes");
    assert_eq!(text, r#"{"filters":[],"options":{}}"#);
}

#[test]
fn given_fields_set_to_empty_strings_when_encoded_then_only_namespace_is_left_out() {
    let filter = Filter {
        namespace: String::new(),
        aggregate_type: Some(String::new()),
        ..Filter::default()
    };
    let options = QueryOptions {
        from_latest_schema_type: Some(String::new()),
        ..QueryOptions::default()
    };
    let text = encode_query(&[filter], &options).expect("encodes");
    assert_eq!(
        text,
        r#"{"filters":[{"aggregate_type":""}],"options":{"from_latest_schema_type":""}}"#
    );
}

#[test]
fn given_a_live_query_when_encoded_then_the_text_is_that_of_the_historical_one() {
    let historical = QueryOptions {
        since_sequence: Some(3),
        ..QueryOptions::default()
    };
    let live = QueryOptions {
        stream: true,
        ..historical.clone()
    };
    let text = encode_query(&[full_filter()], &live).expect("encodes");
    assert_eq!(
        text,
        encode_query(&[full_filter()], &historical).expect("encodes")
    );
    assert!(!text.contains("stream"), "{text}");
}

#[test]
fn given_a_from_time_at_another_offset_when_encoded_then_it_is_written_in_utc() {
    let local = half_past().to_offset(UtcOffset::from_hms(5, 30, 0).expect("an offset"));
    let options = QueryOptions {
        from_time: Some(local),
        ..QueryOptions::default()
    };
    let text = encode_query(&[], &options).expect("encodes");
    assert_eq!(
        text,
        r#"{"filters":[],"options":{"from_time":"2026-11-29T10:15:30.5Z"}}"#
    );
    let (_, decoded) = decode_query(text.as_bytes(), false).expect("decodes");
    let from_time = decoded.from_time.expect("set");
    assert_eq!(from_time, local, "the same instant");
    assert_eq!(from_time.offset(), UtcOffset::UTC);
}

#[test]
fn given_a_latest_n_outside_1_to_100_when_encoded_then_it_is_refused() {
    for count in [0, 101, 102, 1000, u32::MAX] {
        let options = QueryOptions {
            latest_n: Some(count),
            ..QueryOptions::default()
        };
        let refusal = encode_query(&[], &options).expect_err("outside the range");
        assert_eq!(refusal, QueryEncodeError::LatestNOutOfRange(count));
        assert_eq!(
            refusal.to_string(),
            format!("latest_n must be from 1 to 100; it is {count}")
        );
    }
    for count in [1, 2, 99, 100] {
        let options = QueryOptions {
            latest_n: Some(count),
            ..QueryOptions::default()
        };
        let text = encode_query(&[], &options).expect("inside the range");
        assert_eq!(
            text,
            format!(r#"{{"filters":[],"options":{{"latest_n":{count}}}}}"#)
        );
    }
}

#[test]
fn given_an_interval_that_is_not_whole_milliseconds_when_encoded_then_it_is_refused() {
    let refused = [
        Duration::from_nanos(1),
        Duration::from_micros(1500),
        Duration::from_nanos(999_999),
        Duration::from_nanos(1_000_001),
        Duration::new(5, 1),
        Duration::new(5, 999_000_001),
        Duration::from_millis(u64::MAX) + Duration::from_millis(1),
        Duration::MAX,
        Duration::from_secs(u64::MAX),
    ];
    for interval in refused {
        let options = QueryOptions {
            from_interval: Some(interval),
            ..QueryOptions::default()
        };
        let refusal = encode_query(&[], &options).expect_err("not whole milliseconds");
        assert_eq!(
            refusal,
            QueryEncodeError::FromIntervalNotWholeMilliseconds(interval)
        );
    }
}

#[test]
fn given_an_interval_of_whole_milliseconds_when_encoded_then_it_is_written_as_their_count() {
    let written = [
        (Duration::ZERO, "0"),
        (Duration::from_millis(1), "1"),
        (Duration::from_millis(2), "2"),
        (Duration::new(5, 999_000_000), "5999"),
        (Duration::from_hours(1), "3600000"),
        (Duration::from_millis(u64::MAX), "18446744073709551615"),
    ];
    for (interval, milliseconds) in written {
        let options = QueryOptions {
            from_interval: Some(interval),
            ..QueryOptions::default()
        };
        let text = encode_query(&[], &options).expect("whole milliseconds");
        assert_eq!(
            text,
            format!(r#"{{"filters":[],"options":{{"from_interval_ms":{milliseconds}}}}}"#)
        );
    }
    assert_eq!(
        QueryEncodeError::FromIntervalNotWholeMilliseconds(Duration::from_micros(1500)).to_string(),
        "from_interval must be a whole number of milliseconds; it is 1.5ms"
    );
}

#[test]
fn given_a_from_time_outside_the_years_of_utc_when_encoded_then_it_is_refused() {
    let hour_west = UtcOffset::from_hms(-1, 0, 0).expect("an offset");
    let after = PrimitiveDateTime::MAX.assume_offset(hour_west);
    let options = QueryOptions {
        from_time: Some(after),
        ..QueryOptions::default()
    };
    let refusal = encode_query(&[], &options).expect_err("year 10000 in UTC");
    assert_eq!(refusal, QueryEncodeError::FromTimeOutsideUtcYears(after));
    assert_eq!(
        refusal.to_string(),
        "from_time must be in the years 0 to 9999 in UTC; it is 9999-12-31 23:59:59.999999999 -01:00:00"
    );
}

#[test]
fn given_several_options_the_wire_cannot_hold_when_encoded_then_the_first_in_order_is_reported() {
    let hour_west = UtcOffset::from_hms(-1, 0, 0).expect("an offset");
    let after = PrimitiveDateTime::MAX.assume_offset(hour_west);
    let interval = Duration::from_nanos(1);
    let all = QueryOptions {
        latest_n: Some(0),
        from_interval: Some(interval),
        from_time: Some(after),
        ..QueryOptions::default()
    };
    assert_eq!(
        encode_query(&[], &all),
        Err(QueryEncodeError::LatestNOutOfRange(0))
    );
    let two = QueryOptions {
        latest_n: None,
        ..all
    };
    assert_eq!(
        encode_query(&[], &two),
        Err(QueryEncodeError::FromIntervalNotWholeMilliseconds(interval))
    );
}

#[test]
fn given_invalid_options_when_encoded_then_they_are_written_for_the_server_to_refuse() {
    let options = QueryOptions {
        since_sequence: Some(3),
        from_now: true,
        ..QueryOptions::default()
    };
    let text = encode_query(&[], &options).expect("encoding does not validate");
    assert_eq!(
        text,
        r#"{"filters":[],"options":{"from_now":true,"since_sequence":3}}"#
    );
    let refusal = decode_query(text.as_bytes(), false).expect_err("two start selectors");
    assert_eq!(
        refusal,
        QueryDecodeError::InvalidQueryOptions(QueryOptionsError::StartSelectorConflict)
    );
}

#[test]
fn given_a_from_time_to_the_nanosecond_when_encoded_then_every_digit_is_written_and_read() {
    let options = QueryOptions {
        from_time: Some(to_the_nanosecond()),
        ..QueryOptions::default()
    };
    let text = encode_query(&[], &options).expect("encodes");
    assert_eq!(
        text,
        r#"{"filters":[],"options":{"from_time":"2026-11-29T10:15:30.123456789Z"}}"#
    );
    let (_, decoded) = decode_query(text.as_bytes(), false).expect("decodes");
    let from_time = decoded.from_time.expect("set");
    assert_eq!(from_time.unix_timestamp_nanos(), 1_795_947_330_123_456_789);
    let written = br#"{"options":{"from_time":"2026-11-29T10:15:30.000000001Z"}}"#;
    let (_, decoded) = decode_query(written, false).expect("decodes");
    let from_time = decoded.from_time.expect("set");
    assert_eq!(from_time.unix_timestamp_nanos(), 1_795_947_330_000_000_001);
}
