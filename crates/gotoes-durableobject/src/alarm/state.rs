//! What the store knows of the object's alarm, and the one storage call
//! each step of the alarm's work needs (`MAPPING.md`, Area O, the
//! `run_alarm` row, "How it decides"). Plain logic, with no storage call
//! of its own: [`super::Alarm`] holds it under its lock, makes the call it
//! returns, and reports the outcome back.
//!
//! Times are milliseconds since 1970-01-01 00:00 UTC, as alarms are.

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

/// The alarm time the store last read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    /// Not read since `open`, or since a call failed or was dropped.
    NotRead,
    /// A read is in progress; calls decide as if no alarm were set.
    Reading,
    /// The alarm read: none, or its time.
    Read(Option<i64>),
}

/// The storage call a step needs, made by the caller with no `await`
/// between the step and the call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Call {
    /// None: the alarm is known to be set early enough.
    Nothing,
    /// `get_alarm`, whose answer goes to [`State::read`] with this read's
    /// number.
    Read(u64),
    /// `set_alarm` at `at`, whose success goes to [`State::set`] with the
    /// number of reads issued when it was made.
    Set {
        /// The time to set.
        at: i64,
        /// The number of reads issued when the set was made.
        reads: u64,
    },
}

/// What the store knows of the alarm.
#[derive(Debug)]
pub(crate) struct State {
    /// The earliest time asked for since the alarm last fired.
    asked: Option<i64>,
    /// The alarm the store last read.
    base: Base,
    /// The time of the last set that succeeded with no read issued after
    /// it was made.
    last_set: Option<i64>,
    /// The number of reads issued.
    reads: u64,
    /// Whether a set has been made since the latest read was issued: the
    /// alarm is then the latest such set's, not the one read.
    set_since_read: bool,
}

impl State {
    /// The state after `open`: nothing asked for, the alarm not read.
    pub(crate) const fn new() -> Self {
        Self {
            asked: None,
            base: Base::NotRead,
            last_set: None,
            reads: 0,
            set_since_read: false,
        }
    }

    /// An append asks for an alarm at or before `at`: the call it needs.
    pub(crate) fn ask(&mut self, at: i64) -> Call {
        self.note(Some(at));
        if self.base == Base::NotRead {
            return self.issue_read();
        }
        self.decide()
    }

    /// `run_alarm` has erased what was due, and the next time an event is
    /// erasable is `next`: the times asked for before are forgotten, since
    /// every event committed is covered by `next`, and the alarm is read
    /// again, as the one that fired is gone.
    pub(crate) fn rearm(&mut self, next: Option<i64>) -> Call {
        self.asked = next;
        self.issue_read()
    }

    /// The read numbered `read`, made for a call that asked for `own`,
    /// answered `alarm`: the call it needs now. The answer is taken as the
    /// alarm only when no later read has been issued.
    pub(crate) fn read(&mut self, read: u64, own: Option<i64>, alarm: Option<i64>) -> Call {
        self.note(own);
        if read == self.reads {
            self.base = Base::Read(alarm);
        }
        self.decide()
    }

    /// The set at `at`, made when `reads` reads had been issued, succeeded.
    pub(crate) fn set(&mut self, at: i64, reads: u64) {
        if reads == self.reads {
            self.last_set = Some(at);
        }
    }

    /// A call failed, or was dropped while its storage call was in
    /// progress: the alarm is read again by the next call, and set again.
    pub(crate) fn fail(&mut self) {
        self.base = Base::NotRead;
        self.last_set = None;
    }

    /// Adds `at` to the times asked for.
    fn note(&mut self, at: Option<i64>) {
        self.asked = earliest(self.asked, at);
    }

    /// Issues a read: the sets made before it no longer count.
    fn issue_read(&mut self) -> Call {
        self.reads += 1;
        self.base = Base::Reading;
        self.last_set = None;
        self.set_since_read = false;
        Call::Read(self.reads)
    }

    /// A set of the earliest time asked for, or of the alarm read when it
    /// is earlier, when that is earlier than the alarm known to be set: the
    /// latest set made since the read, once it has succeeded, or else the
    /// alarm read. A set still pending is not known, so a call made while
    /// one is pending sets again, no later.
    fn decide(&mut self) -> Call {
        let read = match self.base {
            Base::Read(alarm) => alarm,
            Base::NotRead | Base::Reading => None,
        };
        let Some(at) = earliest(self.asked, read) else {
            return Call::Nothing;
        };
        let known = if self.set_since_read {
            self.last_set
        } else {
            read
        };
        match known {
            Some(set) if set <= at => Call::Nothing,
            _ => {
                self.set_since_read = true;
                Call::Set {
                    at,
                    reads: self.reads,
                }
            }
        }
    }
}

/// The earlier of two times, either of which may be missing.
fn earliest(first: Option<i64>, second: Option<i64>) -> Option<i64> {
    match (first, second) {
        (Some(first), Some(second)) => Some(first.min(second)),
        (first, None) => first,
        (None, second) => second,
    }
}
