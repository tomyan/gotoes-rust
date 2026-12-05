//! Tests of the stream state and position: Go's `StreamState` and
//! `StreamPosition` (`internal/event/event.go`), which have no Go test of
//! their own beyond the buffered-event methods that are left out.

use time::macros::datetime;

use super::{StreamPosition, StreamState};
use crate::Seq;

#[test]
fn given_the_default_state_then_it_is_gos_zero_state_offline_with_none_queued_and_no_position() {
    let state = StreamState::default();

    assert!(!state.online);
    assert_eq!(state.queued, 0);
    assert_eq!(state.position, StreamPosition::default());
    assert_eq!(state.position.seq, None);
    assert_eq!(state.position.timestamp, None);
}

#[test]
fn given_each_setter_then_it_sets_its_field_and_keeps_the_others() {
    let position = StreamPosition::default().with_seq(Seq::try_from(7).unwrap());

    let online = StreamState::default().with_queued(3).with_online(true);
    let queued = StreamState::default().with_online(true).with_queued(3);
    let placed = StreamState::default()
        .with_online(true)
        .with_queued(3)
        .with_position(position);

    assert!(online.online && online.queued == 3);
    assert_eq!(online, queued);
    assert_eq!(placed.position, position);
    assert!(placed.online && placed.queued == 3);
    assert!(
        !StreamState::default()
            .with_online(true)
            .with_online(false)
            .online
    );
}

#[test]
fn given_a_position_with_a_sequence_and_a_time_then_it_holds_both() {
    let created = datetime!(2026-12-03 09:30 UTC);

    let position = StreamPosition::default()
        .with_seq(Seq::try_from(12).unwrap())
        .with_timestamp(created);

    assert_eq!(position.seq, Some(Seq::try_from(12).unwrap()));
    assert_eq!(position.timestamp, Some(created));
    assert_eq!(
        StreamPosition::default().with_timestamp(created).seq,
        None,
        "setting the time leaves the sequence absent"
    );
    assert_eq!(
        StreamPosition::default()
            .with_seq(Seq::try_from(12).unwrap())
            .timestamp,
        None,
        "setting the sequence leaves the time absent"
    );
}
