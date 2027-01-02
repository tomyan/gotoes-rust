//! The window the read routes write (`PROTOCOL.md` section 6). New in
//! slice Q2: Go has no window (`GO-FINDINGS.md` 31). Its written form is
//! tested with `gotoes_protocol`'s start data, where those cases moved in
//! slice SQ4.

use std::num::NonZeroU32;
use std::sync::Arc;

use gotoes::{Seq, StartWindow, WindowEnd};
use gotoes_protocol::{ErrorBody, ErrorKind, MAX_SEQUENCE};
use time::macros::datetime;

use super::{checked_window, open_read, window_of};
use crate::authorisation::{Answer, FilterMap};
use crate::routes::scripted_tests::{Starts, items_starting, stream_event};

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

// New (slice SQ4): the old `time_json` wrote a window end's time from year
// 0, as `from_year_zero` does now.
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

// New (slice SQ4, cold review of ca69644, finding 5): each end is checked
// when it is reached, its sequence and then its time, as the old
// `window_json` checked it: a first end whose time cannot be written is
// refused for its time, before the last end's sequence.
#[test]
fn given_a_first_end_time_and_a_last_end_sequence_that_are_refused_then_the_time_is_named() {
    let late = WindowEnd {
        seq: Seq::try_from(1).expect("a sequence"),
        created: datetime!(9999-12-31 23:30 -01:00),
    };
    let window = StartWindow::Events {
        count: NonZeroU32::MIN,
        first: late,
        last: end(MAX_SEQUENCE + 1),
    };
    let refused = checked_window(window).expect_err("refused");
    assert_eq!(refused.kind, ErrorKind::Internal);
    assert_eq!(
        refused.message,
        "the start could not be written: a time cannot be written as RFC 3339 in UTC"
    );
    let first_seq = StartWindow::Events {
        count: NonZeroU32::MIN,
        first: end(MAX_SEQUENCE + 1),
        last: late,
    };
    let refused = checked_window(first_seq).expect_err("refused");
    assert!(
        refused.message.contains("above the protocol's highest"),
        "{refused:?}"
    );
}

// New (adversary, slice SQ4, survivor 2): within one end, its sequence is
// checked before its time.
#[test]
fn given_one_end_whose_sequence_and_time_are_refused_then_the_sequence_is_named() {
    let both = WindowEnd {
        seq: Seq::try_from(MAX_SEQUENCE + 1).expect("a sequence"),
        created: datetime!(9999-12-31 23:30 -01:00),
    };
    let window = StartWindow::Events {
        count: NonZeroU32::MIN,
        first: both,
        last: both,
    };
    let refused = checked_window(window).expect_err("refused");
    assert!(
        refused.message.contains("above the protocol's highest"),
        "{refused:?}"
    );
}

/// A filter/map that passes every event as it is.
struct PassAll;

impl FilterMap for PassAll {
    fn apply(&self, event: gotoes::Event) -> Answer {
        Box::pin(async move { Ok(Some(event)) })
    }
}

/// What `open_read` gives a `latest_n` read of `held`, whose store reports
/// a window of it, through [`PassAll`].
async fn opened_through_a_filter_map(
    held: gotoes::StreamEvent,
) -> Result<Option<StartWindow>, ErrorBody> {
    let end = WindowEnd {
        seq: held.event.metadata.seq,
        created: held.event.metadata.created,
    };
    let starts = Starts {
        window: Some(StartWindow::Events {
            count: NonZeroU32::MIN,
            first: end,
            last: end,
        }),
        ..Starts::default()
    };
    let events = items_starting([Ok(held)], starts);
    let opened = open_read(events, Some(Arc::new(PassAll)), None).await?;
    Ok(opened.data.window)
}

// New (adversary, slice SQ4, survivor 1): the window counted through a
// filter/map is checked as the store's is: an end before year 0 is written
// from year 0, and one above the protocol's highest sequence is refused.
#[tokio::test]
async fn given_a_filter_map_then_the_window_it_counts_is_checked_as_the_stores_is() {
    let mut early = stream_event(4);
    early.event.metadata.created = datetime!(-0001-06-01 00:00 UTC);
    let window = opened_through_a_filter_map(early).await.expect("opened");
    assert_eq!(
        window.and_then(|window| window.first().map(|end| end.created)),
        Some(datetime!(0000-01-01 00:00 UTC))
    );
    let high = stream_event(MAX_SEQUENCE + 1);
    let refused = opened_through_a_filter_map(high)
        .await
        .expect_err("refused");
    assert_eq!(refused.kind, ErrorKind::Internal);
    assert!(
        refused.message.contains("above the protocol's highest"),
        "{refused:?}"
    );
}
