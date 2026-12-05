//! Encoding a payload while finding its references. Rust has no reflection
//! to walk a payload, as Go's `registry.ResolveSeqRefsWith` does, so the
//! references are the [`EventSeqRef`](super::EventSeqRef) values the
//! payload's `Serialize` writes. A payload is encoded twice: the first
//! encoding records the number each reference holds, in the order they are
//! written; the second writes, in the same order, the number chosen for
//! each. The mode is held for this thread for the length of one call to
//! `serde_json`, which encodes on the calling thread.

use std::cell::RefCell;
use std::collections::VecDeque;

use serde::Serialize;

/// What an `EventSeqRef` does when it is written.
enum Mode {
    /// Write its own number and record it.
    Collect(Vec<i64>),
    /// Write the next number of the queue in place of its own.
    Replace(VecDeque<i64>),
}

thread_local! {
    static MODE: RefCell<Option<Mode>> = const { RefCell::new(None) };
}

/// Sets this thread's mode for the life of the guard, and puts back the
/// mode it replaced when finished or dropped, so that an encoding that
/// fails or unwinds leaves no mode behind, and an encoding inside another
/// (a payload whose `Serialize` prepares an event) gives the outer one its
/// mode back.
struct ModeGuard {
    /// The mode replaced.
    previous: Option<Mode>,
    /// Whether `previous` has been put back.
    restored: bool,
}

impl ModeGuard {
    fn set(mode: Mode) -> Self {
        let previous = MODE.with(|cell| cell.replace(Some(mode)));
        Self {
            previous,
            restored: false,
        }
    }

    /// Puts back the mode replaced, and returns this guard's mode.
    fn finish(mut self) -> Option<Mode> {
        self.restored = true;
        let previous = self.previous.take();
        MODE.with(|cell| cell.replace(previous))
    }
}

impl Drop for ModeGuard {
    fn drop(&mut self) {
        if !self.restored {
            let previous = self.previous.take();
            MODE.with(|cell| cell.replace(previous));
        }
    }
}

/// The numbers the references of `payload` hold, in the order its encoding
/// writes them, or the error that stopped the encoding.
pub(crate) fn encode_collecting<P: Serialize + ?Sized>(
    payload: &P,
) -> Result<Vec<i64>, serde_json::Error> {
    let guard = ModeGuard::set(Mode::Collect(Vec::new()));
    let encoded = serde_json::to_vec(payload);
    let written = match guard.finish() {
        Some(Mode::Collect(written)) => written,
        _ => Vec::new(),
    };
    encoded.map(|_| written)
}

/// The JSON of `payload` with its references written as `replacements`, in
/// the order they are written. A reference beyond the last replacement is
/// an error: the payload wrote more references than its first encoding.
pub(crate) fn encode_replacing<P: Serialize + ?Sized>(
    payload: &P,
    replacements: Vec<i64>,
) -> Result<String, serde_json::Error> {
    let guard = ModeGuard::set(Mode::Replace(replacements.into()));
    let encoded = serde_json::to_string(payload);
    drop(guard);
    encoded
}

/// The number an `EventSeqRef` holding `own` writes: its own outside a
/// preparation, recorded or replaced inside one.
pub(super) fn written(own: i64) -> Result<i64, &'static str> {
    MODE.with(|cell| match cell.borrow_mut().as_mut() {
        None => Ok(own),
        Some(Mode::Collect(written)) => {
            written.push(own);
            Ok(own)
        }
        Some(Mode::Replace(queue)) => queue
            .pop_front()
            .ok_or("the payload wrote more sequence references than when it was first encoded"),
    })
}
