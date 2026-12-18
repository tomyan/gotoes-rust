//! Tests of the start window (slice Q2). Not ported: Go has no window.

use std::num::NonZeroU32;

use time::macros::datetime;

use super::{StartWindow, WindowEnd};
use crate::Seq;

fn end(seq: i64, minute: u8) -> WindowEnd {
    WindowEnd {
        seq: Seq::try_from(seq).expect("a sequence"),
        created: datetime!(2026-12-18 09:00 UTC) + time::Duration::minutes(i64::from(minute)),
    }
}

#[test]
fn given_an_empty_window_then_its_count_is_zero_and_it_has_no_ends() {
    assert_eq!(StartWindow::Empty.count(), 0);
    assert_eq!(StartWindow::Empty.first(), None);
    assert_eq!(StartWindow::Empty.last(), None);
}

#[test]
fn given_a_window_of_events_then_it_gives_its_count_and_its_two_ends() {
    let window = StartWindow::Events {
        count: NonZeroU32::new(3).expect("not 0"),
        first: end(12, 0),
        last: end(14, 5),
    };
    assert_eq!(window.count(), 3);
    assert_eq!(window.first(), Some(end(12, 0)));
    assert_eq!(window.last(), Some(end(14, 5)));
}

#[test]
fn given_a_window_of_the_largest_count_then_its_count_is_that_count() {
    let window = StartWindow::Events {
        count: NonZeroU32::MAX,
        first: end(1, 0),
        last: end(9, 1),
    };
    assert_eq!(window.count(), u32::MAX);
}

#[test]
fn given_two_windows_then_they_are_equal_only_when_every_part_is() {
    let window = |count: u32, last: i64| StartWindow::Events {
        count: NonZeroU32::new(count).expect("not 0"),
        first: end(1, 0),
        last: end(last, 0),
    };
    assert_eq!(window(2, 3), window(2, 3));
    assert_ne!(window(2, 3), window(3, 3));
    assert_ne!(window(2, 3), window(2, 4));
    assert_ne!(window(1, 1), StartWindow::Empty);
}
