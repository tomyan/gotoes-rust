Commit: 3b39cd579caefad5e9588de51e5377f209119064
Verdict: pass

# Confirm pass at 3b39cd5 (after round 2)

Not a new round. Round 2 (below) is the last round and passed at
7bb6341ca64ce93d347a27080352ade97bc282b9. Since then the branch has
taken merge 26d5e14 (origin/main 12e0965; slice Q2 renamed the kit's
`live_start` suite to `query_start`), 422d974 (N4: the bound in
`query_start_tests::from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline`
is now `took <= NEVER_STARTED_BOUND`, 5 s, where it was `< 8 s`), and merge
3b39cd5 (origin/main 034704c, docs only).

How I ran them: a detached worktree at 3b39cd5 in the scratch
directory, its own `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=2`, each
`cargo nextest run -p gotoes-testkit -E 'test(deadline_tests::) |
test(query_start_tests::)'` under `flock` and `timeout`. Unchanged, all
30 of these tests passed. I applied each variant on its own and reverted
it before the next.

## Kit variants, re-run with Q2's names

| Variant | Edit | Result at 3b39cd5 |
|---|---|---|
| T2 | `appends.rs`: `timeout(SNAPSHOT_WAIT_BOUND, during)` to 30 s | refused, `deadline_tests::snapshot_append_refuses_a_lock` (`took 30s`) |
| N1b | the same with 2010 ms | refused, same test (`took 2.01s`) |
| T3 | `lifecycle_close.rs`: `timeout(CLOSE_WAKE_BOUND, reading)` to 30 s | refused, `store_lifecycle_runs_its_close_cases` and `blocked_read_refuses_a_stream_that_outlives_the_close` (`took 30s`) |
| T1 | the same with `DEADLINE` (5 s) | refused by both (`took 5s`) |
| N2b | the same with 1010 ms | refused by both (`took 1.01s`) |
| N4 (7 s) | `query_start.rs` `start_of`: `timeout(DEADLINE, stream.start_after())` to 7 s, message still "5s" | refused, `query_start_tests::from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline` (`took 7s`) |
| N4 (5.1 s) | the same with 5100 ms | refused, same test (`took 5.1s`) |

Q2's merge did not reopen any of them. N4, a gap on main in round 2,
is now closed by 422d974. In the kit, `start_of` in `query_start.rs` is
the only place the slice's suites wait on `start_after()`. The other
wait, in `window.rs`, came with Q2 on main and is outside this slice.

## PostgreSQL

`git diff 7bb6341 3b39cd5 -- crates/gotoes-postgres` is not empty. Every
change in it comes from Q2's merge of main (start windows, `LatestN`
start resolution moved to `store/latest_window.rs`, new read tests). None
of the files round 2 relied on changed: `append.rs`, `cancel_tests`,
`drop_tests`, the reconnect test and the checkpoint report test. In
`store/read.rs` the only change removes `start_before_latest_n`;
`read_event_by_seq` and `rows_in` are as before. So I carry forward the
results for P1 (refused by `cancel_tests`) and D1 (passes; a gap on main,
not slice-made, recorded in `TIDY.md`, "2026-12-23, slice T23", item 7),
along with round 2's notes on `drop_tests`, `checkpoint_report_tests` and
`reconnect_tests`.

## Summary of this pass

Verdict `pass`. No slice-made survivor of class (a) or (b) at 3b39cd5.
The gaps on main still open are D1 and N3 (`TIDY.md`, slice T23, item 7).
N4 is closed. No class (c) variants passed.

# Slice T23, adversary review, round 2 (at 7bb6341)

Base: c6b0e144274acb236dc3b136835f51401cb33dcd. I started this round on
2b2f3c0b71ee6cf46d929b58a317260b6c3642d3. The coordinator then moved the
target to 7bb6341, which changes only the bounds in
`crates/gotoes-testkit/src/contract/fault_tests/deadline_tests.rs`, plus
`TIDY.md` and `reviews/`. `SNAPSHOT_BOUND` is now 2 s and `CLOSE_BOUND`
1 s, both checked with `<=`. The PostgreSQL tests are the same in both
commits, so the PostgreSQL results below come from 2b2f3c0. I re-ran every
kit variant on 7bb6341.

How I ran them: in a scratch worktree with its own `CARGO_TARGET_DIR`,
`CARGO_BUILD_JOBS=2`, and each `cargo nextest run` under `flock` and
`timeout`. I ran only the tests each variant concerns. "Slice-made" means
the test at base refused the variant and the slice's test does not.
Before any variant, the unchanged tests all passed: the five paused-clock
kit tests, and the twelve PostgreSQL tests in `cancel_tests`,
`drop_tests`, the reconnect test and the checkpoint race test.

## Round 1 survivors, re-run

### P1: appends give up on a lock after 500 ms: refused

```diff
--- a/crates/gotoes-postgres/src/append.rs
+++ b/crates/gotoes-postgres/src/append.rs
@@ fn run_append_statement
             .identity_sequence_name(self.client, self.table_name)
             .await?;
+        drop(self.client.batch_execute("SET lock_timeout = '500ms'").await);
         let rows = match self
```

`cancel_tests.rs` is now the same as at base. The variant is refused by
`cancel_tests::given_a_call_blocked_on_a_lock_when_its_deadline_passes_then_it_returns_elapsed_and_the_statement_is_cancelled`:
`AddEvent returned before its deadline: Ok(Err(... 55P03 "canceling
statement due to lock timeout"))`.

### T2: the snapshot case waits 30 s under a message that says 2 s: refused

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ fn within_the_bound
-    match tokio::time::timeout(SNAPSHOT_WAIT_BOUND, during).await {
+    match tokio::time::timeout(Duration::from_secs(30), during).await {
```

Refused by `deadline_tests::snapshot_append_refuses_a_lock` (`took 30s`).

### T3: the close case waits 30 s for the wake: refused

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ fn blocked_read_woken
-        let (first, mut events) = tokio::time::timeout(CLOSE_WAKE_BOUND, reading)
+        let (first, mut events) = tokio::time::timeout(std::time::Duration::from_secs(30), reading)
```

Refused by `deadline_tests::store_lifecycle_runs_its_close_cases` and
`deadline_tests::blocked_read_refuses_a_stream_that_outlives_the_close`
(`took 30s`).

### T1: the close case waits `DEADLINE` (5 s) for the wake: refused (not slice-made; this gap was on main)

```diff
-        let (first, mut events) = tokio::time::timeout(CLOSE_WAKE_BOUND, reading)
+        let (first, mut events) = tokio::time::timeout(DEADLINE, reading)
```

Refused by both close tests (`took 5s`). This gap was on main, and the
slice now closes it.

### D1: `event_by_seq` gives up on a lock after 500 ms: passes (not slice-made, class (a), recorded in `TIDY.md`)

```diff
--- a/crates/gotoes-postgres/src/store/read.rs
+++ b/crates/gotoes-postgres/src/store/read.rs
@@ fn read_event_by_seq
-            .rows_in(
+            .rows_in_with_lock_timeout(
```

`rows_in_with_lock_timeout` is `rows_in` with
`SET lock_timeout = '500ms'` sent on the connection before the query.
`drop_tests` still passes with it (4 of 4). In round 1 it also passed at
base. Both versions give each blocked read one 300 ms `WINDOW`, so this
gap was on main. `TIDY.md`, "2026-12-23, slice T23", item 7 records it,
with the test it needs: a read blocked on a lock must still be waiting
after longer than any timeout an author might pick.

## New variants on 7bb6341

### Kit suites, against the paused-clock fault tests

The bounds are now exact: on the paused clock a case takes exactly its
timer waits, so `took` equals the bound the message names.

| Variant | Diff (one line) | Result at 7bb6341 | Result at base |
|---|---|---|---|
| N1 | `appends.rs`: `timeout(SNAPSHOT_WAIT_BOUND, during)` to `timeout(Duration::from_millis(2900), during)` | refused, `snapshot_append_refuses_a_lock` (`took 2.9s`) | passed (2.91 s, real time) |
| N1b | the same with 2010 ms | refused (`took 2.01s`) | not run; it passes as N1 does |
| N2 | `lifecycle_close.rs`: `timeout(CLOSE_WAKE_BOUND, reading)` to `timeout(Duration::from_millis(1900), reading)` | refused by both close tests (`took 1.9s`) | passed (1.91 s, real time) |
| N2b | the same with 1010 ms | refused by both (`took 1.01s`) | not run; it passes as N2 does |
| N3 | `appends.rs`: the snapshot wait 100 ms, message still 2 s | **passes** (all four `snapshot` tests) | **passes** |
| N4 | `live_start.rs` `start_of`: `timeout(DEADLINE, ...)` to `timeout(Duration::from_secs(7), ...)`, message still 5 s | **passes** `from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline` | **passes** (7.01 s, marked slow) |

N1 and N2 passed the bounds at 2b2f3c0 (3 s and 2 s) and at base.
7bb6341's exact bounds refuse them, so for these variants the slice's
tests are now stronger than the base's.

N3 and N4 are not slice-made: each passes at base as well. I report them
here as gaps on main:

- N3 (class (a), not slice-made). The case waits less than its message
  says, so the kit would refuse a correct store whose append made during
  a snapshot takes between 100 ms and 2 s. No test sets a lower bound on
  the wait: the only store the kit's tests keep is the memory store, and
  its appends return at once. Test needed (not for this slice): keep a
  store whose append made while the builder runs returns after most of
  `SNAPSHOT_WAIT_BOUND` (for example 1.5 s, on the paused clock). The same
  holds for `CLOSE_WAKE_BOUND`.
- N4 (class (a), not slice-made). `NEVER_STARTED_BOUND` is 8 s at base and
  in the slice. A start deadline of up to 8 s passes, under a message that
  says 5 s. On the paused clock `took` is exact, so the bound could be
  `DEADLINE` checked with `<=`, as 7bb6341 does for the other three.
  Test needed: `took <= DEADLINE` in
  `from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline`.
  The slice did not weaken this test: at base the same 8 s bound was read
  in real time.

The runtime changed from two worker threads to one paused thread. Any
difference this makes would make the fault tests stricter, not weaker. A
case that blocks its thread hangs on the single-thread runtime, so
nextest stops it. A case that fails for another reason, for example at a
deadline reached early, is refused by `failed_for`, which checks the
failure's case and reason.

### PostgreSQL tests

- `drop_tests` (three reads in one window at once). I looked for a read
  that does not wait on the lock but would now pass because it queues
  behind another read. The three reads use three of the pool's four
  connections. A read that does not touch the locked table returns
  inside the window and is refused, as at base. Only a store-wide lock
  that puts `wait_for_sequence` behind `event_by_seq` would get through.
  That takes two deliberate changes (class (c) by construction). I did
  not build it. D1 above is the gap both versions share.
- `checkpoint_report_tests` (one 50 ms wait after the last failed start).
  Each failed start's handler is still observed, with its store held, at
  least 50 ms after the start failed. Every start except the last gets
  longer. `Kept` only adds entries. So the new test sees every report the
  old one saw, and more. A report sent only when the store is dropped is
  not seen by either version, as in round 1. I found no variant that
  passes the new test and fails the old.
- `reconnect_tests` (`attempt_recovers`, `asked_back_offs`). The test
  returns `true` only when the health is `Ok`, as the old `polled` did.
  It can only stop looking sooner. Anything that passes it passes the
  old test, so it lets no wrong implementation through. It can only fail
  more often.

## Class (c) variants that passed

None built. The store-wide read lock described under `drop_tests` would
be class (c). The test that would refuse it: one read at a time, each
given its own window, as at base.

## Summary

Verdict `pass` (round 2). No slice-made variant of class (a) or (b)
survives on 7bb6341:

- P1, T1, T2 and T3 are now refused.
- So are the near-bound variants N1 and N2, which the bounds at 2b2f3c0
  let through.

Gaps on main that the slice did not make, reported and not counted
against it:

- D1, `event_by_seq` with a 500 ms lock timeout (already in `TIDY.md`,
  item 7).
- N3, a suite wait shorter than its message says.
- N4, a live start deadline of up to 8 s under a 5 s message, which a
  `took <= DEADLINE` check would refuse.
