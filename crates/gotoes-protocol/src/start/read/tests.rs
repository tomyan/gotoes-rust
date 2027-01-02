//! Each problem a start line or a start frame's data can have, with the
//! client's text for it (slices Q2 and R1; `MAPPING.md` Area B, slice SQ4).
//! No Go test: Go has no start line or start frame (`GO-FINDINGS.md` 31).
//! The window's checks were the client's `read_window` (slices Q2 and R1),
//! whose unit test checked only the count against `latest_n` and `limit`;
//! the cases here are new in slice SQ4.

use std::num::NonZeroU32;

use gotoes::{Seq, StartWindow, StoreError, StoreErrorKind, WindowEnd};
use time::macros::datetime;

use super::super::{StartAt, StartData, StartExpected, StartLine};

const MAX: &str = "9007199254740991";

fn at_most(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("not zero")
}

fn line_problem(line: &str, expected: StartExpected) -> String {
    StartLine::decode(line.as_bytes(), expected)
        .expect_err("refused")
        .to_string()
}

fn frame_problem(data: Option<&str>, expected: StartExpected) -> String {
    StartData::decode_frame(data, expected)
        .expect_err("refused")
        .to_string()
}

fn window_problem(window: &str, most: u32) -> String {
    let expected = StartExpected::default().with_window(at_most(most));
    let line = line_problem(
        &format!(r#"{{"start":{{"after":0,"window":{window}}}}}"#),
        expected,
    );
    let frame = frame_problem(Some(&format!(r#"{{"window":{window}}}"#)), expected);
    assert_eq!(line, frame, "the line and the frame read a window alike");
    line
}

fn end_text(seq: &str, created: &str) -> String {
    format!(r#"{{"seq":{seq},"created":{created}}}"#)
}

const CREATED: &str = r#""2026-11-29T10:15:30Z""#;

#[test]
fn given_a_line_that_is_not_a_start_line_then_it_is_refused() {
    let none = StartExpected::default();
    for line in ["", "[]", "{}", r#"{"events":[]}"#, "not json"] {
        assert_eq!(
            line_problem(line, none),
            "a first line that is not the start line",
            "{line}"
        );
    }
    for line in [
        r#"{"start":1}"#,
        r#"{"start":[]}"#,
        r#"{"start":"x"}"#,
        r#"{"start":null}"#,
    ] {
        assert_eq!(
            line_problem(line, none),
            "a start line whose start is not an object",
            "{line}"
        );
    }
}

#[test]
fn given_a_start_line_without_a_good_after_then_it_is_refused() {
    let none = StartExpected::default();
    assert_eq!(
        line_problem(r#"{"start":{}}"#, none),
        "a start line without after"
    );
    let not_after = format!("a start line whose after is not null or an integer from 0 to {MAX}");
    for after in [
        "-1",
        "-0",
        "1.0",
        "1e3",
        "\"4\"",
        "true",
        "9007199254740992",
        "18446744073709551616",
    ] {
        let line = format!(r#"{{"start":{{"after":{after}}}}}"#);
        assert_eq!(line_problem(&line, none), not_after, "{after}");
    }
}

#[test]
fn given_a_good_after_then_it_is_read_and_a_field_twice_is_its_last_value() {
    let read = |line: &str| {
        StartLine::decode(line.as_bytes(), StartExpected::default())
            .expect("read")
            .after
    };
    assert_eq!(read(r#"{"start":{"after":0}}"#), StartAt::Beginning);
    assert_eq!(
        read(r#"{"start":{"after":null,"extra":1}}"#),
        StartAt::NoSequence
    );
    let max = Seq::try_from(9_007_199_254_740_991).expect("a sequence");
    assert_eq!(
        read(&format!(r#"{{"start":{{"after":{MAX}}}}}"#)),
        StartAt::After(max)
    );
    let twice = read(r#"{"start":{"after":"x","after":5},"start":{"after":7}}"#);
    assert_eq!(twice, StartAt::After(Seq::try_from(7).expect("a sequence")));
}

#[test]
fn given_a_field_not_asked_for_then_it_is_neither_read_nor_checked() {
    let line = br#"{"start":{"after":3,"window":"bad","from_time":7}}"#;
    let read = StartLine::decode(line, StartExpected::default()).expect("read");
    assert_eq!(read.data, StartData::default());
    let frame = StartData::decode_frame(
        Some(r#"{"window":1,"from_time":2}"#),
        StartExpected::default(),
    );
    assert_eq!(frame.expect("read"), StartData::default());
    assert_eq!(
        StartData::decode_frame(None, StartExpected::default()).expect("read"),
        StartData::default()
    );
}

#[test]
fn given_a_query_from_a_time_then_the_from_time_is_required_and_read() {
    let time = StartExpected::default().with_from_time();
    let text = "the first start of a query from a time without a from_time that is a time";
    for from_time in [
        "",
        r#","from_time":null"#,
        r#","from_time":7"#,
        r#","from_time":"2026-01-01""#,
    ] {
        let line = format!(r#"{{"start":{{"after":null{from_time}}}}}"#);
        assert_eq!(line_problem(&line, time), text, "{from_time}");
        let frame = format!(r#"{{"x":0{from_time}}}"#);
        assert_eq!(frame_problem(Some(&frame), time), text, "{from_time}");
    }
    assert_eq!(frame_problem(None, time), text);
    let escaped = r#"{"from_time":"2026-01-01T00:00:00\u002B01:00"}"#;
    let read = StartData::decode_frame(Some(escaped), time).expect("read");
    assert_eq!(read.from_time, Some(datetime!(2026-01-01 00:00 +01:00)));
}

#[test]
fn given_frame_data_that_is_not_an_object_then_it_is_refused_before_its_fields() {
    let both = StartExpected::default()
        .with_from_time()
        .with_window(at_most(1));
    for data in ["", "[]", "1", "null", "nope"] {
        assert_eq!(
            frame_problem(Some(data), both),
            "a start frame whose data is not a JSON object",
            "{data}"
        );
    }
}

#[test]
fn given_both_asked_for_then_the_line_checks_the_window_first_and_the_frame_the_time() {
    let both = StartExpected::default()
        .with_from_time()
        .with_window(at_most(1));
    assert_eq!(
        line_problem(r#"{"start":{"after":null}}"#, both),
        "the start line of a latest_n query without a window"
    );
    assert_eq!(
        frame_problem(Some("{}"), both),
        "the first start of a query from a time without a from_time that is a time"
    );
    let window = StartExpected::default().with_window(at_most(1));
    assert_eq!(
        frame_problem(Some("{}"), window),
        "the first start frame of a latest_n stream without a window"
    );
    assert_eq!(
        frame_problem(None, window),
        "the first start frame of a latest_n stream without a window"
    );
    assert_eq!(
        line_problem(r#"{"start":{"after":0,"window":null}}"#, window),
        "the start line of a latest_n query without a window"
    );
}

const COUNT: &str = "a window whose count is not an integer from 0 to 2^32 - 1";

// New (slice SQ4): the checks of the client's `read_window` (slices Q2 and R1).
#[test]
fn given_a_window_without_a_good_count_then_each_problem_is_named() {
    let cases = [
        ("[]", "a window that is not a JSON object"),
        ("{}", COUNT),
        (r#"{"count":-1}"#, COUNT),
        (r#"{"count":1.0}"#, COUNT),
        (r#"{"count":1e0}"#, COUNT),
        (r#"{"count":-0}"#, COUNT),
        (r#"{"count":"1"}"#, COUNT),
        (r#"{"count":4294967296}"#, COUNT),
        (
            r#"{"count":3}"#,
            "a window of 3 events, above the 2 the query asks for",
        ),
    ];
    for (window, text) in cases {
        assert_eq!(window_problem(window, 2), text, "{window}");
    }
}

// New (slice SQ4): the checks of the client's `read_window` (slices Q2 and R1).
#[test]
fn given_a_window_without_good_ends_then_each_problem_is_named() {
    let good = end_text("3", CREATED);
    let cases = [
        (
            r#""count":0,"first":G"#,
            "a window of 0 events with a first or a last",
        ),
        (
            r#""count":0,"last":G"#,
            "a window of 0 events with a first or a last",
        ),
        (
            r#""count":1,"first":G"#,
            "a window of events without a first and a last",
        ),
        (
            r#""count":1,"last":G"#,
            "a window of events without a first and a last",
        ),
        (
            r#""count":1,"first":1,"last":G"#,
            "a window whose first is not an object",
        ),
        (
            r#""count":1,"first":G,"last":[]"#,
            "a window whose last is not an object",
        ),
    ];
    for (fields, text) in cases {
        let window = format!("{{{}}}", fields.replace('G', &good));
        assert_eq!(window_problem(&window, 2), text, "{window}");
    }
}

// New (slice SQ4): the checks of the client's `read_window` (slices Q2 and R1).
#[test]
fn given_a_window_end_that_is_not_one_then_each_problem_is_named() {
    let good = end_text("3", CREATED);
    let seq_text = format!("a window whose first.seq is not an integer from 1 to {MAX}");
    for seq in [
        "0",
        "-1",
        "-0",
        "3.0",
        "3e0",
        "9007199254740992",
        "null",
        "\"3\"",
    ] {
        let window = format!(
            r#"{{"count":1,"first":{},"last":{good}}}"#,
            end_text(seq, CREATED)
        );
        assert_eq!(window_problem(&window, 2), seq_text, "{seq}");
    }
    for created in ["null", "1", r#""2026-11-29""#, r#""not a time""#] {
        let window = format!(
            r#"{{"count":1,"first":{good},"last":{}}}"#,
            end_text("3", created)
        );
        assert_eq!(
            window_problem(&window, 2),
            "a window whose last.created is not an RFC 3339 time",
            "{created}"
        );
    }
}

// New (slice SQ4): the checks of the client's `read_window` (slices Q2 and R1).
#[test]
fn given_window_ends_that_cannot_hold_the_count_then_they_are_refused() {
    let at = |seq: &str| end_text(seq, CREATED);
    let later = end_text("3", r#""2026-11-29T10:15:31Z""#);
    let cases = [
        (
            format!(r#"{{"count":2,"first":{},"last":{}}}"#, at("5"), at("4")),
            "a window whose first sequence 5 is above its last, 4",
        ),
        (
            format!(r#"{{"count":3,"first":{},"last":{}}}"#, at("4"), at("5")),
            "a window of 3 events from sequence 4 to 5",
        ),
        (
            format!(r#"{{"count":3,"first":{},"last":{}}}"#, at("1"), at("2")),
            "a window of 3 events from sequence 1 to 2",
        ),
        (
            format!(r#"{{"count":1,"first":{},"last":{}}}"#, at("3"), at("4")),
            "a window of 1 event whose first is not its last",
        ),
        (
            format!(r#"{{"count":1,"first":{},"last":{later}}}"#, at("3")),
            "a window of 1 event whose first is not its last",
        ),
    ];
    for (window, text) in cases {
        assert_eq!(window_problem(&window, 3), text, "{window}");
    }
}

// New (slice SQ4): the checks of the client's `read_window` (slices Q2 and R1).
#[test]
fn given_a_good_window_then_it_is_read_with_its_ends() {
    let expected = StartExpected::default().with_window(at_most(2));
    let read = |window: &str| {
        StartData::decode_frame(Some(&format!(r#"{{"window":{window}}}"#)), expected)
            .expect("read")
            .window
    };
    let empty = read(r#"{"count":0,"first":null}"#);
    assert_eq!(empty, Some(StartWindow::Empty));
    let created = datetime!(2026-11-29 10:15:30 UTC);
    let end = |seq: i64| WindowEnd {
        seq: Seq::try_from(seq).expect("a sequence"),
        created,
    };
    let (four, five) = (end_text("4", CREATED), end_text("5", CREATED));
    for (count, last_text, last) in [(2, &five, end(5)), (1, &four, end(4))] {
        let window = format!(r#"{{"count":{count},"first":{four},"last":{last_text}}}"#);
        let events = StartWindow::Events {
            count: at_most(count),
            first: end(4),
            last,
        };
        assert_eq!(read(&window), Some(events), "{window}");
    }
}

// New (slice SQ4, mutation gate): the room between the ends is their
// difference and one, whatever the sequences.
#[test]
fn given_ends_far_from_sequence_1_with_room_for_the_count_then_the_window_is_read() {
    let expected = StartExpected::default().with_window(at_most(3));
    let (ten, twelve) = (end_text("10", CREATED), end_text("12", CREATED));
    let data = format!(r#"{{"window":{{"count":3,"first":{ten},"last":{twelve}}}}}"#);
    let read = StartData::decode_frame(Some(&data), expected).expect("read");
    assert_eq!(read.window.map(|window| window.count()), Some(3));
}

#[test]
fn given_a_refusal_then_its_kind_is_other_and_it_has_no_source() {
    let refused = StartLine::decode(b"{}", StartExpected::default()).expect_err("refused");
    assert_eq!(refused.kind(), StoreErrorKind::Other);
    assert!(std::error::Error::source(&refused).is_none());
    let held = crate::Error::from(refused.clone());
    assert_eq!(held.to_string(), refused.to_string());
}
