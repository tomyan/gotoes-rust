Commit: 61d5fbe430f5a9679658a4c4a2d11230d2ad10d1
Verdict: pass

# Test-adversary review of slice LS1

# Re-check at 61d5fbe430f5a9679658a4c4a2d11230d2ad10d1 (not a new round; verdict: pass)

61d5fbe merges origin/main into slice-LS1. Outside `reviews/`,
`git diff c6aaec6 61d5fbe` changes only `PLAN.md` (decision 112, 2 lines)
and adds `skills/gotoes/SKILL.md` and `skills/gotoes/reference.md`.
Nothing changes under `crates/`: the tree hash of `crates/` is the same
at both commits (`git rev-parse c6aaec6:crates 61d5fbe:crates`). Nothing
changes in `Cargo.toml`, `Cargo.lock`, `scripts/` or `clippy.toml`
either. No library code and no test changed, so round 2's result holds
unchanged, and I did not re-run the attempts.

# Round 2, at c6aaec6bb5870ac29b8234ce0fd0d72891ac2fec (verdict: pass)

Fixes reviewed: `git diff 6eef7d0 c6aaec6`. The library code is unchanged
but for a doc comment on `EraseExpired::erase_expired`; the change is new
tests in `gotoes-localstore` and a test fixture (`store_with_markers`) in
both stores. Each attempt was built in a scratch worktree with its own
`CARGO_TARGET_DIR` and run with
`cargo nextest run -p gotoes-localstore -p gotoes-memorystore -p gotoes-sqlite -p gotoes-testkit --all-targets --no-fail-fast`
(833 tests; all pass on the unchanged commit).

## Round-1 survivors, re-run against the new tests

Each round-1 diff (below, under Round 1) was applied unchanged.

| Survivor | Now refused by |
|---|---|
| S1 (a): `Subscribers::wake` returns after the first wake | `live::tests::given_waiting_streams_when_events_are_appended_then_only_those_that_select_one_are_woken`. Two of its three streams select the append, so whatever order the map gives, one of them goes unwoken and the test fails every run. |
| S2 (b): `close_all` wakes before it marks closed | `live::tests::given_a_waiting_stream_when_all_are_closed_then_it_is_closed_before_it_is_woken`. Deterministic: the waker reads the closed flag when it is woken. |
| S3 (b): `wait_with` after the closed check | `live::tests::given_a_closed_stream_when_polled_then_the_poll_s_waker_is_kept` |
| S4 (b): next due time computed before the run | `lifecycle::tests::given_a_run_lasting_past_whole_intervals_then_one_run_follows_at_once` |
| S4's other form, `due += INTERVAL` | the same test (sleeps `[INTERVAL, 0, 0, 0, INTERVAL / 2]`) |
| C1 (c): `close` drops the loop's handle without aborting | still passes, as expected; class (c), see below |

## New attempts

### N1 (c): the waker is woken while its lock is held

```diff
--- a/crates/gotoes-localstore/src/live.rs
+++ b/crates/gotoes-localstore/src/live.rs
     fn wake(&self) {
-        let waker = lock(&self.waker).take();
-        if let Some(waker) = waker {
+        if let Some(waker) = lock(&self.waker).take() {
             waker.wake();
         }
```

Every test passes. In edition 2024 the guard made in the `if let`
condition lives through the body, so `Waker::wake` runs under the
registration's waker lock. The only waker that sees a difference is one
whose `wake` polls the same stream on the same thread before it returns.
That poll's `wait_with` then deadlocks on the lock it already holds.
Neither store supports such a waker even without the change: both call
`Subscribers::wake` while holding the lock the read takes (the memory
store's state write lock, the SQLite store's connection), so a waker of
that kind already deadlocks on the first append. The difference shows
only for a close, and only with a waker that neither store can serve, so
I class it (c): no executor in realistic use wakes like that, and the
behaviour is otherwise the same. A test that would refuse it: in
`live/tests.rs`, a waker whose `wake` calls
`registration.wait_with(..)` (as an inline poll would), then
`close_all`, run under a deadline.

### N2 (c): the SQLite live read's lower bound `or` in place of `max`

```diff
--- a/crates/gotoes-sqlite/src/live.rs
+++ b/crates/gotoes-sqlite/src/live.rs
-            after: after.max(self.start),
+            after: after.or(self.start),
```

Every test passes, and the two are equivalent. `ResolvedStart::position`
is `None` unless the start is `Now` or `LatestN`, and for those two it
equals `start_after`. Once the stream has delivered an event, its
position is at or above the start. So `after` is never `Some` and below
`start`, and the bound is the same either way. The selection also
refuses every event up to the start.

### Read and judged covered or equivalent without a run

- `wait_with` always replacing the waker, without `clone_from`: equivalent.
- `wake` selecting at the event's own time rather than `now`: equivalent,
  because an appended event's time is the append's `now`.
- `run_if_started` testing `!= Closed` for `== Started`: equivalent,
  because the loop exists only after `start`.
- The memory store waking from one event before the batch: an extra wake,
  which a poll answers with `Pending`. Not wrong.
- Spawning on `tokio::spawn` for `runtime.spawn`: equivalent.

## Class (c) variants that passed (both rounds)

- C1 (round 1): `Lifecycle::close` drops the loop's handle without
  aborting it. No run follows the close; the task lives up to one
  interval longer. A test that would refuse it: after `close`, the
  runtime's `metrics().num_alive_tasks()` reaches 0 within the deadline
  without the clock moving.
- N1: the waker is woken under its lock. Only an inline-polling waker
  sees it, and neither store can serve one. A test that would refuse it
  is given above.
- N2: SQLite's `after.or(self.start)` is equivalent to the `max`.

No class (a) or (b) variant survives round 2.

# Round 1, at 6eef7d0d1140a5df2e4ca4b05b7ff7f8efa69a00 (verdict: fail)

Base cd6d916. Each attempt was built in a scratch worktree with its own
`CARGO_TARGET_DIR` and run with
`cargo nextest run -p gotoes-localstore -p gotoes-memorystore -p gotoes-sqlite -p gotoes-testkit --all-targets --no-fail-fast`
(829 tests; all pass on the unchanged commit).

Classes: (a) a wrong behaviour a caller could see; (b) wrong only at an
edge (overflow, panic, a race window, a stall); (c) equivalent or not
wrong.

### Survivors of class (a) or (b)

#### S1 (a): an append wakes only the first waiting stream that selects it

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

#### S2 (b): close marks a stream closed after waking it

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

#### S3 (b): a poll keeps its waker after the closed check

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

#### S4 (b): the erasure loop computes its next due time before the run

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

### Class (c) variants that passed

#### C1: close drops the loop's handle without aborting it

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

### Attempts that were caught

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

### Tests needed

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
