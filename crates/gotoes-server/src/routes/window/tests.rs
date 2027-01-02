//! The window the read routes write (`PROTOCOL.md` section 6). New in
//! slice Q2: Go has no window (`GO-FINDINGS.md` 31). Its written form is
//! tested with `gotoes_protocol`'s start data, where those cases moved in
//! slice SQ4.

use std::num::NonZeroU32;

use gotoes::{Seq, StartWindow, WindowEnd};
use gotoes_protocol::{ErrorKind, MAX_SEQUENCE};
use time::macros::datetime;

use super::{checked_window, window_of};
use crate::routes::scripted_tests::stream_event;

fn end(seq: i64) -> WindowEnd {
    WindowEnd {
        seq: Seq::try_from(seq).expect("a sequence"),
        created: datetime!(2026-11-29 11:15:30.000000001 +01:00),
    }
}

#[test]
fn given_an_end_above_the_highest_sequence_then_it_is_refused_internal() {
    for (first, last) in [(MAX_SEQUENCE + 1, MAX_SEQUENCE + 1), (1, MAX_SEQUENCE + 1)] {
        let window = StartWindow::Events {
            count: NonZeroU32::MIN,
            first: end(first),
            last: end(last),
        };
        let refused = checked_window(window).expect_err("refused");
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
    assert!(checked_window(highest).is_ok());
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

#[test]
fn given_an_end_created_before_year_0_then_it_is_written_from_year_0() {
    let year_zero = datetime!(0000-01-01 00:00 UTC);
    let early = WindowEnd {
        seq: Seq::try_from(1).expect("a sequence"),
        created: datetime!(-0001-06-01 00:00 UTC),
    };
    let window = StartWindow::Events {
        count: NonZeroU32::MIN,
        first: early,
        last: early,
    };
    let checked = checked_window(window).expect("checked");
    assert_eq!(checked.first().map(|end| end.created), Some(year_zero));
    assert_eq!(checked.last().map(|end| end.created), Some(year_zero));
}
