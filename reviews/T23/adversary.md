Commit: 78f69a57b4079e7e07967f32cf26d04646ccb1c5
Verdict: fail

# Slice T23, adversary review, round 1

Base: c6b0e144274acb236dc3b136835f51401cb33dcd. The slice changes only
tests. For each changed test I wrote wrong versions of the library code
(or, in the kit, of the suite case) that the test covers. I ran each one
against the slice's tests and against the base commit's versions of the
same tests, in a scratch worktree with its own target directory.
`cargo nextest run` ran under `flock` and `timeout`. "Slice-made" means
the base test refused the variant and the slice's test does not.

## Variants that passed

### P1: appends give up on a lock after 500 ms (slice-made, class (a))

```diff
--- a/crates/gotoes-postgres/src/append.rs
+++ b/crates/gotoes-postgres/src/append.rs
@@ fn run_append_statement
             .identity_sequence_name(self.client, self.table_name)
             .await?;
+        drop(self.client.batch_execute("SET lock_timeout = '500ms'").await);
         let rows = match self
             .query_append_statement(&prepared, &sequence_name, now())
```

- Slice: the whole `gotoes-postgres` suite passes (983 of 983).
- Base: refused by
  `cancel_tests::given_a_call_blocked_on_a_lock_when_its_deadline_passes_then_it_returns_elapsed_and_the_statement_is_cancelled`
  with `AddEventBatch returned before its deadline:
  Ok(Err(... 55P03 "canceling statement due to lock timeout"))`.
- Why: the old test let the call run for 1 s, so an append that gave up on
  the lock within that second returned and the test refused it. The new
  `until_its_lock_wait` drops the call as soon as `pg_stat_activity` shows
  it waiting (polled every 10 ms), so the deadline test now checks the
  same thing as the `cancel` test beside it. No other test holds an append
  on a lock for any length of time.
- Class (a): an author can make this mistake without meaning to (a lock
  timeout on writes, or the gap marker's `lock_timeout` set with `SET`
  where `SET LOCAL` is needed, so that it stays on the pooled
  connection). Applications would see different results: an append queued
  behind a schema apply or a long transaction fails after 500 ms, where Go
  waits.
- Test needed: an append blocked on a lock must still be waiting, and must
  not have returned, after a set time (the old 1 s, or `WINDOW`) once it
  is seen waiting. Add that to the deadline test (for example, after
  `await_lock_wait` resolves, give the call `WINDOW` more before dropping
  it), or write it as a test of its own. The drop at the lock wait can stay
  for the cancel check.

### T2/T3: a suite case whose wait is far longer than its message says (slice-made, class (a))

```diff
--- a/crates/gotoes-testkit/src/contract/appends.rs
+++ b/crates/gotoes-testkit/src/contract/appends.rs
@@ fn within_the_bound
-    match tokio::time::timeout(SNAPSHOT_WAIT_BOUND, during).await {
+    match tokio::time::timeout(Duration::from_secs(30), during).await {
```

```diff
--- a/crates/gotoes-testkit/src/contract/lifecycle_close.rs
+++ b/crates/gotoes-testkit/src/contract/lifecycle_close.rs
@@ fn blocked_read_woken
-        let (first, mut events) = tokio::time::timeout(CLOSE_WAKE_BOUND, reading)
+        let (first, mut events) = tokio::time::timeout(std::time::Duration::from_secs(30), reading)
```

- Slice: `deadline_tests::snapshot_append_refuses_a_lock`,
  `deadline_tests::store_lifecycle_runs_its_close_cases` and
  `deadline_tests::blocked_read_refuses_a_stream_that_outlives_the_close`
  all pass. The 30 s wait takes no real time on the paused clock, and the
  message still names 2 s and 1 s.
- Base: `snapshot_append_refuses_a_lock`,
  `blocked_read_refuses_a_stream_that_outlives_the_close` and
  `store_lifecycle_runs_its_close_cases` hit nextest's 10 s timeout.
- Why: the slice moves these three tests to the paused clock, but they
  read the `took` the helper returns and never check it. The other two
  tests on that clock, `streamed_reports_a_writer_whose_append_never_returns`
  and `from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline`,
  do check it. I tried the same mistake on those two (a 3 s join in
  `streamed.rs`, a 30 s start deadline in `live_start.rs`), and both were
  refused (`took 5s`, `took 30s`).
- Class (a): a wait that no longer matches its message is an easy slip.
  With it, the kit passes a store whose blocked read is woken, or whose
  append made while a snapshot builder runs returns, 10 to 30 s late, when
  the case's own text says 1 s or 2 s. Stores run the kit, so their results
  change.
- Test needed: in each of the three tests, assert
  `took < bound + slack` on the paused clock, as the other two do. For
  example, `took < SNAPSHOT_WAIT_BOUND + 1 s` for the snapshot test, and
  `took` under `CLOSE_WAKE_BOUND` plus the case's other waits for the
  two close tests. At base, these bounds were checked only as a side effect
  of nextest's 10 s kill.

### T1: the close case waits `DEADLINE` (5 s) for the wake (not slice-made, class (a))

```diff
-        let (first, mut events) = tokio::time::timeout(CLOSE_WAKE_BOUND, reading)
+        let (first, mut events) = tokio::time::timeout(DEADLINE, reading)
```

This passes at the slice and at base (at base the two refused tests take
about 5 s and are marked slow). The slice did not open this gap; the
`took` bounds asked for above for T2/T3 would also close it.

### D1: `event_by_seq` gives up on a lock after 500 ms (not slice-made, class (a))

```diff
--- a/crates/gotoes-postgres/src/store/read.rs
+++ b/crates/gotoes-postgres/src/store/read.rs
@@ fn read_event_by_seq
-            .rows_in(
+            .rows_in_with_lock_timeout(
```

(`rows_in_with_lock_timeout` is `rows_in` with
`SET lock_timeout = '500ms'` sent on the connection before the query.)

This passes the whole suite at the slice, and `read_tests::drop_tests`
at base. Both versions give each read one 300 ms `WINDOW`, so a read that
gives up between 300 ms and any later time passes both. The slice's
concurrent window leaves this as it was. Applying the same timeout to
every read in `rows_in` is refused by an unchanged test
(`health_tests::given_a_writable_stores_reader_waiting_in_its_fill_then_the_hole_is_tracked_while_it_waits_and_reported_after_thirty_seconds`).
Test needed (not for this slice): a read blocked on a lock must still be
waiting after longer than any timeout an author might pick.

## Variants refused

- K1, `streamed.rs`: the writer's join waits 3 s rather than
  `ITEM_DEADLINE`. Refused by
  `deadline_tests::streamed_reports_a_writer_whose_append_never_returns`
  (`took 5s`).
- K2, `live_start.rs`: `start_of` waits 30 s rather than `DEADLINE`.
  Refused by
  `live_start_tests::from_now_on_an_empty_store_fails_a_start_that_never_comes_at_its_deadline`
  (`took 30s`).
- Changing `SNAPSHOT_WAIT_BOUND` or `CLOSE_WAKE_BOUND` themselves changes
  the message, and `failed_for` checks the message, so these are refused.
  At base, `refused!` checked only that the case failed, so the new tests
  are stronger here. The same `failed_for` check refuses a case that fails
  for another reason at a deadline reached early.

## Changed tests checked by reading, not by a variant

- `reconnect_tests` (`attempt_recovers`): it returns true only when the
  health is `Ok`. It stops looking at the same point the old 2 s `polled`
  did, or earlier. Anything that passes the new test passes the old one,
  so it cannot let a wrong implementation through that the old test
  refused. It can only fail more often.
- `checkpoint_report_tests` (close racing start): every failed start now
  gets at least 50 ms with its store held, and every one but the last gets
  more. That is at least what the old per-start 50 ms gave, so it is as
  strong or stronger. A report sent only when the store is dropped was
  not seen by either version.
- `read_tests::drop_tests`: the three reads together get one window, each
  read on its own connection. Each read still gets 300 ms. See D1 for the
  gap both versions share.

## Class (c) variants that passed

None.

## Summary

Verdict `fail` (round 1). Two slice-made class (a) gaps survive:

1. P1. Needed: a test that an append blocked on a lock is still waiting a
   set time after it is first seen waiting (in the deadline test in
   `cancel_tests.rs`).
2. T2/T3. Needed: a `took` bound in `deadline_tests::snapshot_append_refuses_a_lock`,
   `deadline_tests::store_lifecycle_runs_its_close_cases` and
   `deadline_tests::blocked_read_refuses_a_stream_that_outlives_the_close`.

T1 and D1 are class (a) gaps the slice did not make. They are reported
here and do not count against the slice.
