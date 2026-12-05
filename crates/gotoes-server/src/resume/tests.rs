//! Resume options, from Go's `sse/handler_resume_test.go`,
//! `sse/handler_stream_test.go` and `sse/handler_authorisation_test.go`.
//! The Go tests read the options the handler gave the store; these read
//! what `stream_options` returns, which is what the handler will pass on.

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{Delivery, HistoricalRead, ParseSeqError, QueryOptions, Seq, Start};
use time::OffsetDateTime;

use http::HeaderValue;

use crate::StreamRequestError;

/// `super::stream_options` with the header value `text`, which the test
/// knows `HeaderValue` can hold.
fn stream_options(
    configured: &QueryOptions,
    text: Option<&str>,
) -> Result<QueryOptions, StreamRequestError> {
    let value = text.map(|text| HeaderValue::from_str(text).expect("a header value"));
    super::stream_options(configured, value.as_ref())
}

fn options() -> QueryOptions {
    QueryOptions::default()
}

/// The sequence `value`, which the test knows is 1 or more.
fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a test's sequence is 1 or more")
}

/// Go's `initialSelectorCases(1000)`: the configured first-connection
/// rewinds a `Last-Event-ID` must replace. Go's `SinceSequence: 0` is
/// `Start::Beginning` (slice I1).
fn initial_selector_cases() -> Vec<(&'static str, QueryOptions)> {
    let an_hour = Duration::from_hours(1);
    let start = |start: Start| options().with_start(start);
    let latest = NonZeroU32::new(2).expect("2 is not zero");
    vec![
        ("SinceSequence", start(Start::Beginning)),
        ("FromNow", start(Start::Now)),
        (
            "FromTime",
            start(Start::Time(OffsetDateTime::UNIX_EPOCH + an_hour)),
        ),
        ("FromInterval", start(Start::Interval(an_hour))),
        (
            "FromLatestSchemaType",
            start(Start::LatestOfSchemaType("test_event_v1".to_owned())),
        ),
        ("LatestN", start(Start::LatestN(latest))),
        (
            "FromNow with a ToSequence upper bound",
            start(Start::Now).with_to_seq(seq(1000)),
        ),
    ]
}

/// Go's `assertResumeOptions`: the query starts from the cursor alone and
/// keeps the configured upper bound.
fn assert_resume_options(name: &str, got: &QueryOptions, cursor: i64, upper_bound: Option<Seq>) {
    assert_eq!(got.start, Start::AfterSeq(seq(cursor)), "{name}");
    assert_eq!(
        got.delivery,
        Delivery::Live,
        "{name}: the query must be live"
    );
    assert_eq!(got.to_seq, upper_bound, "{name}");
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
        assert_resume_options(name, &got, 5, configured.to_seq);
    }
}

// Go: TestHandler_GivenInitialRewindAndLastEventID_WhenSubscriberReconnects_ThenLastEventIDTakesPrecedence
// (the options of the two queries. Owed by the handler slice: the frames
// each connection delivers, and that two queries are made.)
#[test]
fn given_an_initial_rewind_then_the_first_connection_uses_it_and_a_reconnect_uses_the_cursor() {
    let configured = options().with_start(Start::AfterSeq(seq(1)));
    let first = stream_options(&configured, None).expect("no header is accepted");
    let second = stream_options(&configured, Some("2")).expect("a sequence is accepted");
    assert_eq!(first.start, Start::AfterSeq(seq(1)));
    assert_eq!(second.start, Start::AfterSeq(seq(2)));
    assert_eq!(
        (first.delivery, second.delivery),
        (Delivery::Live, Delivery::Live)
    );
}

// Go: TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery
// (the status; that no query is made comes with the handler).
#[test]
fn given_an_invalid_last_event_id_then_the_request_is_refused_with_400() {
    for last_event_id in ["not-a-sequence", "-1"] {
        let refusal = stream_options(&options(), Some(last_event_id))
            .expect_err("an invalid Last-Event-ID is refused");
        assert!(
            matches!(refusal, StreamRequestError::InvalidLastEventId(_)),
            "{last_event_id}"
        );
        assert_eq!(refusal.status().as_u16(), 400, "{last_event_id}");
        assert_eq!(
            refusal.to_string(),
            "invalid Last-Event-ID",
            "{last_event_id}"
        );
    }
}

#[test]
fn given_no_header_then_every_configured_option_is_kept_and_only_the_delivery_is_live() {
    for (name, configured) in initial_selector_cases() {
        let want = configured.clone().with_delivery(Delivery::Live);
        assert_eq!(
            stream_options(&configured, None),
            Ok(want.clone()),
            "{name}"
        );
        assert_eq!(stream_options(&configured, Some("")), Ok(want), "{name}");
        assert_eq!(
            configured.delivery,
            Delivery::default(),
            "{name}: the configured options changed"
        );
    }
}

// Decision 26: Go keeps FromPrimary and AtLeastSequence beside Stream,
// and its stores refuse the query (`internal/store/query_options.go:38-43`,
// FromPrimary first); Rust refuses the request before streaming.
#[test]
fn given_a_configured_historical_read_then_the_request_is_refused_with_go_s_store_text() {
    let primary = HistoricalRead::default().with_from_primary(true);
    let at_least = HistoricalRead::default().with_at_least(seq(7));
    let both = primary.with_at_least(seq(7));
    let from_primary = "QueryOptions.FromPrimary applies to historical queries only; a live query (Stream) is served by the store's shared reader";
    let at_least_text = "QueryOptions.AtLeastSequence applies to historical queries only; a live query (Stream) with it is refused";
    for (read, want, text) in [
        (
            primary,
            StreamRequestError::FromPrimaryOnLiveQuery,
            from_primary,
        ),
        (
            both,
            StreamRequestError::FromPrimaryOnLiveQuery,
            from_primary,
        ),
        (
            at_least,
            StreamRequestError::AtLeastSequenceOnLiveQuery,
            at_least_text,
        ),
    ] {
        for (name, configured) in initial_selector_cases() {
            let configured = configured.with_delivery(Delivery::Historical(read));
            for last_event_id in [None, Some(""), Some("0"), Some("12")] {
                let refusal = stream_options(&configured, last_event_id)
                    .expect_err("a historical read is refused on a live query");
                assert_eq!(refusal, want, "{name} with {last_event_id:?}");
                assert_eq!(refusal.to_string(), text, "{name}");
                assert_eq!(refusal.status().as_u16(), 500, "{name}");
            }
        }
    }
}

// Go reads the header before the store sees the query, so an invalid
// header is refused with 400 whatever the configured read.
#[test]
fn given_a_historical_read_and_an_invalid_last_event_id_then_the_header_is_refused_first() {
    let read = HistoricalRead::default()
        .with_from_primary(true)
        .with_at_least(seq(7));
    let configured = options().with_delivery(Delivery::Historical(read));
    for last_event_id in ["abc", "-1", "7.0"] {
        let refusal = stream_options(&configured, Some(last_event_id))
            .expect_err("an invalid Last-Event-ID is refused");
        assert!(
            matches!(refusal, StreamRequestError::InvalidLastEventId(_)),
            "{last_event_id}"
        );
    }
}

// The default historical read sets neither option, so it becomes live.
#[test]
fn given_a_resume_then_the_start_changes_the_bound_is_kept_and_the_delivery_is_live() {
    let configured = options()
        .with_start(Start::Now)
        .with_delivery(Delivery::Historical(HistoricalRead::default()))
        .with_to_seq(seq(9));
    let want = options()
        .with_start(Start::AfterSeq(seq(12)))
        .with_delivery(Delivery::Live)
        .with_to_seq(seq(9));
    assert_eq!(stream_options(&configured, Some("12")), Ok(want));
    let live = options().with_delivery(Delivery::Live).with_to_seq(seq(9));
    let want = live.clone().with_start(Start::AfterSeq(seq(1)));
    assert_eq!(stream_options(&live, Some("1")), Ok(want));
}

/// The sequence `stream_options` resumes after for a header value: 0 for
/// a resume from the beginning, which is Go's `SinceSequence: 0`.
fn since(text: &str) -> Result<Option<i64>, StreamRequestError> {
    stream_options(&options(), Some(text)).map(|options| match options.start {
        Start::AfterSeq(after) => Some(after.get()),
        Start::Beginning => Some(0),
        _ => None,
    })
}

#[test]
fn given_the_edges_of_a_sequence_then_zero_and_the_largest_are_accepted() {
    let accepted = [
        ("0", 0),
        ("-0", 0),
        ("+0", 0),
        ("000", 0),
        ("1", 1),
        ("+1", 1),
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
        "\t7",
        "  ",
    ];
    for text in refused {
        assert!(since(text).is_err(), "{text:?} must be refused");
    }
}

// Go's ParseInt refuses each byte that is not an ASCII digit or sign,
// with the same 400; a value `to_str` refuses is not text.
#[test]
fn given_a_value_that_is_not_visible_ascii_then_it_is_refused_as_not_text() {
    let values: [&[u8]; 5] = [
        b"\xff",
        b"7\x80",
        "\u{667}".as_bytes(),
        "\u{ff17}".as_bytes(),
        b"\x7f7",
    ];
    for bytes in values.into_iter().take(4) {
        let value = HeaderValue::from_bytes(bytes).expect("a header value");
        let refusal = super::stream_options(&options(), Some(&value))
            .expect_err("a value that is not text is refused");
        assert_eq!(refusal, StreamRequestError::LastEventIdNotText, "{bytes:?}");
        assert_eq!(refusal.status().as_u16(), 400);
        assert_eq!(refusal.to_string(), "invalid Last-Event-ID");
    }
    assert!(
        HeaderValue::from_bytes(values[4]).is_err(),
        "DEL cannot be sent"
    );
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

// Go: resumeAfter replaces every start selector and keeps ToSequence and
// the options that are not start selectors.
#[test]
fn given_a_resume_then_it_sets_the_start_it_is_given_and_keeps_the_rest() {
    let latest = NonZeroU32::new(2).expect("2 is not zero");
    for configured_start in [Start::AfterSeq(seq(3)), Start::Now, Start::LatestN(latest)] {
        let configured = options().with_start(configured_start).with_to_seq(seq(9));
        for (header, start) in [
            ("12", Start::AfterSeq(seq(12))),
            ("1", Start::AfterSeq(seq(1))),
            ("9223372036854775807", Start::AfterSeq(seq(i64::MAX))),
            ("0", Start::Beginning),
        ] {
            let want = options()
                .with_start(start)
                .with_delivery(Delivery::Live)
                .with_to_seq(seq(9));
            assert_eq!(
                stream_options(&configured, Some(header)),
                Ok(want),
                "{header}"
            );
        }
    }
}

#[test]
fn given_an_invalid_last_event_id_then_the_reason_is_seq_s_and_is_the_source() {
    for (text, below_one) in [("-1", true), ("-9223372036854775808", true), ("abc", false)] {
        let Err(refusal) = stream_options(&options(), Some(text)) else {
            panic!("{text:?} must be refused");
        };
        let reason = text.parse::<Seq>().expect_err("not a sequence");
        assert_eq!(
            refusal,
            StreamRequestError::InvalidLastEventId(reason.clone())
        );
        assert_eq!(
            matches!(reason, ParseSeqError::OutOfRange(_)),
            below_one,
            "{text}"
        );
        let as_standard: &dyn std::error::Error = &refusal;
        let source = as_standard.source().map(ToString::to_string);
        assert_eq!(source, Some(reason.to_string()), "{text}");
    }
}

// TIDY "2026-12-05, slice I3" item 6 (the adversary's survivor m22): a tab
// is text to `HeaderValue::to_str`, so a value holding one is refused by
// the sequence's parser, as `InvalidLastEventId`, with the parser's reason
// as its source, and not as `LastEventIdNotText`.
#[test]
fn given_a_last_event_id_holding_a_tab_then_it_is_refused_as_not_a_sequence_with_a_source() {
    for text in ["\t", "\t7", "7\t8", "7\t"] {
        let refusal = stream_options(&options(), Some(text)).expect_err("a tab is refused");
        let reason = text.parse::<Seq>().expect_err("not a sequence");
        assert_eq!(
            refusal,
            StreamRequestError::InvalidLastEventId(reason.clone()),
            "{text:?}"
        );
        let as_standard: &dyn std::error::Error = &refusal;
        let source = as_standard.source().map(ToString::to_string);
        assert_eq!(source, Some(reason.to_string()), "{text:?}");
    }
}
