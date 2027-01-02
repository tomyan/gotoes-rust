//! The start line and the start frame's data as the server writes them,
//! byte for byte, and read back (`MAPPING.md` Area B, slice SQ4). No Go
//! test: Go has no start line or start frame (`GO-FINDINGS.md` 31). The
//! written texts are those the server's route tests assert
//! (`gotoes-server`'s `routes/query_start_tests.rs`,
//! `routes/stream/start_tests.rs` and `routes/start_time_tests.rs`) and, for
//! the window, those of the server's `window_json` tests, which moved here.

use std::num::NonZeroU32;

use gotoes::{Seq, StartWindow, WindowEnd};
use time::macros::datetime;

use super::{StartAt, StartData, StartExpected, StartLine};

fn seq(value: i64) -> Seq {
    Seq::try_from(value).expect("a sequence")
}

fn end(value: i64) -> WindowEnd {
    WindowEnd {
        seq: seq(value),
        created: datetime!(2026-11-29 11:15:30.000000001 +01:00),
    }
}

fn written<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("written")
}

fn two_events() -> StartWindow {
    StartWindow::Events {
        count: NonZeroU32::new(2).expect("not zero"),
        first: end(3),
        last: end(9),
    }
}

const TWO_EVENTS: &str = r#"{"count":2,"first":{"seq":3,"created":"2026-11-29T10:15:30.000000001Z"},"last":{"seq":9,"created":"2026-11-29T10:15:30.000000001Z"}}"#;

// Moved from the server's `window_json` tests (slice Q2).
#[test]
fn given_an_empty_window_then_it_is_its_count_alone() {
    let data = StartData::default().with_window(StartWindow::Empty);
    assert_eq!(written(&data), r#"{"window":{"count":0}}"#);
}

// Moved from the server's `window_json` tests (slice Q2).
#[test]
fn given_a_window_of_events_then_its_ends_are_written_in_utc_in_the_protocols_order() {
    let data = StartData::default().with_window(two_events());
    assert_eq!(written(&data), format!(r#"{{"window":{TWO_EVENTS}}}"#));
}

#[test]
fn given_each_start_then_after_is_written_as_section_6_writes_it() {
    let cases = [
        (StartAt::Beginning, r#"{"start":{"after":0}}"#),
        (StartAt::After(seq(41)), r#"{"start":{"after":41}}"#),
        (StartAt::NoSequence, r#"{"start":{"after":null}}"#),
    ];
    for (after, text) in cases {
        assert_eq!(written(&StartLine::new(after, StartData::default())), text);
    }
}

#[test]
fn given_a_window_and_a_time_then_the_line_writes_after_window_and_from_time_in_order() {
    let data = StartData::default()
        .with_from_time(datetime!(2026-01-01 01:00 +01:00))
        .with_window(two_events());
    let line = StartLine::new(StartAt::After(seq(2)), data);

    assert_eq!(
        written(&line),
        format!(
            r#"{{"start":{{"after":2,"window":{TWO_EVENTS},"from_time":"2026-01-01T00:00:00Z"}}}}"#
        )
    );
    assert_eq!(
        written(&data),
        format!(r#"{{"window":{TWO_EVENTS},"from_time":"2026-01-01T00:00:00Z"}}"#)
    );
}

#[test]
fn given_no_window_and_no_time_then_the_data_is_an_empty_object() {
    assert_eq!(written(&StartData::default()), "{}");
    let time = StartData::default().with_from_time(datetime!(2020-01-01 00:00 UTC));
    assert_eq!(written(&time), r#"{"from_time":"2020-01-01T00:00:00Z"}"#);
}

#[test]
fn given_a_time_outside_years_0_to_9999_in_utc_then_writing_fails_with_the_time_text() {
    for late in [
        datetime!(9999-12-31 23:30 -01:00),
        datetime!(0000-01-01 00:30 +01:00),
    ] {
        refused(late);
    }
}

/// Checks that a start whose `from_time`, or whose window's ends, are at
/// `late` is not written.
fn refused(late: time::OffsetDateTime) {
    for data in [
        StartData::default().with_from_time(late),
        StartData::default().with_window(StartWindow::Events {
            count: NonZeroU32::MIN,
            first: WindowEnd {
                seq: seq(1),
                created: late,
            },
            last: WindowEnd {
                seq: seq(1),
                created: late,
            },
        }),
    ] {
        let refused = serde_json::to_string(&data).map(|_| ());
        assert_eq!(
            refused.map_err(|error| error.to_string()),
            Err("the time cannot be written as RFC 3339 in UTC".to_owned()),
            "{late}"
        );
        let line = StartLine::new(StartAt::Beginning, data);
        assert!(serde_json::to_string(&line).is_err(), "{late}");
    }
}

#[test]
fn given_each_start_then_after_gives_its_sequence_and_from_gives_the_start() {
    assert_eq!(StartAt::After(seq(7)).after(), Some(seq(7)));
    assert_eq!(StartAt::Beginning.after(), None);
    assert_eq!(StartAt::NoSequence.after(), None);
    assert_eq!(StartAt::from(Some(seq(7))), StartAt::After(seq(7)));
    assert_eq!(StartAt::from(None), StartAt::Beginning);
}

#[test]
fn given_what_the_server_writes_then_the_client_reads_it_back() {
    let expected = StartExpected::default()
        .with_window(NonZeroU32::new(2).expect("not zero"))
        .with_from_time();
    let data = StartData::default()
        .with_window(two_events())
        .with_from_time(datetime!(2026-01-01 00:00 UTC));
    for after in [
        StartAt::Beginning,
        StartAt::After(seq(2)),
        StartAt::NoSequence,
    ] {
        let line = StartLine::new(after, data);
        let text = serde_json::to_vec(&line).expect("written");
        let read = StartLine::decode(&text, expected).expect("read");
        assert_eq!(read.after, after);
        assert_eq!(read.data.window, data.window.map(in_utc));
        assert_eq!(read.data.from_time, data.from_time);
    }
    let frame = written(&data);
    let read = StartData::decode_frame(Some(&frame), expected).expect("read");
    assert_eq!(read.window, data.window.map(in_utc));
}

/// `window` with its times in UTC, as it is read back.
fn in_utc(window: StartWindow) -> StartWindow {
    let utc = |end: WindowEnd| WindowEnd {
        created: end.created.to_offset(time::UtcOffset::UTC),
        ..end
    };
    match window {
        StartWindow::Empty => StartWindow::Empty,
        StartWindow::Events { count, first, last } => StartWindow::Events {
            count,
            first: utc(first),
            last: utc(last),
        },
    }
}

#[test]
fn given_the_texts_the_server_s_route_tests_assert_then_they_are_read() {
    let time = datetime!(2026-01-01 00:00 UTC);
    let line = br#"{"start":{"after":null,"from_time":"2026-01-01T00:00:00Z"}}"#;
    let read = StartLine::decode(line, StartExpected::default().with_from_time()).expect("read");
    assert_eq!(
        read,
        StartLine::new(
            StartAt::NoSequence,
            StartData::default().with_from_time(time)
        )
    );
    let frame = r#"{"from_time":"2020-01-01T00:00:00Z"}"#;
    let read = StartData::decode_frame(Some(frame), StartExpected::default().with_from_time());
    assert_eq!(
        read.expect("read").from_time,
        Some(datetime!(2020-01-01 00:00 UTC))
    );
}
