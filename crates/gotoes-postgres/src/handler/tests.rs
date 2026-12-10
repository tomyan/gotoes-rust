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

// Go: `deliverReports` reads one channel on one goroutine, so the reader's
// reports and the erasure loop's reach `OnReaderError` one at a time, in
// the order sent, and a report not yet taken when `Close` stops the
// goroutine is never passed (`config.go`). Here a second caller asks while
// the first call runs: it waits for its turn, and dropped while it waits,
// as `close` drops the store's tasks, it makes no call, where one handed
// to the blocking pool at once would still be made.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_call_running_when_a_second_caller_is_dropped_while_it_waits_then_it_makes_no_call()
{
    let slot = Arc::new(Handler::<u32>::default());
    let got = Arc::new(Mutex::new(Vec::new()));
    let (release, released) = std::sync::mpsc::channel::<()>();
    let released = Mutex::new(released);
    let (started, mut first_started) = tokio::sync::mpsc::unbounded_channel::<()>();
    let kept = Arc::clone(&got);
    slot.set(move |value| {
        if value == 1 {
            let _sent = started.send(());
            let _waited = released.lock().expect("lock").recv();
        }
        kept.lock().expect("lock").push(value);
    });
    let first = tokio::spawn({
        let slot = Arc::clone(&slot);
        async move { slot.call(1).await }
    });
    // A second is far above the hop to the blocking pool, and fails well
    // inside the 10 s a test has.
    let started = tokio::time::timeout(std::time::Duration::from_secs(1), first_started.recv());
    assert!(
        started.await.is_ok_and(|started| started.is_some()),
        "the first call starts"
    );

    let second = tokio::time::timeout(std::time::Duration::from_millis(50), slot.call(2)).await;
    assert!(second.is_err(), "the second caller waits for its turn");
    release.send(()).expect("release the first call");
    first.await.expect("the first caller");
    slot.call(3).await;

    assert_eq!(*got.lock().expect("lock"), [1, 3]);
}

// No Go test: in Go a panic in the callback's goroutine ends the process.
// Here the call that panicked is taken as returned (founder decision 72),
// and the same handler is called again: its lock, poisoned by the panic,
// is used as it stands.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_a_handler_that_panicked_then_it_is_called_again() {
    let slot = Handler::<u32>::default();
    let got = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&got);
    slot.set(move |value| {
        assert_ne!(value, 1, "a handler that panics on 1");
        kept.lock().expect("lock").push(value);
    });

    slot.call(1).await;
    slot.call(2).await;

    assert_eq!(*got.lock().expect("lock"), [2]);
}
