Commit: ad2fbbeb8ab5492d4a1abe158e07dd0451c1997b
Verdict: capped

# E8 test-adversary review, round 2 (the last)

Round 1 reviewed 5ba298b8816a4b6a7148bfc724ecc84885630d0f and failed it. Commit ad2fbbe adds `src/database_tests/live_tests/deferred_start_tests.rs` and a case in `src/endpoint/tests.rs`; the library code has not changed since 5ba298b. Each variant was applied to a scratch worktree of ad2fbbe, and `timeout 300 cargo nextest run -p gotoes-postgres --no-fail-fast` was run with that worktree's own target directory and `CARGO_BUILD_JOBS=4`. The unmodified commit passes all 933 tests.

## Round 1 survivors, re-run

| Variant | Round 2 result |
|---|---|
| V1 reconnect drops the refusal of writes | caught by `deferred_start_tests::given_a_primary_that_comes_back_read_only_then_writes_refused_names_it` |
| V2 deferred start gives up after its first failed step | caught by `deferred_start_tests::given_a_deferred_start_whose_watermark_load_fails_then_it_is_retried_after_the_back_off` |
| V3 the ready wait ignores a reader that ended | caught by `deferred_start_tests::given_a_deferred_start_that_fails_unrecoverably_then_a_waiting_stream_yields_the_readers_failure` |
| V4 the ready wait does not end on `close` | caught by `deferred_start_tests::given_a_stream_waiting_for_a_reader_not_ready_when_the_store_closes_then_it_ends` |
| V5 `adopt` keeps a task on a closed store | survived; class (b) |
| V9 drop of the store leaves the check in flight | caught by `deferred_start_tests::given_a_check_that_gets_no_reply_when_the_store_is_dropped_then_its_connection_closes` |
| V10 `close` leaves the check in flight | survived; no change an application can see (not counted) |
| V11 a pool time-out is not taken as unreachable | caught by `endpoint::tests::given_the_pools_time_out_then_the_endpoint_is_unreachable` |
| V15 an open bound that did not load is ignored | caught by `deferred_start_tests::given_the_reader_still_starting_when_the_bounds_load_fails_then_the_stream_yields_it` |
| V14 deferred start does not end the delivery problem | survived; no change an application can see (not counted) |

The diffs of V1 to V15 are unchanged from round 1. Round 1's report gave them in full; it is in this file's history at commit ad2fbbe.

## New variants tried in round 2

### N1: a failed deferred step retried at once, with no report and no back-off (caught)

```diff
--- a/crates/gotoes-postgres/src/store/run.rs
+++ b/crates/gotoes-postgres/src/store/run.rs
-            let handled = self.handle_read_failure(&deferred, &mut problems, failed);
-            if handled.await.is_break() {
-                return None;
-            }
+            let _ = (&deferred, &mut problems, failed);
+            continue;
```

Caught by `deferred_start_tests::given_a_deferred_start_that_fails_unrecoverably_then_a_waiting_stream_yields_the_readers_failure` and `deferred_start_tests::given_a_deferred_start_whose_watermark_load_fails_then_it_is_retried_after_the_back_off`.

### N2: the ready wait not woken when the reader ends (caught)

```diff
--- a/crates/gotoes-postgres/src/shared_reader.rs
+++ b/crates/gotoes-postgres/src/shared_reader.rs
-                _ = moved.changed() => {}
+                _ = std::future::pending::<()>() => { let _ = &mut moved; }
```

Caught by `deferred_start_tests::given_a_deferred_start_that_fails_unrecoverably_then_a_waiting_stream_yields_the_readers_failure`.

## Survivor of class (a) or (b)

### V5: `adopt` keeps a task on a closed store (class b)

```diff
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -128,12 +128,7 @@ impl Live {
     /// `start`, as the `LISTEN` connection of a deferred start. Go:
     /// `goWorker` from a worker.
     pub(super) fn adopt(&self, task: JoinHandle<()>) {
-        let stage = locked(&self.stage);
-        if matches!(*stage, Stage::Closed(_)) {
-            task.abort();
-        } else {
-            locked(&self.tasks).push(task);
-        }
+        locked(&self.tasks).push(task);
     }
 
     /// Tracks `reader`, so that an erasure from now on removes what it
```

No test failed. The branch that aborts the task is reached only when `close` runs during the single poll in which `start_when_reachable` goes from `open_listener` returning to `adopt`. There is no `await` between the two, so the window is one poll of a task on another worker thread. With this variant, the deferred start's `LISTEN` task in that case is never aborted or awaited. Its connection stays open after `close`, and after the store is dropped, because the task does not hold the store.

The outcome can be seen: a `LISTEN` backend stays in `pg_stat_activity`. The inputs, close at that one poll, are outside any realistic use. A mistake an author could make without meaning to is (b) and not (c), so it is class (b). A deterministic test would need a hook in library code to stop the task between the two points, and `CLAUDE.md` forbids such hooks. A test that repeats "refuse at start, let through, `close` as the deferred start opens its `LISTEN`" many times and counts `LISTEN` backends after each close would refuse it only with some probability.

## Survived with no change an application can see (not counted)

### V10: `close` leaves the check in flight, the store still held

```diff
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -237,7 +237,7 @@ impl<S, C> Store<S, C> {
     /// As [`PostgresStore::close`](crate::PostgresStore::close).
     pub(crate) async fn close(&self) {
         let tasks = self.parts.shared.live.close();
-        self.parts.shared.endpoint.close_checks();
+        let _ = &self.parts.shared.endpoint;
         self.health()
             .close((self.parts.read_clock)(&self.parts.clock));
         for task in tasks {
```

No test failed. `close` aborts the reconnect task, whose receiver is then dropped, so a check that later completes marks nothing up and records nothing. The check left running holds one pool connection busy until its silent server's connection ends. The aborted check's connection would instead go back to the pool, which recycles it at its next use. Dropping the store afterwards runs `CloseOnDrop`, which still calls `close_checks` (V9's test covers that path).

While the store is held, the only difference is the pool's occupancy, which no public call reports. A test holding its own clone of the pool could see it through `Pool::status()`, but that is not an outcome an application meets. I agree with the coordinator that there is no outcome a test of the public behaviour can see.

### V14: the deferred start does not end the delivery problem

```diff
--- a/crates/gotoes-postgres/src/store/run.rs
+++ b/crates/gotoes-postgres/src/store/run.rs
@@ -99,8 +99,6 @@ where
         }
         reader.mark_ready();
         reader.wake_streams();
-        self.health()
-            .problem_ended(ProblemKind::Delivery, self.timestamp());
         let running = Running {
             reader,
             wake: &wake,
```

No test failed. The first successful advance of `run` ends the `Delivery` problem right after, so the difference lasts at most one advance.

## Class (c) variants that passed

None.

## Entries for TIDY.md

- `reviews/E8/adversary.md`, V5, class (b): `Live::adopt` (`src/store/lifecycle.rs`) pushing the deferred start's `LISTEN` task without checking for a closed store passes every test. The closed branch is reached only when `close` runs in the single poll between `open_listener` returning and `adopt`. A test that refuses it would `close` a store as its deferred start opens its `LISTEN` connection, repeated until the window is hit, and assert after each close that no `LISTEN` backend on the table remains. It can be made deterministic only with a hook that library code may not carry.
