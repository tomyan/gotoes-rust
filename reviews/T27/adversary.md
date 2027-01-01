Commit: 63024c1e68cb304dd0484ff2f74db4668785e739
Verdict: pass

# Slice T27, test adversary, round 1

Base 71885f7a. The slice changes no library code. The question is whether
the changed tests accept a wrong library that the tests at 71885f7a would
have refused. Work done in a scratch worktree at 63024c1e with its own
`CARGO_TARGET_DIR`. To run an old test against a mutant, I checked out the
71885f7a versions of the test files over the mutant. The worktree has been
removed.

## 1. `buffer::tests` payload helper (gotoes-postgres)

The new helper copies a rotated alphabet a cycle at a time. The old one
built each byte from `(first + index % 26) % 26`. I compiled both side by
side and compared them for `seq` in -60..60 plus `i64::MIN`, `i64::MIN + 1`
and `i64::MAX`, with `size` in 0..200 plus 1000, 4097 and 65537. They give
identical output in every case. The helper builds test input only, and it
has not changed, so no library implementation is accepted now that was
refused before. All 58 `buffer::tests` pass.

No wrong implementation is possible here.

## 2. SQLite `given_erasure_overdue_when_a_failed_run_finds_nothing_due_then_it_clears_at_that_run`

The test now sets the store's connection's busy timeout to zero before the
failed run. As a result it no longer uses the store's own busy timeout,
which is 1 s. The wrong implementations this could let through are ones
that get the store's busy timeout wrong.

Attempt 2a: a busy timeout of 60 s.

```diff
-const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);
+const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
```

- Old health test: refused it (timed out at nextest's 10 s).
- New health test: accepts it.
- Full gotoes-sqlite suite at 63024c1e: refused it.
  `open::tests::lock_tests::given_a_file_then_its_connection_waits_1_s_for_a_lock_and_one_in_memory_waits_for_none`
  failed (it asserts the pragma is 1000), and both
  `given_another_connection_holding_the_write_lock_when_{opened,appended}_then_storage_after_the_timeout`
  timed out.

Attempt 2b: leave the file connection at rusqlite's default of 5 s.

```diff
-            .busy_timeout(BUSY_TIMEOUT)
+            .busy_timeout(std::time::Duration::from_secs(5))
```

- Old health test: accepts it (slow, 5 s).
- New health test: accepts it.
- Full suite: refused it. The same three `lock_tests` tests fail.

The busy timeout is fixed by `lock_tests`, so the change does not weaken
the suite. The thing the health test checks, that a failed run finding
nothing due clears the condition at that run's time, does not depend on
how long the run waits for the lock. The test uses a `ManualClock`.

## 3. Postgres `after_back_offs` (both live health tests)

What changed: for Read and Fill failures, the clock used to move forward
by the reported `RetryIn` as soon as the failure was seen. Now it moves
only once a sleep of exactly that length has been asked for since the
failure. Checkpoint and erasure back-offs are handled as before. The new
helper therefore never moves the clock more than the old one did, and any
move it makes is at least as late. The mutants below are in
`crates/gotoes-postgres/src/store/failure.rs`, `wait_for_retry`. Each was
run three times against the two changed tests at the new and at the old
version.

| Attempt | Diff | New tests | Old tests |
|---|---|---|---|
| 3a, no back-off sleep | `- self.parts.clock.sleep(delay).await;` / `+ let _ = delay;` | pass 3/3 | pass 3/3 |
| 3b, sleep half the back-off | `sleep(delay)` becomes `sleep(delay / 2)` | 1 of 3 failed | pass 3/3 |
| 3c, sleep double the back-off | `sleep(delay)` becomes `sleep(delay * 2)` | pass 3/3 | pass 3/3 |

None of these is accepted by the new tests and refused by the old ones.
3b shows the new helper is stricter in one respect: it needs a sleep of
the reported length to be asked for. 3a and 3c pass both versions,
because these two tests rarely hit a Read or Fill failure, so the slice
neither added nor removed that check. The full gotoes-postgres suite at
63024c1e refuses both:

- 3a fails 10 tests, among them
  `recovery_tests::given_a_refused_fill_while_running_then_the_reader_tries_again_after_1_s_each_time`
  and
  `reader_tests::given_a_read_only_connection_and_a_hole_when_started_then_start_succeeds_and_the_reader_backs_off`.
- 3c fails 5 tests, among them
  `retry_tests::given_its_queries_fail_then_the_handler_sees_each_attempt_with_one_start_time_and_the_back_off_between_them`
  and `reports_tests::given_a_slow_handler_then_the_reader_waits_for_each_call_before_its_back_off`.

Reasoning about other orderings: suppose a library reported a Read/Fill
failure after it had already asked for the sleep, and the ask came before
the helper's previous look read the sleeps. The helper would then never
move the clock, and the test would run to its deadline and fail. That
makes the new helper stricter than the old one (it would refuse such a
library), not weaker. The current library reports first and then asks
(`handle_read_failure` calls `report` before `wait_for_retry`), which is
the order the helper is written for. This is noted here only; it does not
fail the slice.

## Class (c) variants that passed

None.

## Summary

No attempt was accepted by the changed tests and refused by the old ones,
and every wrong library tried is refused by the suite at 63024c1e. No
class (a) or (b) variant survives.
