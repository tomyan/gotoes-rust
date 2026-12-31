Commit: 6eef7d0d1140a5df2e4ca4b05b7ff7f8efa69a00
Verdict: fail

# Test-adversary review of slice LS1, round 1

Base cd6d916. Each attempt was built in a scratch worktree with its own
`CARGO_TARGET_DIR` and run with
`cargo nextest run -p gotoes-localstore -p gotoes-memorystore -p gotoes-sqlite -p gotoes-testkit --all-targets --no-fail-fast`
(829 tests; all pass on the unchanged commit).

Classes: (a) a wrong behaviour a caller could see; (b) wrong only at an
edge (overflow, panic, a race window, a stall); (c) equivalent or not
wrong.

## Survivors of class (a) or (b)

### S1 (a): an append wakes only the first waiting stream that selects it

```diff
--- a/crates/gotoes-localstore/src/live.rs
+++ b/crates/gotoes-localstore/src/live.rs
@@ -109,6 +109,7 @@ impl Subscribers {
                 .any(|event| registration.selection.accepts(&event.metadata, now))
             {
                 registration.wake();
+                return;
             }
         }
     }
```

The same fault, written carelessly, is `registered.values().find(..)` in
place of the loop. Every test passes. With two live streams waiting on
the same namespace, an append wakes one; the other stays pending until
some later append wakes it, so a subscriber stops receiving events. No
test has two streams waiting that both select one append: the localstore
test
`given_waiting_streams_when_events_are_appended_then_only_those_that_select_one_are_woken`
has one selecting stream and one not, and the store and contract suites
poll after the append or with one stream.

Test needed: in `crates/gotoes-localstore/src/live/tests.rs`, extend that
test (or add one) with two waiting streams that both select `quotes`,
and assert that `subscribers.wake` wakes each of them once. A store-level
counterpart (two live queries on one store, both blocked in `next`, one
append, both receive it within the wake bound) belongs in the testkit
live contract.

### S2 (b): close marks a stream closed after waking it

```diff
--- a/crates/gotoes-localstore/src/live.rs
+++ b/crates/gotoes-localstore/src/live.rs
@@ -117,8 +117,8 @@ impl Subscribers {
     pub fn close_all(&self) {
         for (_, registration) in self.registry().registered.drain() {
-            registration.closed.store(true, Ordering::SeqCst);
             registration.wake();
+            registration.closed.store(true, Ordering::SeqCst);
         }
     }
```

A woken task that polls on another thread between the wake and the store
sees the stream open, reads, keeps a new waker and waits; no further wake
comes, so the stream hangs after the store is closed. Caught in 1 of 8
runs, by `gotoes-testkit::memory_store
the_memory_store_keeps_the_store_lifecycle_contract` ("the blocked read
was not woken within 1s"); the other 7 runs passed. The suite does not
refuse it reliably.

Test needed (deterministic): in `crates/gotoes-localstore/src/live/tests.rs`,
hold the stream in an `Arc<Mutex<_>>`, poll it pending with a waker whose
`wake` locks the stream and records `start_after()` (or a poll); call
`close_all` and assert that what the waker saw at its wake was
`Error::StreamClosed`. That is, a stream must be closed by the time it is
woken.

### S3 (b): a poll keeps its waker after the closed check

```diff
--- a/crates/gotoes-localstore/src/live/read.rs
+++ b/crates/gotoes-localstore/src/live/read.rs
@@ -82,10 +82,10 @@ impl<R: LiveSource> LiveRead<R> {
         let registration = &self.subscription.registration;
-        registration.wait_with(context.waker());
         if registration.closed.load(Ordering::SeqCst) {
             return Poll::Ready(Err(Error::StreamClosed));
         }
+        registration.wait_with(context.waker());
```

A close that lands between the closed check and `wait_with` wakes
nothing, and the poll then waits for ever (the code's own comment says
why the waker comes first). Every test passes: the race test
`given_a_poll_past_its_closed_check_when_the_store_is_closed_then_the_reader_is_woken_or_told`
gates the poll inside `next_event`, after `wait_with` in both orders, so
it cannot see this window. Moving `wait_with` after the read
(`Ok(None)` branch) is caught by that test in both stores.

Test needed: the window has no hook a gate can sit on, so a stress test:
many rounds of a poll on one thread and `close_all` on another (as
`given_a_reader_waiting_when_a_writer_appends_on_another_thread_then_every_round_delivers`
does for appends), each round asserting the poll was told
`StreamClosed` or its waker was woken. Alternatively a hook-free check:
assert in a unit test that a poll whose registration is closed has still
replaced the held waker (the waker of a closed-refused poll is the one
held afterwards), which pins the order.

### S4 (b): the erasure loop computes its next due time before the run

```diff
--- a/crates/gotoes-localstore/src/lifecycle.rs
+++ b/crates/gotoes-localstore/src/lifecycle.rs
@@ -159,11 +159,11 @@ async fn erase_expired_every_interval<S: EraseExpired>(
         let Some(store) = store.upgrade() else {
             return;
         };
+        let clock = store.clock();
+        due = next_due(due, clock.instant());
         if !run_if_started(store.as_ref()) {
             return;
         }
-        let clock = store.clock();
-        due = next_due(due, clock.instant());
         wait = clock.sleep(due.saturating_duration_since(clock.instant()));
     }
 }
```

Every test passes. After a run that lasts past whole intervals the loop
runs again at once more than once, where the documented rule (Go's
ticker) is one run at once and then the next whole interval. The related
`due += INTERVAL;` in place of the `next_due` call also passes every test;
it differs after any stall of more than one interval (a paused VM or a
long run), giving one run at once per missed interval. That form leaves
`next_due` used only by tests, which clippy's `dead_code` under
`-D warnings` refuses in `scripts/check`, but nextest does not. The loop
tests only ever wake on time or half an interval late, where all three
forms agree; `next_due` itself is unit-tested, not its use.

Test needed: in `crates/gotoes-localstore/src/lifecycle/tests.rs`, a fake
whose first `erase_expired` advances the `ManualClock` by 3.5 intervals
(and a second case where the test advances the clock by 3.5 intervals at
once); assert two runs before the next interval and
`requested_sleeps() == [INTERVAL, 0, INTERVAL / 2]` (the zero being the
immediate run).

## Class (c) variants that passed

### C1: close drops the loop's handle without aborting it

```diff
-        if let Some(erasure) = self.erasure.take() {
-            erasure.abort();
-        }
+        drop(self.erasure.take());
```

Every test passes. The loop wakes at its next due time, finds the
lifecycle closed in `run_if_started` and ends without a run, so no
erasure runs after close; the only difference is a task that lives up to
one interval longer. Not a result a caller sees. A test that would refuse
it: after `close`, the runtime's `metrics().num_alive_tasks()` reaches 0
within the deadline without the clock moving.

## Attempts that were caught

| Attempt | Change | Caught by |
|---|---|---|
| M1 | stored duplicate compared with the batch-as-written data, not the patched data | `append::seq_ref_tests::given_a_stored_referencing_event_retried_where_its_position_equals_its_stored_reference_then_it_conflicts` (both stores) |
| M3 | a closed-stream refusal counts towards the live limit (`!matches!(item, Err(Error::Store(_)))` for `item.is_ok()`) | `limit_tests::given_a_live_read_with_a_limit_when_closed_then_every_poll_is_closed` (both stores) |
| M34 | `wait_with` moved to the `Ok(None)` branch, after the closed check and the read | `live::race_tests::given_a_poll_past_its_closed_check_when_the_store_is_closed_then_the_reader_is_woken_or_told` (both stores) |
| M40 | memory store's `StoredKeys` reports `seq: None` | many, among them `append::idempotency_tests::given_an_identical_key_and_content_when_retried_then_it_already_exists_at_the_original_sequence` and the testkit fault contract |
| M45 | `Error::Store`'s source is the store's error itself, not its source | `error::tests::given_a_stores_own_failure_then_its_text_and_source_are_the_failures` |
| M53 | default owner `"owner"` for `"default"` | `append::tests::given_parameters_without_owner_namespace_or_id_when_appended_then_the_defaults_are_stored` (both stores), localstore append tests |
| M61 | `seq_refs_as_written` given a fixed position, not the event's | many across the stores and testkit |

Read and judged covered without a run (each has a test that asserts the
exact value the change would alter): online boundary `>=` for `>`
(event at `opened_at` asserted offline); `close_all` without drain or
without wake; a wake that clones rather than takes the waker; the
registration id not incremented; batch-earlier check before the stored
check; batch duplicate carrying a sequence; `next_seq` saturating or off
by one at `i64::MAX`; `start` setting the phase before the runtime check;
`run_if_started` without its phase check; the loop not returning on a
dropped store; `next_due` rounding up; `Started::of` dropping the time or
the window; a closed live stream's `QueryStart` answering `Ok`; the
historical and limited live streams not reaching `Ended`.

## Tests needed

1. S1: two waiting streams that both select one append are each woken
   (`crates/gotoes-localstore/src/live/tests.rs`, and a store-level live
   contract case).
2. S2: a stream is already closed when `close_all` wakes it (waker that
   inspects the stream at its wake).
3. S3: a poll keeps its waker before the closed check (stress test of
   poll against close on two threads, or an assertion on the held waker
   after a closed-refused poll).
4. S4: after a run or a stall past whole intervals, one run follows at
   once and the next wait ends at the next whole interval
   (`requested_sleeps() == [INTERVAL, 0, INTERVAL / 2]`).
