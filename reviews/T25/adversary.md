Commit: ba604ec8552091ea7b7cc87559e6cef45c968d2b
Verdict: fail

# Test adversary review of slice T25, round 1

Base 3563ea94. Each variant below was applied in a scratch worktree at the
reviewed commit and the whole workspace was run with
`cargo nextest run --workspace --no-fail-fast` and its own
`CARGO_TARGET_DIR`. The unchanged commit passes: 3544 tests, 0 failed.

The slice adds one behaviour, `gotoes_testkit::ready_now`. The listener
test change adds no behaviour; the variants of `listener/keep.rs` below
check whether the new waits (`idle_sleeps`, `connect_time_read`) let a
listener that counts the reconnect interval wrongly pass.

## `ready_now`

### V1: poll again while the future wakes its waker (survived, class (a))

```diff
 #[track_caller]
 pub fn ready_now<F: IntoFuture>(future: F) -> F::Output {
+    struct Flag(std::sync::atomic::AtomicBool);
+    impl std::task::Wake for Flag {
+        fn wake(self: std::sync::Arc<Self>) {
+            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
+        }
+    }
+    let flag = std::sync::Arc::new(Flag(std::sync::atomic::AtomicBool::new(false)));
+    let waker = Waker::from(std::sync::Arc::clone(&flag));
     let mut future = pin!(future.into_future());
-    match future
-        .as_mut()
-        .poll(&mut Context::from_waker(Waker::noop()))
-    {
-        Poll::Ready(output) => output,
-        Poll::Pending => panic!("the future was pending at its first poll"),
+    loop {
+        if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
+            return output;
+        }
+        if !flag.0.swap(false, std::sync::atomic::Ordering::SeqCst) {
+            panic!("the future was pending at its first poll");
+        }
     }
 }
```

No test caught it: 3544 passed. It is the shape of a small executor
without parking (run until the future stops waking itself), which an
author can write in the belief that it is a stricter `block_on`. It
breaks the documented contract ("it is not polled again") and the
purpose the doc gives it: "a test that must show a call did not wait uses
it as the check". A future that wakes its own waker and returns
`Pending`, such as `tokio::task::yield_now()` (which, outside a runtime,
calls `wake_by_ref`), is returned as ready instead of panicking, so a
store call that came to yield would pass the stores' "did not wait"
checks. The only pending-once test,
`given_a_future_that_is_pending_once_then_it_panics_and_does_not_poll_again`,
uses a `poll_fn` that never wakes, so the variant treats it as stuck and
panics as the test expects.

Class (a): a plausible mistake that changes the result for a common kind
of future (one that yields) and defeats the check callers use it for.

Test needed: a future that wakes its waker and is pending at its first
poll, ready at its second, must panic. Tried in the scratch copy; it
passes against the commit and refuses V1:

```rust
#[test]
#[should_panic(expected = "the future was pending at its first poll")]
fn given_a_future_that_wakes_itself_and_is_pending_once_then_it_panics() {
    let mut polled = 0;
    ready_now(std::future::poll_fn(move |cx| {
        polled += 1;
        if polled == 1 {
            cx.waker().wake_by_ref();
            std::task::Poll::Pending
        } else {
            std::task::Poll::Ready(())
        }
    }));
}
```

### V2: poll a second time when the first is pending (caught)

```diff
-        Poll::Pending => panic!("the future was pending at its first poll"),
+        Poll::Pending => match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
+            Poll::Ready(output) => output,
+            Poll::Pending => panic!("the future was pending at its first poll"),
+        },
```

Caught by
`helpers::tests::given_a_future_that_is_pending_once_then_it_panics_and_does_not_poll_again`.

### V3: no `#[track_caller]` (caught)

```diff
-#[track_caller]
 pub fn ready_now<F: IntoFuture>(future: F) -> F::Output {
```

Caught by `helpers::tests::given_a_pending_future_then_the_panic_is_at_the_callers_line`.

### V4: panic from a helper without `#[track_caller]` (caught)

```diff
-        Poll::Pending => panic!("the future was pending at its first poll"),
+        Poll::Pending => pending_at_first_poll(),
 ...
+fn pending_at_first_poll() -> ! {
+    panic!("the future was pending at its first poll")
+}
```

Caught by `helpers::tests::given_a_pending_future_then_the_panic_is_at_the_callers_line`.

### V5: another panic message (caught)

```diff
-        Poll::Pending => panic!("the future was pending at its first poll"),
+        Poll::Pending => panic!("future not ready"),
```

Caught by `helpers::tests::given_a_pending_future_then_it_panics` and
`helpers::tests::given_a_future_that_is_pending_once_then_it_panics_and_does_not_poll_again`.

### V6: poll until ready in a busy loop (caught)

```diff
-        Poll::Pending => panic!("the future was pending at its first poll"),
+        Poll::Pending => loop {
+            if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
+                break output;
+            }
+        },
```

Caught by the pending-once test (returns instead of panicking) and by
the two `pending()` tests, which nextest ends at its 10 s deadline.

### V7: poll up to three times, then panic (caught)

```diff
-    match future
-        .as_mut()
-        .poll(&mut Context::from_waker(Waker::noop()))
-    {
-        Poll::Ready(output) => output,
-        Poll::Pending => panic!("the future was pending at its first poll"),
-    }
+    for _ in 0..3 {
+        if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
+            return output;
+        }
+    }
+    panic!("the future was pending at its first poll")
```

Caught by the pending-once test.

### V8: bound `F: Future`, no `into_future` (caught)

```diff
-pub fn ready_now<F: IntoFuture>(future: F) -> F::Output {
-    let mut future = pin!(future.into_future());
+pub fn ready_now<F: Future>(future: F) -> F::Output {
+    let mut future = pin!(future);
```

Refused at compile time by
`helpers::tests::given_an_into_future_then_its_future_is_polled`
(`QuoteRequest` is not a future). With the `IntoFuture` bound the
function cannot reach the future without calling `into_future`.

### V9: a parking `block_on` (poll, park 100 ms, poll again) (caught)

```diff
+    struct Unpark(std::thread::Thread);
+    impl std::task::Wake for Unpark {
+        fn wake(self: std::sync::Arc<Self>) { self.0.unpark(); }
+    }
+    let waker = Waker::from(std::sync::Arc::new(Unpark(std::thread::current())));
     let mut future = pin!(future.into_future());
-    match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
-        Poll::Ready(output) => output,
-        Poll::Pending => panic!("the future was pending at its first poll"),
-    }
+    loop {
+        match future.as_mut().poll(&mut Context::from_waker(&waker)) {
+            Poll::Ready(output) => return output,
+            Poll::Pending => std::thread::park_timeout(std::time::Duration::from_millis(100)),
+        }
+    }
```

Caught by the pending-once test and, at nextest's deadline, by the two
`pending()` tests.

## The listener test's waits

Variants of `crates/gotoes-postgres/src/listener/keep.rs`.

### L1: connect time read before the reconnect and its back-off (caught)

```diff
-        (client, messages) = reconnect(&target).await;
-        connected_at = target.clock.instant();
+        connected_at = target.clock.instant();
+        (client, messages) = reconnect(&target).await;
```

Caught by
`listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later`.

### L2: connect time of the first connect only (caught)

```diff
-        connected_at = target.clock.instant();
```

Caught by the same test.

### L3: interval counted from the loss (caught)

```diff
         (target.report)(Lapse::Lost, lost);
+        connected_at = target.clock.instant();
```

Caught by the same test, by
`listener_reconnect_tests::given_a_connection_that_lasted_11_s_when_it_is_lost_then_it_is_reconnected_at_once`
and by
`listener_deadline_tests::given_a_connection_that_lasted_4_s_when_it_is_lost_then_the_reconnect_comes_6_s_later_on_the_stores_clock`.

### L4: wait for the time the connection lasted, not the rest of the interval (caught)

```diff
-            .sleep(MIN_RECONNECT.saturating_sub(lasted))
+            .sleep(lasted.min(MIN_RECONNECT))
```

Caught by ten tests, among them the three reconnect-interval tests above.

### L5: connect time read one yield later (passed; not a wrong implementation)

```diff
         (client, messages) = reconnect(&target).await;
-        connected_at = target.clock.instant();
         target.wake.notify_one();
+        tokio::task::yield_now().await;
+        connected_at = target.clock.instant();
```

Passed, 3544 tests, and 15 further runs of `listener_reconnect_tests`.
On a real clock the value differs by the length of one yield, so the
results do not change; it is listed because it shows what
`connect_time_read` proves. Its count of pending sleeps returns to `idle`
when the attempt's deadline sleep is dropped, not when `connected_at` is
read; here the two are separated by a yield, and the test passes only
because the listener task resumes well within the test's 10 ms polling
step. The test's wait therefore does not let a wrongly counting listener
pass: reading the time late makes the test fail (a 10 s wait where 6 s is
expected), not pass. No verdict weight.

### L6: connect time read at the start of the successful attempt (passed; outside this slice)

```diff
-        (client, messages) = reconnect(&target).await;
-        connected_at = target.clock.instant();
+        (client, messages, connected_at) = reconnect(&target).await;
 ...
-async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages) {
+async fn reconnect<C: Clock>(target: &Target<C>) -> (Client, Messages, Instant) {
     let mut wait = MIN_RECONNECT;
     loop {
+        let began = target.clock.instant();
         match attempt(target).await {
-            Ok(connected) => return connected,
+            Ok((client, messages)) => return (client, messages, began),
```

Passed, 3544 tests. The interval is then counted from before the
handshake, so the next reconnect comes early by the handshake's length
(up to `ATTEMPT_DEADLINE`, 20 s, for a slow server). No test moves the
store's clock while a reconnect attempt is in progress. This is a gap in
the reconnect behaviour of an earlier slice, not in a behaviour T25 adds:
the test at the base commit has the same blind spot, and the slice's new
waits neither open nor close it. It does not weigh on this verdict; it is
recorded for the founder. Class (b) if judged: it changes results only
when the handshake takes a noticeable share of the 10 s interval. The
test that would refuse it: stall the reconnect's handshake with the
freezing proxy, move the clock on (less than the 20 s deadline), release
it, then drop the connection 4 s later and require a wait of 6 s.

## Class (c) variants that passed

None.

## Survivors

- V1 (`ready_now` polls again while the future wakes itself), class (a).
  Needs the test
  `given_a_future_that_wakes_itself_and_is_pending_once_then_it_panics`
  given above, in `crates/gotoes-testkit/src/helpers/tests.rs`.
