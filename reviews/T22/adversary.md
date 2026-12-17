Commit: e74732dba0b7feb91b2efca7480ff0bcd258f04f
Verdict: capped

# Adversary review, slice T22, round 2

Base d532fd89833aa80a80465ff96efaaa231e9c66da. Each attempt was applied
in a scratch worktree, with its own `CARGO_TARGET_DIR`, and
`cargo nextest run` run on the crate concerned (`gotoes-testkit`,
`gotoes-client`, `gotoes-postgres` or `gotoes-authorise`; for W1 also
`gotoes-server` and `gotoes-dev-server`). The unchanged commit passes
all tests of the four crates: 276, 241, 983 and 119.

Every round-1 survivor of class (a) or (b) is now refused: F1 and F6,
L3, L4 and P3. The class (c) survivor L7 is refused too. Four new
variants of class (a) passed: W1 in `called_within`, and L8, L9 and L10
in `with_two` and `starts_with_no_sequence`. This is round 2, so the
verdict is `capped`.

## Round-1 survivors

| Variant | Now |
|---|---|
| F1: `called_within` waits at least 500 ms | refused by `forwarding::tests::given_too_few_calls_then_called_within_fails_when_its_time_has_passed` |
| F6: `called_within` waits at least 100 ms | refused by the same test |
| L3: `with_two` calls `caught_up` before its appends | refused by `contract::fault_tests::live_start_tests::starts_with_no_sequence_refuses_the_readers_position` |
| L4: `with_two` appends nothing | refused by the same test |
| L7 (class (c)): the case accepts any start but sequence 1 | refused by the same test |
| P3: a payload that does not read does not end the stream | refused by `live_stream::tests::a_buffered_payload_that_is_not_json_is_not_counted_against_the_limit` |
| F5 (bound): `called_within` caps its wait at 30 s | still passes; listed below |

## `ForwardingStore::called_within` (`gotoes-testkit/src/forwarding.rs`)

### W1. The count must be reached exactly, not at least (passed: class (a))

```diff
-        let reached = tokio::time::timeout(within, receiver.wait_for(|calls| made(calls) >= count));
+        let reached = tokio::time::timeout(within, receiver.wait_for(|calls| made(calls) == count));
```

No test caught it: 276 of 276 in `gotoes-testkit`, 345 of 345 in
`gotoes-server`, 30 of 30 in `gotoes-dev-server` passed. Every test
waits for a count that is reached exactly, never one already passed.
Class (a): `==` for `>=` is a comparison slip an author can make without
meaning to. The doc says "returns once `count` calls of `method` have
been recorded". Under W1 a caller's
`called_within(Method::AddEvent, 1, within)` panics when two calls have
already been made, or when two arrive between two wakes of the watch
receiver, which skip the value 1. A server test that waits for one
`AddEventBatch` after a retry has made two would fail.

Test needed: in `gotoes-testkit/src/forwarding/tests.rs`, a case that
makes three `add_event` calls and then waits for fewer, for example
`store.called_within(Method::AddEvent, 2, Duration::ZERO).await`, which
must return.

### W2. Sleeps for the whole wait, then checks the count once (caught)

`tokio::time::sleep(within)` and then one comparison, in place of the
`timeout` over `wait_for`. Caught by
`forwarding::tests::given_a_call_made_late_within_a_long_wait_then_called_within_returns`.

### W3. Checks the count every 10 ms (caught)

A loop of `tokio::time::sleep(Duration::from_millis(10))` within the
timeout, in place of `wait_for`. Caught by the same test, which checks
that the wait returns when the call is made.

### W4. A floor of 20 ms on the wait (passed: bound beyond every size used)

```diff
-        let reached = tokio::time::timeout(within, receiver.wait_for(|calls| made(calls) >= count));
+        let reached = tokio::time::timeout(within.max(Duration::from_millis(20)), receiver.wait_for(|calls| made(calls) >= count));
```

No test caught it. The failing-wait case runs over 50 ms and 3 s, so
any floor below 50 ms passes. The floor is below every failing wait the
tests use, and the case covers two sizes, so it does not fail the slice
(listed below). A floor of 100 ms or 500 ms is now refused.

## The live-start suite (`gotoes-testkit/src/contract/live_start.rs`)

L8, L9 and L10 let through the same store mistake: a store that resolves
`Start::LatestOfSchemaType` as it resolves `Start::LatestN(1)`, that is,
it reports the sequence before the newest event of that schema type,
looked up among the events its reader has read. PostgreSQL resolves
`LatestOfSchemaType` "at or below" a bound (`live_stream.rs:64`), so a
store author who copies the `LatestN` cursor
(`cursorBeforeLatestN`) can make this mistake. With the suite as
committed, `with_two`'s two `contract_tail_v1` events make that store
report `Some(1)`, and the case refuses it. Under each variant the store
reports `None` and the case passes. No other case checks the start
reported for `LatestOfSchemaType`.

I checked this by changing `Fault::StartAtCaughtUp` in the scratch copy
so that it reports, only for `LatestOfSchemaType("contract_tail_v1")`,
the sequence before the newest when `caught_up` ran (`None` for 0). The
committed suite refuses that fault, and
`starts_with_no_sequence_refuses_the_readers_position` passes. Under L8,
L9 and L10 the case passes, and that test fails.

### L8. `with_two` calls `caught_up` between its two appends (passed: class (a))

```diff
 async fn with_two<F: LifecycleFactory>(factory: &F) -> F::Store {
     let store = factory.store(ManualClock::default()).await;
-    for id in ["first", "second"] {
-        append(&store, tail(id)).await;
-    }
-    caught_up(factory, &store).await;
+    append(&store, tail("first")).await;
+    caught_up(factory, &store).await;
+    append(&store, tail("second")).await;
     store
 }
```

No test caught it (276 of 276). `Fault::StartAtCaughtUp` reports
`Some(1)` and is still refused. Class (a), on the round-1 reasoning for
L3: this is an ordering mistake. On a store whose reader runs on its own
task, the start is asked before the reader has reached sequence 2. A
store with the mistake above, whose reader is at 1, then reports `None`.

### L9. `with_two` appends one event (passed: class (a))

```diff
-    for id in ["first", "second"] {
-        append(&store, tail(id)).await;
-    }
+    append(&store, tail("first")).await;
     caught_up(factory, &store).await;
```

No test caught it (276 of 276). Every kit fault reports sequence 1 or
the reader's position (1 here), so all of them are still refused.
Class (a): the edit does not single out an input, and the suite then
passes a store with the mistake above (the sequence before 1 is none).

### L10. The schema-type start names a type no stored event has (passed: class (a))

```diff
-                Start::LatestOfSchemaType(<Tail as gotoes::Payload>::SCHEMA_TYPE.to_owned()),
+                Start::LatestOfSchemaType("carrier_quote_v1".to_owned()),
```

No test caught it (276 of 276). `Fault::StartAtOne(LatestOfSchemaType)`
reports 1 whatever the type, so it is still refused. Class (a): writing
the wrong literal schema type is a slip. With no event of that type, a
store with the mistake above reports `None`.

Test needed for L8, L9 and L10: a fault in `contract/faulty_tests.rs`
under which a `LatestOfSchemaType` start reports the sequence before
the newest event of that schema type, among the events the store held
when the factory's `caught_up` last ran (`None` when there is no such
sequence). Add
`refused!(starts_with_no_sequence_refuses_a_schema_type_start_resolved_as_latest_n: Plain(Fault::...), live_start::starts_with_no_sequence)`
in `contract/fault_tests/live_start_tests.rs`.

### L11. Each start left out (caught)

The round-1 results stand: each of the four starts has its own
`StartAtOne` fault, and each one is refused.

## `Historical::open` (`gotoes-client/src/stream/historical.rs`)

### C7. The opening starts the deadline in place of clearing it (caught)

`historical.interrupted = Some(Instant::now());` in place of `None`.
Caught by
`resume::given_a_first_response_quiet_for_longer_than_the_retry_deadline_then_it_is_resumed`.

### C8. The opening resets the wait to half the first wait (caught)

`historical.delay = FIRST_WAIT / 2;`. Caught by
`resume_opening::given_an_opening_that_needed_retries_then_the_first_resume_waits_the_first_wait`,
which checks the lower bound of 100 ms.

### C9. `FIRST_WAIT.min(historical.delay)` (passed: equivalent)

The wait is never below `FIRST_WAIT`, so this is the same as the
committed code.

## `LiveStream::deliver` and the limit (`gotoes-postgres`)

### P3. As round 1 (caught)

Caught by
`live_stream::tests::a_buffered_payload_that_is_not_json_is_not_counted_against_the_limit`.

### P1. As round 1, `deliver_at(seq, true)` (caught)

Caught by the same test.

### P5. Each event read counted as two, or as the whole limit (caught)

`self.count(2)` and `self.count(usize::MAX)` in `deliver_at`
(`ordered_reader/live.rs`). Both are caught by
`database_tests::live_tests::limit_tests::given_a_live_stream_from_now_with_a_limit_then_it_ends_after_that_many_appended`
and three others.

## `FilterMapError`'s equality (`gotoes-authorise/src/filter_map/error.rs`)

### E3. Equality by `Debug` text (passed: class (c))

```diff
-#[derive(Debug, Clone, PartialEq, Eq)]
+#[derive(Debug, Clone)]
 pub struct FilterMapError<E>(pub(crate) E);
+
+impl<E: fmt::Debug> PartialEq for FilterMapError<E> {
+    fn eq(&self, other: &Self) -> bool {
+        format!("{:?}", self.0) == format!("{:?}", other.0)
+    }
+}
+impl<E: fmt::Debug> Eq for FilterMapError<E> {}
```

No test caught it (119 of 119). Class (c): replacing the derive with a
hand-written comparison by text takes intent. It also changes the
bound from `E: PartialEq` to `E: Debug`, which `MAPPING.md` does not
approve.

## Class (c) variants that passed

- E3: `FilterMapError` compares the `Debug` text of the callbacks'
  errors. Test that would refuse it: in
  `gotoes-authorise/tests/public_api_steps.rs`, two failures whose
  callback errors are unequal but have the same `Debug` text (an error
  type with a hand-written `Debug` that leaves out a field) must not be
  equal.

## Variants bounded beyond every size the tests use

- F5: `called_within` caps its wait at 30 s. The tests cover waits from
  0 to 5 s. Test that would refuse it: a paused-clock case in which a
  call made at 40 s satisfies a 60 s wait.
- W4: `called_within` waits at least 20 ms (any floor below 50 ms). The
  failing-wait case runs over 50 ms and 3 s. Test that would refuse it:
  add `Duration::ZERO` to that case's waits, so that a wait of zero for
  a call not made fails at once.

## Entries for TIDY.md

1. `reviews/T22/adversary.md`, W1, class (a): `called_within` that waits
   for the count to be reached exactly (`==`) and not at least (`>=`).
   Test that would refuse it: in
   `gotoes-testkit/src/forwarding/tests.rs`, three `add_event` calls
   followed by `called_within(Method::AddEvent, 2, Duration::ZERO)`,
   which must return.
2. `reviews/T22/adversary.md`, L8, class (a): `with_two` calling
   `caught_up` between its two appends. Test that would refuse it: a
   kit fault under which a `LatestOfSchemaType` start reports the
   sequence before the newest event of that type among those the store
   held when `caught_up` last ran, with its `refused!` case for
   `live_start::starts_with_no_sequence` in
   `contract/fault_tests/live_start_tests.rs`.
3. `reviews/T22/adversary.md`, L9, class (a): `with_two` appending one
   event. Test that would refuse it: the fault and `refused!` case of
   entry 2.
4. `reviews/T22/adversary.md`, L10, class (a): `starts_with_no_sequence`
   asking for the latest of a schema type that no stored event has. Test
   that would refuse it: the fault and `refused!` case of entry 2.
