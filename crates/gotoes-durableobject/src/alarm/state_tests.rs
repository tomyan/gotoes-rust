//! The alarm's decisions: each step's storage call, and the cases of
//! interleaved calls the rows review traced (`reviews/DO2/rows.md`,
//! findings C to G). Not in Go, whose stores have no alarm.

use super::{Call, State};

/// A state whose alarm has been read as `alarm`.
fn read_as(alarm: Option<i64>) -> State {
    let mut state = State::new();
    assert_eq!(state.rearm(None), Call::Read(1));
    assert_eq!(state.read(1, None, alarm), Call::Nothing);
    state
}

#[test]
fn given_a_new_store_when_asked_then_it_reads_the_alarm_first() {
    let mut state = State::new();

    assert_eq!(state.ask(100), Call::Read(1));
    assert_eq!(
        state.read(1, Some(100), None),
        Call::Set { at: 100, reads: 1 }
    );
}

#[test]
fn given_an_earlier_alarm_read_when_asked_then_nothing_is_set() {
    let mut state = State::new();
    assert_eq!(state.ask(100), Call::Read(1));

    assert_eq!(state.read(1, Some(100), Some(50)), Call::Nothing);
    assert_eq!(state.ask(70), Call::Nothing);
    assert_eq!(state.ask(50), Call::Nothing);
}

#[test]
fn given_a_later_alarm_read_when_asked_then_the_earlier_time_is_set() {
    let mut state = State::new();
    assert_eq!(state.ask(100), Call::Read(1));

    assert_eq!(
        state.read(1, Some(100), Some(500)),
        Call::Set { at: 100, reads: 1 }
    );
}

#[test]
fn given_a_set_that_succeeded_when_asked_for_a_later_time_then_nothing_is_set() {
    let mut state = read_as(None);
    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
    state.set(100, 1);

    assert_eq!(state.ask(200), Call::Nothing);
    assert_eq!(state.ask(100), Call::Nothing);
    assert_eq!(state.ask(99), Call::Set { at: 99, reads: 1 });
}

// Finding E: a call made while a set is pending does not rely on it.
#[test]
fn given_a_pending_set_when_asked_for_a_later_time_then_the_earliest_is_set_again() {
    let mut state = read_as(None);
    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });

    assert_eq!(state.ask(200), Call::Set { at: 100, reads: 1 });
}

#[test]
fn given_a_failed_set_then_the_next_call_reads_the_alarm_again() {
    let mut state = read_as(None);
    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
    state.fail();

    assert_eq!(state.ask(200), Call::Read(2));
    assert_eq!(
        state.read(2, Some(200), None),
        Call::Set { at: 100, reads: 2 }
    );
}

// Finding C: two calls whose reads interleave leave the earlier time.
#[test]
fn given_a_read_in_progress_when_another_call_asks_then_it_sets_without_waiting() {
    let mut state = State::new();
    assert_eq!(state.ask(300), Call::Read(1));

    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
    assert_eq!(
        state.read(1, Some(300), None),
        Call::Set { at: 100, reads: 1 }
    );
}

// The read was made before a set issued while it was in progress, so its
// answer is the alarm before that set: an earlier one is put back, even
// while the set is still pending.
#[test]
fn given_a_set_issued_while_reading_when_the_read_finds_an_earlier_alarm_then_it_is_put_back() {
    let mut state = State::new();
    assert_eq!(state.ask(300), Call::Read(1));
    assert_eq!(state.ask(200), Call::Set { at: 200, reads: 1 });

    assert_eq!(
        state.read(1, Some(300), Some(50)),
        Call::Set { at: 50, reads: 1 }
    );
}

// Finding D: after the alarm fires, the time last set does not stop the
// next one.
#[test]
fn given_a_rearm_then_the_time_last_set_is_forgotten() {
    let mut state = read_as(None);
    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
    state.set(100, 1);

    assert_eq!(state.rearm(Some(400)), Call::Read(2));
    assert_eq!(
        state.read(2, Some(400), None),
        Call::Set { at: 400, reads: 2 }
    );
}

#[test]
fn given_a_rearm_with_nothing_due_then_nothing_is_set() {
    let mut state = read_as(None);
    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
    state.set(100, 1);

    assert_eq!(state.rearm(None), Call::Read(2));
    assert_eq!(state.read(2, None, None), Call::Nothing);
}

// Finding F: a call waiting for its read keeps its own time across a
// rearm, and its stale read is not taken as the alarm.
#[test]
fn given_a_call_waiting_for_its_read_when_a_rearm_passes_then_its_time_is_kept() {
    let mut state = State::new();
    assert_eq!(state.ask(100), Call::Read(1));
    assert_eq!(state.rearm(Some(400)), Call::Read(2));

    assert_eq!(
        state.read(1, Some(100), Some(900)),
        Call::Set { at: 100, reads: 2 }
    );
    assert_eq!(
        state.read(2, Some(400), Some(900)),
        Call::Set { at: 100, reads: 2 }
    );
}

#[test]
fn given_a_stale_read_then_its_answer_is_not_taken_as_the_alarm() {
    let mut state = State::new();
    assert_eq!(state.ask(100), Call::Read(1));
    assert_eq!(state.rearm(None), Call::Read(2));

    assert_eq!(
        state.read(1, Some(100), Some(10)),
        Call::Set { at: 100, reads: 2 }
    );
}

// A set's success after a later read was issued is not recorded: the read
// already sees it.
#[test]
fn given_a_set_that_succeeds_after_a_read_was_issued_then_it_is_not_recorded() {
    let mut state = read_as(None);
    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
    assert_eq!(state.rearm(None), Call::Read(2));
    state.set(100, 1);

    assert_eq!(state.read(2, None, Some(100)), Call::Nothing);
    assert_eq!(state.ask(200), Call::Nothing);
    assert_eq!(state.ask(90), Call::Set { at: 90, reads: 2 });
}

#[test]
fn given_nothing_asked_and_no_alarm_then_nothing_is_set() {
    let mut state = State::new();
    assert_eq!(state.rearm(None), Call::Read(1));

    assert_eq!(state.read(1, None, None), Call::Nothing);
}

#[test]
fn given_the_applications_alarm_read_when_nothing_is_asked_then_it_is_left_alone() {
    let mut state = State::new();
    assert_eq!(state.rearm(None), Call::Read(1));

    assert_eq!(state.read(1, None, Some(700)), Call::Nothing);
    assert_eq!(state.ask(800), Call::Nothing);
    assert_eq!(state.ask(600), Call::Set { at: 600, reads: 1 });
}

// A set that succeeds after a rearm's read was issued, where that read
// finds no alarm, is not taken as the alarm known to be set: the read's
// own set is the one the next call relies on.
#[test]
fn given_a_set_that_succeeds_after_a_read_that_finds_no_alarm_then_the_next_ask_does_not_rely_on_it()
 {
    let mut state = read_as(None);
    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
    assert_eq!(state.rearm(Some(400)), Call::Read(2));
    state.set(100, 1);

    assert_eq!(
        state.read(2, Some(400), None),
        Call::Set { at: 400, reads: 2 }
    );
    assert_eq!(state.ask(500), Call::Set { at: 400, reads: 2 });
}

// A rearm forgets the time last set: once its read finds no alarm, an ask
// made while the rearm's set is pending does not rely on the earlier set.
#[test]
fn given_a_set_before_a_rearm_whose_read_finds_no_alarm_then_the_next_ask_does_not_rely_on_it() {
    let mut state = read_as(None);
    assert_eq!(state.ask(100), Call::Set { at: 100, reads: 1 });
    state.set(100, 1);
    assert_eq!(state.rearm(Some(400)), Call::Read(2));

    assert_eq!(
        state.read(2, Some(400), None),
        Call::Set { at: 400, reads: 2 }
    );
    assert_eq!(state.ask(500), Call::Set { at: 400, reads: 2 });
}
