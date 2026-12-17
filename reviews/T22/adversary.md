Commit: b7ff1bfbc0fce6eaff0d8b18e2cf93f6b908731d
Verdict: fail

# Adversary review, slice T22, round 1

Base d532fd89833aa80a80465ff96efaaa231e9c66da. Each attempt was applied
in a scratch worktree, with its own `CARGO_TARGET_DIR`, and
`cargo nextest run` run on the crate concerned (`gotoes-testkit`,
`gotoes-client`, `gotoes-postgres` or `gotoes-authorise`). The unchanged
commit passes all 1618 tests of the four crates.

Five wrong implementations of class (a) or (b) passed: F1/F6 (one
variant, two floors), L3, L4 and P3. Each slice survivor the slice set
out to refuse (T21 F6b/F6c, L2b/L2c, L15; Q1 N2, N5; C4 attempt 11) is
now refused.

## `ForwardingStore::called_within` (`gotoes-testkit/src/forwarding.rs`)

### F1. A floor of 500 ms on the wait (passed: class (a))

```diff
-        let reached = tokio::time::timeout(within, receiver.wait_for(|calls| made(calls) >= count));
+        let reached = tokio::time::timeout(within.max(Duration::from_millis(500)), receiver.wait_for(|calls| made(calls) >= count));
```

No test caught it (275 of 275 passed). The two new paused-clock cases use
3 s and 5 s, both above the floor; the one case with a short wait
(`given_too_few_calls_then_called_within_fails_at_its_deadline`, 50 ms)
allows 2 s to fail, and the panic text still names `within`.

### F6. A floor of 100 ms on the wait (passed: class (a))

Same diff as F1 with `Duration::from_millis(100)`. No test caught it.

F1 and F6 are one variant: any floor below about 2 s passes. Class (a):
an author can add a floor to avoid timing failures on a slow machine
without meaning to break anything, and it does not single out a tested
value. It changes the result for waits that callers do send: a caller's
`called_within(method, 1, Duration::from_millis(50))` passes when the
call comes at 400 ms, and fails later than it was given. The kit's own
tests and `gotoes-dev-server`'s (`STEP`) use short waits.

Test needed: in `gotoes-testkit/src/forwarding/tests.rs`, a paused-clock
case where a wait for a call not made fails after exactly a short time,
for example `WINDOW` (50 ms): `assert_eq!(began.elapsed(), WINDOW)`.
Running `given_too_few_calls_then_called_within_fails_when_its_time_has_passed`
over `[WINDOW, FAILING_WAIT]` does it.

### F2. Counts calls of every method (caught)

`.filter(|call| call.method() == method).count()` replaced by `.len()`.
Caught by `forwarding::tests::given_too_few_calls_then_called_within_fails`
and `given_calls_made_later_then_called_within_returns_once_the_count_is_reached`.

### F3. Waits for one call more than asked (caught)

`made(calls) >= count` replaced by `made(calls) > count`. Caught by five
tests, the new `given_a_call_made_late_within_a_long_wait_then_called_within_returns`
among them.

### F4. Ignores the count (caught)

`made(calls) >= count` replaced by `made(calls) >= 1`. Caught by
`given_too_few_calls_then_called_within_fails` and
`given_calls_made_later_then_called_within_returns_once_the_count_is_reached`.

### F5. A ceiling of 30 s on the wait (passed: bound beyond every size used)

```diff
-        let reached = tokio::time::timeout(within, receiver.wait_for(|calls| made(calls) >= count));
+        let reached = tokio::time::timeout(within.min(Duration::from_secs(30)), receiver.wait_for(|calls| made(calls) >= count));
```

No test caught it. The tests cover waits from 0 to 5 s, so this is a
bound beyond every size the tests use and does not fail the slice
(listed below).

## The live-start suite (`gotoes-testkit/src/contract/live_start.rs`)

### L1. `Start::Beginning` left out of `starts_with_no_sequence` (caught)

Caught by `contract::fault_tests::live_start_tests::starts_with_no_sequence_refuses_a_start_from_the_beginning`.

### L6. `Start::Interval` left out (caught)

Caught by `starts_with_no_sequence_refuses_a_start_by_interval` and
`live_start_runs_each_case`.

### L2. `with_two` without its `caught_up` wait (caught)

Caught by `starts_with_no_sequence_waits_for_the_reader`.

### L5. `starts_with_no_sequence` on a new empty store, not `with_two` (caught)

Caught by `starts_with_no_sequence_waits_for_the_reader`.

### L3. `with_two` waits for the reader before it appends (passed: class (a))

```diff
 async fn with_two<F: LifecycleFactory>(factory: &F) -> F::Store {
     let store = factory.store(ManualClock::default()).await;
+    caught_up(factory, &store).await;
     for id in ["first", "second"] {
         append(&store, tail(id)).await;
     }
-    caught_up(factory, &store).await;
     store
 }
```

No test caught it (275 of 275 passed). `Fault::CaughtUpPanics` only
checks that `caught_up` is called, not when. Class (a): putting the wait
first is an ordering mistake an author can make by reading `caught_up` as
"the reader is ready". On a store whose reader catches up on its own
task, as PostgreSQL's does, the suite then asks for the start before the
reader has reached sequence 2, and a store that wrongly reports its
reader's position for a no-sequence start passes whenever the reader
lags. The suite is the kit's public contract for stores.

### L4. `with_two` appends nothing (passed: class (a))

```diff
 async fn with_two<F: LifecycleFactory>(factory: &F) -> F::Store {
     let store = factory.store(ManualClock::default()).await;
-    for id in ["first", "second"] {
-        append(&store, tail(id)).await;
-    }
     caught_up(factory, &store).await;
     store
 }
```

No test caught it. Every fault that `starts_with_no_sequence` is tested
with (`StartAboveByOne`, `StartAtOne(_)`, `StartAlwaysRefused`,
`CaughtUpPanics`) reports sequence 1 or fails whatever the store holds,
and `after_a_sequence`'s faults do not depend on the store's events
either. On an empty store a store that reports its reader's position
reports `None`, so the case cannot see the fault `with_two` exists for.
Class (a): it does not single out an input or know a test's values, and
it makes the suite accept stores it must refuse.

Test needed for L3 and L4: a fault in `contract/faulty_tests.rs` under
which a no-sequence start reports the reader's position, that is, the
newest sequence the store held when `caught_up` was last called (`None`
when it was not called or the store was empty), and
`refused!(starts_with_no_sequence_refuses_the_readers_position: Plain(Fault::StartAtCaughtUp), live_start::starts_with_no_sequence)`
in `contract/fault_tests/live_start_tests.rs`. Under L3 and L4 the
recorded position is none, the fault reports `None` and the case passes,
so the `refused!` test fails; with the suite as committed it reports
sequence 2 and is refused. The same fault also refuses L7.

### L7. The case accepts any start but sequence 1 (passed: class (c))

```diff
-                    Ok(reported) => assert_eq!(reported, None, "{start:?}"),
+                    Ok(reported) => assert!(reported.is_none_or(|seq| seq.get() != 1), "{start:?}"),
```

No test caught it: every fault reports sequence 1. Class (c): it defeats
the tests by knowing the value the faults report. The fault proposed for
L3 and L4, which reports 2, would refuse it.

## `Historical::open` and the resume waits (`gotoes-client/src/stream/historical.rs`)

### C1. The opening does not reset the wait (caught)

`historical.delay = FIRST_WAIT;` removed from `open`. Caught by
`resume_opening::given_an_opening_that_needed_retries_then_the_first_resume_waits_the_first_wait`.

### C2. The opening does not reset the deadline's start (caught)

`historical.interrupted = None;` removed from `open`. Caught by
`resume::given_a_first_response_quiet_for_longer_than_the_retry_deadline_then_it_is_resumed`.

### C3. The wait is reset on every response that opens (caught)

`self.delay = FIRST_WAIT;` added in `connect` on `Ok(response)`. Caught
by `resume::given_responses_cut_off_with_no_event_then_the_last_failure_is_given_at_the_retry_deadline`.

### C4. Wait and deadline both reset on every response that opens (caught)

As C3, with `self.interrupted = None;` too. Caught by the same test.

### C5. After retries the opening leaves the second wait (caught)

```diff
                 historical.interrupted = None;
-                historical.delay = FIRST_WAIT;
+                if historical.attempts > 1 {
+                    historical.delay = next_wait(FIRST_WAIT);
+                }
```

Caught by `resume_opening::given_an_opening_that_needed_retries_then_the_first_resume_waits_the_first_wait`.

### C6. The deadline counted from each connect (caught)

`let started = Instant::now();` in place of
`*self.interrupted.get_or_insert_with(Instant::now)`. Caught by
`resume::given_responses_cut_off_with_no_event_then_the_last_failure_is_given_at_the_retry_deadline`.

## `LiveStream::deliver` (`gotoes-postgres/src/live_stream.rs`)

### P1. Every buffered entry counted against the limit (caught)

`deliver_at(seq, true)`. Caught by
`live_stream::tests::a_buffered_payload_that_is_not_json_is_not_counted_against_the_limit`.

### P4. Only entries that do not read counted (caught)

`deliver_at(seq, read.is_err())`. Caught by that test and six others.

### P2. The position is not moved past an entry that does not read (passed: equivalent)

```diff
-        self.table.deliver_at(seq, read.is_ok());
+        if read.is_ok() {
+            self.table.deliver_at(seq, true);
+        }
```

No test caught it. Not a wrong implementation: the entry that does not
read sets `failure`, every later poll yields that error from `ended()`
before the position is read, so the position is never used again.

### P3. An entry that does not read does not end the stream (passed: class (b))

```diff
             Err(failure) => {
-                self.failure = Some(failure.clone());
                 Err(Error::Read(failure))
             }
```

No test caught it (983 of 983 passed). The stream yields the read error
once and then goes on to deliver later events, where Go's `deliver` ends
the stream and every later poll gives the same error (the doc comment of
`deliver` says "one that does not ends the stream"). The new test calls
`deliver` a second time after the failure and checks only the limit.
Class (b), on the reasoning of `reviews/Q1/adversary.md` N5: a buffered
entry fails to read only when its payload is not UTF-8 or not JSON,
which PostgreSQL's `jsonb` does not produce.

Test needed: in `gotoes-postgres/src/live_stream/tests.rs`, after
`deliver` refuses the non-JSON entry, assert that the stream has ended
with that error, for example
`assert!(matches!(stream.ended(), Some(Error::Read(_))))` (or that the
next poll gives the read error, which needs a database).

## `FilterMapError`'s equality (`gotoes-authorise/src/filter_map/error.rs`)

### E1. Equality that compares nothing (caught)

The derive replaced by `impl<E> PartialEq for FilterMapError<E> { fn eq(&self, _: &Self) -> bool { true } }`
and `impl<E> Eq`. Caught by
`public_api_steps::given_only_public_items_then_failures_with_different_callback_errors_are_not_equal`.

### E2. Equality that is never true (caught)

`eq` returning false but for the same reference. Caught by that test and
`given_only_public_items_then_a_callbacks_failure_is_wrapped_and_can_be_taken_back`.

## Class (c) variants that passed

- L7: `starts_with_no_sequence` accepts any reported start but sequence 1.
  Test that would refuse it: the fault proposed for L3 and L4 (a
  no-sequence start reports the reader's position, sequence 2), with its
  `refused!` case in `contract/fault_tests/live_start_tests.rs`.

## Variants bounded beyond every size the tests use

- F5: `called_within` caps its wait at 30 s. The tests cover waits from
  0 to 5 s. Test that would refuse it: a paused-clock case in which a
  call made at 40 s satisfies a 60 s wait.
