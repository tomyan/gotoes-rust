//! The handler's slot.

use std::sync::{Arc, Mutex};

use super::Handler;

// No Go test: the slot writes whether a handler is set, as the warning
// handler does, and a handler set in place of another is the one called.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_slot_then_it_shows_whether_a_handler_is_set_and_calls_the_latest() {
    let slot = Handler::<u32>::default();
    assert_eq!(format!("{slot:?}"), "none");
    slot.call(1).await;
    let got = Arc::new(Mutex::new(Vec::new()));
    let first = Arc::clone(&got);
    slot.set(move |value| first.lock().expect("lock").push(("first", value)));
    assert_eq!(format!("{slot:?}"), "set");
    slot.call(2).await;
    let second = Arc::clone(&got);
    slot.set(move |value| second.lock().expect("lock").push(("second", value)));
    slot.call(3).await;
    slot.set(|_| panic!("a handler that panics"));
    slot.call(4).await;
    assert_eq!(*got.lock().expect("lock"), [("first", 2), ("second", 3)]);
}
