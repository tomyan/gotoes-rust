//! The window the read routes write (`PROTOCOL.md` section 6). New in
//! slice Q2: Go has no window (`GO-FINDINGS.md` 31).

use std::num::NonZeroU32;

use gotoes::{Seq, StartWindow, WindowEnd};
use gotoes_protocol::{ErrorKind, MAX_SEQUENCE};
use time::macros::datetime;

use super::{window_json, window_of};
use crate::routes::scripted_tests::stream_event;

fn end(seq: i64) -> WindowEnd {
    WindowEnd {
        seq: Seq::try_from(seq).expect("a sequence"),
        created: datetime!(2026-11-29 11:15:30.000000001 +01:00),
    }
}

fn written(window: StartWindow) -> String {
    serde_json::to_string(&window_json(window).expect("written")).expect("JSON")
}

#[test]
fn given_an_empty_window_then_it_is_its_count_alone() {
    assert_eq!(written(StartWindow::Empty), r#"{"count":0}"#);
}

#[test]
fn given_a_window_of_events_then_its_ends_are_written_in_utc_in_the_protocols_order() {
    let window = StartWindow::Events {
        count: NonZeroU32::new(2).expect("not zero"),
        first: end(3),
        last: end(9),
    };
    assert_eq!(
        written(window),
        r#"{"count":2,"first":{"seq":3,"created":"2026-11-29T10:15:30.000000001Z"},"last":{"seq":9,"created":"2026-11-29T10:15:30.000000001Z"}}"#
    );
}

#[test]
fn given_an_end_above_the_highest_sequence_then_it_is_refused_internal() {
    for (first, last) in [(MAX_SEQUENCE + 1, MAX_SEQUENCE + 1), (1, MAX_SEQUENCE + 1)] {
        let window = StartWindow::Events {
            count: NonZeroU32::MIN,
            first: end(first),
            last: end(last),
        };
        let refused = window_json(window).expect_err("refused");
        assert_eq!(refused.kind, ErrorKind::Internal);
        assert!(
            refused.message.contains("above the protocol's highest"),
            "{refused:?}"
        );
    }
    let highest = StartWindow::Events {
        count: NonZeroU32::MIN,
        first: end(MAX_SEQUENCE),
        last: end(MAX_SEQUENCE),
    };
    assert!(window_json(highest).is_ok());
}

#[test]
fn given_held_events_then_their_window_is_their_count_and_ends() {
    assert_eq!(window_of([].iter()), StartWindow::Empty);
    let held = [stream_event(4), stream_event(6), stream_event(9)];
    let window = window_of(held.iter());
    assert_eq!(window.count(), 3);
    assert_eq!(window.first().map(|end| end.seq.get()), Some(4));
    assert_eq!(window.last().map(|end| end.seq.get()), Some(9));
    assert_eq!(
        window.last().map(|end| end.created),
        Some(held[2].event.metadata.created)
    );
}
