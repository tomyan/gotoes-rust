//! Tests of `wait_for_sequence`'s marks, which need no database.

use std::time::{Duration, Instant};

use super::next_look;

const MS: Duration = Duration::from_millis(1);

// Go: WaitForSequence's 10 ms ticker (wait_for_sequence.go), founder
// decision 61: a look 3 ms after the last mark waits 7 ms for the next.
#[test]
fn given_a_look_before_the_next_mark_then_the_wait_ends_at_that_mark() {
    let start = Instant::now();
    assert_eq!(next_look(start, start + 3 * MS), (7 * MS, start + 10 * MS));
    assert_eq!(next_look(start, start), (10 * MS, start + 10 * MS));
}

// Go's ticker keeps one tick for a late receiver and drops the rest: a look
// at the mark, or past it, starts at once, and the marks it passed are
// dropped.
#[test]
fn given_a_look_at_or_past_the_next_mark_then_it_starts_at_once_and_the_missed_marks_are_dropped() {
    let start = Instant::now();
    assert_eq!(
        next_look(start, start + 10 * MS),
        (Duration::ZERO, start + 10 * MS)
    );
    assert_eq!(
        next_look(start, start + 19 * MS),
        (Duration::ZERO, start + 10 * MS)
    );
    assert_eq!(
        next_look(start, start + 35 * MS),
        (Duration::ZERO, start + 30 * MS)
    );
}
