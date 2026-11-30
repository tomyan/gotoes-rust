//! Resume options, from Go's `sse/handler_resume_test.go`,
//! `sse/handler_stream_test.go` and `sse/handler_authorisation_test.go`.
//! The Go tests read the options the handler gave the store; these read
//! what `stream_options` returns, which is what the handler will pass on.

use std::time::Duration;

use gotoes::QueryOptions;
use time::OffsetDateTime;

use super::{RequestRefusal, resume_after, stream_options};

fn options() -> QueryOptions {
    QueryOptions::default()
}

/// Go's `initialSelectorCases(1000)`: the configured first-connection
/// rewinds a `Last-Event-ID` must replace.
fn initial_selector_cases() -> Vec<(&'static str, QueryOptions)> {
    let an_hour = Duration::from_hours(1);
    let since = QueryOptions {
        since_sequence: Some(0),
        ..options()
    };
    let now = QueryOptions {
        from_now: true,
        ..options()
    };
    let time = QueryOptions {
        from_time: Some(OffsetDateTime::UNIX_EPOCH + an_hour),
        ..options()
    };
    let interval = QueryOptions {
        from_interval: Some(an_hour),
        ..options()
    };
    let schema = QueryOptions {
        from_latest_schema_type: Some("test_event_v1".to_owned()),
        ..options()
    };
    let latest = QueryOptions {
        latest_n: Some(2),
        ..options()
    };
    let bounded = QueryOptions {
        from_now: true,
        to_sequence: Some(1000),
        ..options()
    };
    vec![
        ("SinceSequence", since),
        ("FromNow", now),
        ("FromTime", time),
        ("FromInterval", interval),
        ("FromLatestSchemaType", schema),
        ("LatestN", latest),
        ("FromNow with a ToSequence upper bound", bounded),
    ]
}

/// Go's `assertResumeOptions`: the query starts from the cursor alone and
/// keeps the configured upper bound.
fn assert_resume_options(name: &str, got: &QueryOptions, cursor: i64, upper_bound: Option<i64>) {
    assert_eq!(got.since_sequence, Some(cursor), "{name}");
    let initial = (
        got.from_now,
        got.from_time,
        got.from_interval,
        got.from_latest_schema_type.as_deref(),
        got.latest_n,
    );
    assert_eq!(
        initial,
        (false, None, None, None, None),
        "{name}: resume kept an initial selector"
    );
    assert!(got.stream, "{name}: stream must be set");
    assert_eq!(got.to_sequence, upper_bound, "{name}");
}

// Go: TestHandler_GivenAnyInitialStartSelector_WhenSubscriberReconnectsWithLastEventID_ThenStreamResumesStrictlyAfterIt
// (the options of the query. Owed by the handler slice: that the first
// frame of the resumed stream is the next granted event, and that exactly
// one query is made. Go resumes after a sequence the store gave; "5"
// stands for it.)
#[test]
fn given_any_initial_start_selector_when_resumed_then_the_cursor_is_the_only_start() {
    for (name, configured) in initial_selector_cases() {
        let got = stream_options(&configured, Some("5")).expect("a sequence is accepted");
        assert_resume_options(name, &got, 5, configured.to_sequence);
    }
}

// Go: TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence
// (the options of the two queries. Owed by the handler slice: the frames
// each connection delivers, and that two queries are made.)
#[test]
fn given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor() {
    let configured = QueryOptions {
        since_sequence: Some(1),
        ..options()
    };
    let first = stream_options(&configured, None).expect("no header is accepted");
    let second = stream_options(&configured, Some("2")).expect("a sequence is accepted");
    assert_eq!(first.since_sequence, Some(1));
    assert_eq!(second.since_sequence, Some(2));
    assert!(first.stream && second.stream);
}

// Go: TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery
// (the status; that no query is made comes with the handler).
#[test]
fn given_an_invalid_last_event_id_then_the_request_is_refused_with_400() {
    for last_event_id in ["not-a-sequence", "-1"] {
        let refusal = stream_options(&options(), Some(last_event_id))
            .expect_err("an invalid Last-Event-ID is refused");
        assert_eq!(refusal.status, 400, "{last_event_id}");
        assert_eq!(refusal.message, "invalid Last-Event-ID", "{last_event_id}");
    }
}

#[test]
fn given_no_header_then_every_configured_option_is_kept_and_only_stream_is_set() {
    for (name, configured) in initial_selector_cases() {
        let want = QueryOptions {
            stream: true,
            ..configured.clone()
        };
        assert_eq!(
            stream_options(&configured, None),
            Ok(want.clone()),
            "{name}"
        );
        assert_eq!(stream_options(&configured, Some("")), Ok(want), "{name}");
        assert!(!configured.stream, "{name}: the configured options changed");
    }
}

#[test]
fn given_a_resume_then_the_options_that_are_not_start_selectors_are_kept() {
    let configured = QueryOptions {
        from_now: true,
        to_sequence: Some(9),
        from_primary: true,
        at_least_sequence: Some(7),
        ..options()
    };
    let want = QueryOptions {
        since_sequence: Some(12),
        stream: true,
        to_sequence: Some(9),
        from_primary: true,
        at_least_sequence: Some(7),
        ..options()
    };
    assert_eq!(stream_options(&configured, Some("12")), Ok(want));
}

/// The sequence `stream_options` resumes after for a header value.
fn since(text: &str) -> Result<Option<i64>, RequestRefusal> {
    stream_options(&options(), Some(text)).map(|options| options.since_sequence)
}

#[test]
fn given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted() {
    let accepted = [
        ("0", 0),
        ("-0", 0),
        ("+7", 7),
        ("07", 7),
        ("9223372036854775807", i64::MAX),
        ("0000000000000000000000000000000000000007", 7),
    ];
    for (text, sequence) in accepted {
        assert_eq!(since(text), Ok(Some(sequence)), "{text:?}");
    }
}

#[test]
fn given_text_that_is_not_a_sequence_then_it_is_refused() {
    let refused = [
        "9223372036854775808",
        "-9223372036854775808",
        " 7",
        "7 ",
        "7.0",
        "1e3",
        "0x7",
        " ",
        "\t",
        "\n",
        "\0",
    ];
    for text in refused {
        assert!(since(text).is_err(), "{text:?} must be refused");
    }
}

/// The decimal digits of 2^power + 7, built by doubling a decimal string, so
/// that no integer type limits the size.
fn power_of_two_plus_seven(power: u32) -> String {
    // Least significant digit first.
    let mut digits = vec![1_u8];
    for _ in 0..power {
        let mut carry = 0;
        for digit in &mut digits {
            let doubled = *digit * 2 + carry;
            *digit = doubled % 10;
            carry = doubled / 10;
        }
        if carry > 0 {
            digits.push(carry);
        }
    }
    let mut carry = 7;
    for digit in &mut digits {
        let sum = *digit + carry;
        *digit = sum % 10;
        carry = sum / 10;
    }
    if carry > 0 {
        digits.push(carry);
    }
    digits
        .iter()
        .rev()
        .map(|digit| char::from(b'0' + digit))
        .collect()
}

#[test]
fn given_the_decimal_doubling_then_it_writes_powers_of_two_plus_seven() {
    assert_eq!(power_of_two_plus_seven(0), "8");
    assert_eq!(power_of_two_plus_seven(10), "1031");
    assert_eq!(power_of_two_plus_seven(63), "9223372036854775815");
    assert_eq!(
        power_of_two_plus_seven(128),
        "340282366920938463463374607431768211463"
    );
}

#[test]
fn given_a_number_past_the_largest_sequence_at_any_size_then_it_is_refused() {
    // Go's strconv.ParseInt refuses every value outside int64 with a range
    // error. A parser that wraps would read 2^64 + 7, or 2^128 + 7 with a
    // wider accumulator, as 7. Each power of two from 2^63 to 2^300 is
    // tried, plus 7, in each written form: wider than any integer type.
    for power in 63..=300 {
        let past = power_of_two_plus_seven(power);
        for text in [
            past.clone(),
            format!("-{past}"),
            format!("+{past}"),
            format!("000{past}"),
        ] {
            assert!(since(&text).is_err(), "{text:?} must be refused");
        }
    }
    for digits in [41, 60, 100] {
        let text = format!("1{}", "0".repeat(digits - 1));
        assert!(since(&text).is_err(), "{digits} digits must be refused");
    }
}

#[test]
fn given_resume_after_then_it_sets_the_sequence_it_is_given_and_does_not_set_stream() {
    let configured = QueryOptions {
        since_sequence: Some(3),
        from_interval: Some(Duration::from_mins(1)),
        from_time: Some(OffsetDateTime::UNIX_EPOCH),
        from_now: true,
        from_latest_schema_type: Some("quote_received".to_owned()),
        latest_n: Some(2),
        to_sequence: Some(9),
        ..options()
    };
    for sequence in [0, 12, -5, i64::MAX, i64::MIN] {
        let want = QueryOptions {
            since_sequence: Some(sequence),
            to_sequence: Some(9),
            ..options()
        };
        assert_eq!(resume_after(configured.clone(), sequence), want);
    }
    let live = QueryOptions {
        stream: true,
        ..options()
    };
    assert!(resume_after(live, 1).stream);
}

#[test]
fn given_a_refusal_then_it_is_an_error_whose_text_is_the_message() {
    let refusal = RequestRefusal {
        status: 400,
        message: "invalid Last-Event-ID".to_owned(),
    };
    assert_eq!(
        stream_options(&options(), Some("abc")),
        Err(refusal.clone())
    );
    let as_standard: &dyn std::error::Error = &refusal;
    assert_eq!(as_standard.to_string(), "invalid Last-Event-ID");
    assert!(as_standard.source().is_none());
}
