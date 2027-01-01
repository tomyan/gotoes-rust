Commit: 443ffd2620fa82f117b7bbe490c8626878e6cf7e
Verdict: capped

# Test adversary review of slice T25, round 2 of 2

Base 3563ea94. Each variant was applied in a scratch worktree at
443ffd26 and built with its own `CARGO_TARGET_DIR`. `ready_now`
variants were run with `cargo nextest run -p gotoes-testkit`; a variant
that passed there was also run with `cargo nextest run --workspace`
(3547 tests). Listener variants were run with
`cargo nextest run -p gotoes-postgres`.

## Round 1, in short

Round 1 (at ba604ec8, verdict fail) tried nine variants of `ready_now`
(V1 to V9) and six of `listener/keep.rs` (L1 to L6). Two passed:

- V1, class (a): `ready_now` polls again for as long as the future wakes
  its waker, so a future that wakes itself and is pending once (as
  `tokio::task::yield_now()` is outside a runtime) was returned as ready.
- L6, class (b): the listener's connect time read at the start of the
  successful attempt. Outside this slice (the reconnect behaviour of an
  earlier slice); it is recorded in TIDY.md.

L5 passed but gives the same results as the commit, so it had no
verdict weight. The rest were caught.

## V1 is now refused

13f1a00b added
`helpers::tests::given_a_future_that_wakes_itself_and_is_pending_once_then_it_panics`.
V1, exactly as given in round 1, now fails that test (341 passed,
1 failed).

## New variants of `ready_now`

### V10: one more poll when the future woke its waker (caught)

```diff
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
-    }
+    if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
+        return output;
+    }
+    if flag.0.load(std::sync::atomic::Ordering::SeqCst) {
+        if let Poll::Ready(output) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
+            return output;
+        }
+    }
+    panic!("the future was pending at its first poll")
```

Caught by
`helpers::tests::given_a_future_that_wakes_itself_and_is_pending_once_then_it_panics`.

### V11: a waker that panics with its own message when woken (caught)

```diff
+    struct Never;
+    impl std::task::Wake for Never {
+        fn wake(self: std::sync::Arc<Self>) {
+            panic!("the future woke its waker, so it would wait");
+        }
+    }
+    let waker = Waker::from(std::sync::Arc::new(Never));
     let mut future = pin!(future.into_future());
-    match future
-        .as_mut()
-        .poll(&mut Context::from_waker(Waker::noop()))
-    {
+    match future.as_mut().poll(&mut Context::from_waker(&waker)) {
```

Caught by
`helpers::tests::given_a_future_that_wakes_itself_and_is_pending_once_then_it_panics`
(wrong message).

### V11b: a waker that panics with the pending message when woken (survived, class (b))

As V11, with the waker's panic message the one `ready_now` documents:

```diff
+    struct Never;
+    impl std::task::Wake for Never {
+        fn wake(self: std::sync::Arc<Self>) {
+            panic!("the future was pending at its first poll");
+        }
+    }
+    let waker = Waker::from(std::sync::Arc::new(Never));
     let mut future = pin!(future.into_future());
-    match future
-        .as_mut()
-        .poll(&mut Context::from_waker(Waker::noop()))
-    {
+    match future.as_mut().poll(&mut Context::from_waker(&waker)) {
```

No test caught it: 342 testkit tests and 3547 workspace tests passed.
It is an author's attempt at a stricter check ("a future that wakes its
waker is one that would wait"), and it breaks two documented results:

1. A future that wakes its waker and is ready at the same poll panics
   instead of returning its output. The doc says the waker does nothing.
   Checked in the scratch copy with
   `ready_now(poll_fn(|cx| { cx.waker().wake_by_ref(); Poll::Ready(()) }))`:
   the commit returns `()`, V11b panics.
2. For a future that wakes itself and is pending (the case V1 was about,
   such as `yield_now()` outside a runtime), the panic's location is the
   `panic!` inside the waker in `helpers.rs`, not the line that called
   `ready_now`, which the doc promises. The location test uses
   `pending()`, which never wakes, and the self-waking test checks only
   the message.

Class (b): the store futures `ready_now` is written for do not wake
their waker, so results change only for futures that wake themselves.
It takes no knowledge of a test's values (the message is the function's
own documented message), so it is not class (c).

Test needed, in `crates/gotoes-testkit/src/helpers/tests.rs`: either a
future that wakes its waker and is ready at its first poll, whose output
is returned:

```rust
#[test]
fn given_a_future_that_wakes_itself_and_is_ready_then_its_output_is_returned() {
    let quote = ready_now(std::future::poll_fn(|cx| {
        cx.waker().wake_by_ref();
        std::task::Poll::Ready("quote-1")
    }));
    assert_eq!(quote, "quote-1");
}
```

or the location test repeated with the self-waking pending future of
`given_a_future_that_wakes_itself_and_is_pending_once_then_it_panics`.
The first refuses V11b on its own; the second refuses it too and also
ties the documented location to the self-waking case.

### V12: poll once inside an entered tokio runtime (survived, class (c))

```diff
 pub fn ready_now<F: IntoFuture>(future: F) -> F::Output {
+    let runtime = tokio::runtime::Builder::new_current_thread()
+        .enable_time()
+        .build()
+        .expect("runtime");
+    let _entered = runtime.enter();
     let mut future = pin!(future.into_future());
```

No test caught it: 342 testkit tests passed. The future is still polled
once with the no-op waker, but in a runtime's context, so a future that
calls `tokio::spawn` returns ready where the commit panics ("there is no
reactor running"); the spawned task never runs. A store call that handed
its work to a spawned task would then pass a "did not wait" check.
Class (c): adding a runtime is a deliberate feature, not a slip, and it
is not a mistake a careless author makes by omission. Test that would
refuse it: `#[should_panic] ready_now(async { drop(tokio::spawn(async {})); })`,
though that test states tokio's behaviour more than `ready_now`'s.

### V13: a second poll with the same context (caught)

```diff
-    match future
-        .as_mut()
-        .poll(&mut Context::from_waker(Waker::noop()))
-    {
+    let mut cx = Context::from_waker(Waker::noop());
+    match future.as_mut().poll(&mut cx) {
         Poll::Ready(output) => output,
-        Poll::Pending => panic!("the future was pending at its first poll"),
+        Poll::Pending => match future.as_mut().poll(&mut cx) {
+            Poll::Ready(output) => output,
+            Poll::Pending => panic!("the future was pending at its first poll"),
+        },
     }
```

Caught by
`helpers::tests::given_a_future_that_is_pending_once_then_it_panics_and_does_not_poll_again`
and the self-waking test.

## New variant of the listener (the waits of finding 174)

### L7: the connect time and the time lasted read from `std::time::Instant::now()`, not the store's clock (caught)

```diff
-        let lasted = target
-            .clock
-            .instant()
-            .saturating_duration_since(connected_at);
+        let lasted = Instant::now().saturating_duration_since(connected_at);
 ...
-        connected_at = target.clock.instant();
+        connected_at = Instant::now();
```

Caught by ten tests, among them
`listener_reconnect_tests::given_a_reconnect_after_a_failed_attempt_when_it_is_lost_4_s_later_then_the_next_reconnect_comes_6_s_later`,
`listener_reconnect_tests::given_a_connection_that_lasted_11_s_when_it_is_lost_then_it_is_reconnected_at_once`
and
`listener_deadline_tests::given_a_connection_that_lasted_4_s_when_it_is_lost_then_the_reconnect_comes_6_s_later_on_the_stores_clock`.

Round 1's L1 to L5 cover the rest of what the new waits (`idle_sleeps`,
`connect_time_read`) prove; no new listener variant passed.

## Class (c) variants that passed

- V12 (`ready_now` inside an entered tokio runtime). Test that would
  refuse it: a future that calls `tokio::spawn` must panic.

## Survivors

- V11b, class (b), in the slice's behaviour (`ready_now`). Needs
  `given_a_future_that_wakes_itself_and_is_ready_then_its_output_is_returned`
  (above) or the location test repeated with a self-waking pending
  future.
- V12, class (c). No verdict weight.
- L6 (round 1), class (b), outside this slice; already in TIDY.md.

Round 2 is the cap, so the verdict is `capped`.

## Entries for TIDY.md

- `reviews/T25/adversary.md`, V11b, class (b): `ready_now` with a waker
  that panics "the future was pending at its first poll" when woken
  passes every test, yet panics for a future that wakes itself and is
  ready, and puts the panic's location in `helpers.rs` for a future that
  wakes itself and is pending. Test that would refuse it:
  `given_a_future_that_wakes_itself_and_is_ready_then_its_output_is_returned`
  in `crates/gotoes-testkit/src/helpers/tests.rs`, or the caller's-line
  location test repeated with a self-waking pending future.
