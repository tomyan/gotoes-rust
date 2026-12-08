Commit: 9b3d695e854b12bc83207baa859371fc92a5bf43
Verdict: capped

## Confirm at 9b3d695 (no further round)

This is not a new round; FACTORY.md caps the adversary at two, and the
verdict stays `capped` as at 481b935. It checks only whether the change
since 481b935 (`git diff 481b935 9b3d695 -- . ':!reviews'`) lets a refused
variant pass again, or opens a class (a) or (b) gap in the changed lines.
It was run in a scratch worktree at 9b3d695, now removed, with
`CARGO_BUILD_JOBS=4 timeout 120 cargo nextest run -p gotoes-postgres --lib`
filtered to `health_change_tests`, `reader_problem`, `health_tests`,
`checkpoint_report_tests`, `store::tests`, `settings_tests` and
`tracker_tests` (63 tests); the full suite was not run. The baseline run
of those 63 tests passed.

### What changed

- `Timestamp::now` (system clocks) is replaced by
  `Timestamp::read(clock)`, which reads `clock.now()` and
  `clock.instant()`. The store's `read_clock` function is removed;
  `StoreParts::read_clock` is now `Timestamp::read::<C>`, set by `new` and
  by `with_clock`. `Shared::new` in `new` and `rebuilt_at` in `with_clock`
  now call `Timestamp::read` in place of building the `Timestamp` inline.
- The `dead_code` expectation on `mod reader_problem` is removed.
- The two tests that called `Timestamp::now` call
  `Timestamp::read(&gotoes::SystemClock)`.

`Timestamp::read` now serves three callers (the store's building, its
rebuilding in `with_clock`, and `close`), so a fault in it reaches all
three where the old `read_clock` reached `close` alone.

### Variants run

| Id | Wrong implementation | Result |
|---|---|---|
| d01 | `Timestamp::read` takes `wall` from `OffsetDateTime::now_utc()` | refused by `health_change_tests::given_a_started_store_when_it_is_closed_then_it_is_failed_with_closed_and_the_handler_is_not_called` and `health_change_tests::given_a_store_on_its_own_clock_closed_before_start_then_closed_is_dated_by_that_clock` |
| d02 (c04 again) | `Timestamp::read` takes `monotonic` from `Instant::now()` | passes; equivalent, as c04: every `Timestamp` from `Timestamp::read` goes to `created_at` or `closed_at`, and `evaluate_health` reads only their wall time (`failed_with`), in the `NotStarted` and `Closed` phases, which return before any threshold is evaluated. Not class (a) or (b): no result changes. A unit test that reads a `ManualClock` through `Timestamp::read` and compares both fields would refuse it, and is needed once a started-phase caller uses `Timestamp::read` |
| d03 | `Timestamp::read` is the old `Timestamp::now` (both readings from the system) | refused by the same two tests as d01 |
| d04 | `with_clock` calls `rebuilt_at(Timestamp::read(&gotoes::SystemClock))` | refused by `health_change_tests::given_a_store_on_its_own_clock_closed_before_start_then_closed_is_dated_by_that_clock` |
| d05 | `with_clock` sets `read_clock: \|_\| Timestamp::read(&gotoes::SystemClock)` | refused by the same two tests as d01 |
| d06 (c01 again) | `close` passes `Timestamp::read(&gotoes::SystemClock)` in place of `(self.parts.read_clock)(&self.parts.clock)` | refused by the same two tests as d01 |

The unit test `now_reads_the_wall_clock_and_the_monotonic_clock_at_once`
reads `gotoes::SystemClock`, so it cannot tell a reading from the given
clock from one from the system; d01, d03 and d06 are refused by the live
tests above instead.

### Result

No refused variant passes again, and no class (a) or (b) variant was found
in the changed lines. The surviving variants and TIDY.md entries recorded
below are unchanged. Verdict: `capped`.

## Confirm at 481b935 (no further round)

This is not a third round; FACTORY.md caps the adversary at two. It checks
only whether the changes since 5ab1790 (`git diff 5ab1790 481b935 -- .
':!reviews'`: a661e0b and 481b935) let a round-2 refused variant pass
again, or open a new class (a) or (b) gap in the changed code. It was run
in a scratch worktree at 481b935, now removed, with
`CARGO_BUILD_JOBS=4 timeout 120 cargo nextest run -p gotoes-postgres --lib`
filtered to the tests named below; the full suite was not run. A baseline
run of the 41 tests in `health_change_tests`, `reader_step_tests`,
`checkpoint_report_tests` and `health_tests` passed.

### What changed

- `close` dates `closed` from the store's clock through a `read_clock`
  function kept in `StoreParts`, set by `new` and by `with_clock`;
  `HealthTracker::close_now` and its stored `ClockReading` are gone, and
  `HealthTracker::start` takes a `Timestamp`.
- New tests: `reader_step_tests::given_a_fill_whose_connection_failed_then_its_source_is_the_sources_error`,
  `health_change_tests::given_a_store_on_its_own_clock_closed_before_start_then_closed_is_dated_by_that_clock`,
  `checkpoint_report_tests::given_a_fill_refused_at_start_then_its_report_is_the_starts_own`,
  and `assert_eq!(health.since, before)` in the started-store close test.
- One assertion was removed: `first.at <= started_at` in
  `checkpoint_report_tests`. Its clock is not moved during `start`, so it
  could not tell a report dated at the proof from one dated later; the new
  "start's own" test checks what it was there for (see c02).
- The live tests' handler and health wait is 2 s (was 5 s).

### Variants run

| Id | Wrong implementation | Result |
|---|---|---|
| c01 (R2-2 again) | `close` passes `Timestamp::now()` instead of `(self.parts.read_clock)(&self.parts.clock)` | refused by `health_change_tests::given_a_started_store_when_it_is_closed_then_it_is_failed_with_closed_and_the_handler_is_not_called` and `health_change_tests::given_a_store_on_its_own_clock_closed_before_start_then_closed_is_dated_by_that_clock` |
| c02 | `start` drops the proof's recoverable failure (`spawn_reader(.., { let _ = start_failure; None })`), leaving the reader's first advance to meet it again | refused by `checkpoint_report_tests::given_a_fill_refused_at_start_then_its_report_is_the_starts_own` |
| c03 (R2-1 again) | `GapFillError::Connection { .. } => None` in `source()` | refused by `reader_step_tests::given_a_fill_whose_connection_failed_then_its_source_is_the_sources_error` |
| c04 | `read_clock` takes `monotonic` from `Instant::now()` | passes; equivalent: `close`'s timestamp feeds only `closed_at`, and `evaluate_health` in `Phase::Closed` uses its wall time alone, and nothing evaluates thresholds after close |
| c05 (n06 again) | `start` publishes at `Timestamp::now()`, not `self.timestamp()` | refused by `health_tests::given_a_fill_refused_on_a_read_only_connection_then_writes_refused_names_the_fill_at_once_beside_start` and `health_change_tests::given_a_change_undone_during_a_call_then_no_further_call_is_made` |

`with_clock` cannot keep the old `read_clock`: its type is
`fn(&SystemClock) -> Timestamp` against `fn(&D) -> Timestamp`, so the
variant does not compile.

### Result

Two round-2 survivors are now refused: R2-1 (`GapFillError::Connection`
without `source()`) and R2-2 (`closed` dated by the system's time). The
changed code opens no new class (a) or (b) gap that these variants found.
B1, B2 and A12 are in code that did not change and were not run again;
they stay as TIDY.md item 14 of section "2026-12-07, slice E6" records
them. No class (c) variant passed. The verdict stays `capped`; nothing is
worse than at 5ab1790.

---


# Round 2 at 5ab1790

This is round 2, the last (FACTORY.md caps the adversary at two rounds).
It was run in a scratch worktree at 5ab1790, which has now been removed.
The baseline run passed all 824 tests. Each variant was run with
`CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres
--lib`, and then with the whole package when the library tests passed. A
mutation gate was running on the same machine at the same time.

The 14 round-1 survivors were run again, and 6 new variants were tried on
the code that changed (`ReadError::reader_step`, `GapFillError::Connection`,
`HealthTracker::close_now` and `start`'s clock reading). Four variants
pass: two of class (a) and two of class (b). Round 2 is the last round,
so the verdict is `capped`.

The 5 s wait did not end the flakes. Under the gate's load,
`retry_tests::given_its_queries_fail_then_the_handler_sees_each_attempt_with_one_start_time_and_the_back_off_between_them`
and
`retry_tests::given_its_queries_failed_when_they_work_again_then_the_stream_delivers_and_a_later_failure_is_a_new_problem`
still failed at `live_tests.rs:307` ("2 values within 5s"), in about 5
runs out of 21, for edits unrelated to them. As in round 1, a variant
that only these refused is counted as passing.

## Round-1 survivors run again

| Round 1 | Variant | Round 2 |
|---|---|---|
| A1 | `reader_failing` since the last problem (m05) | refused by `health::tests::input_tests::given_the_delivery_problem_first_then_reader_failing_is_since_the_delivery_problem` |
| A2 | crossing without the checkpoint problem (m11) | refused by `health::tests::tracker_tests::given_a_checkpoint_problem_alone_then_the_next_crossing_is_at_its_five_minutes` |
| A3 | read step counted as a refused fill (m19) | refused by `database_tests::live_tests::retry_tests::given_a_failed_read_when_the_next_read_fails_with_another_cause_then_the_problem_goes_on_with_that_cause` (its new assertion that no source is set) |
| A4 | recovery and read-only checks swapped (g01) | refused by `store::start::tests::given_each_role_then_the_refusal_names_recovery_first_then_a_read_only_connection` |
| A5 | role failure as `StartError::Check` (g03) | refused by `database_tests::live_tests::checkpoint_report_tests::given_a_server_role_query_that_fails_then_start_fails_naming_it` |
| A6 | `ServerRole` text without the endpoint (g06) | refused by the same test |
| A7 | `ServerRole` without `source()` (g07) | refused by the same test |
| A8 | checkpoint back-off on the system's time (f05) | refused by `database_tests::live_tests::reader_tests::given_a_role_without_insert_when_a_checkpoint_is_due_then_it_is_tried_again_only_after_its_back_off` |
| A9 | health recorded after the handler's call (f12) | refused by `database_tests::live_tests::reports_tests::given_a_refused_fill_then_the_health_names_it_when_the_handler_is_called` |
| A10 | `delivered` never updated (h01) | refused by `database_tests::live_tests::health_change_tests::given_a_change_undone_during_a_call_then_no_further_call_is_made` |
| A11 | an accepted fill does not clear `start` (c03) | refused by `database_tests::live_tests::health_tests::given_a_store_refused_at_start_when_a_fill_is_accepted_later_then_the_start_source_clears` |
| A12 | health started after the reader is spawned (l03, rewritten for the new `start`) | refused in this run by `database_tests::live_tests::checkpoint_report_tests::given_a_fill_refused_at_start_then_the_first_health_handed_on_already_names_it`. It passed the library run and was caught in the whole-package run, which shows the test catches it only some of the time, as TIDY item 13 records. |
| B1 | health published at the failure's time (f13) | **passes** (the only failure was the unstable retry test) |
| B2 | non-waiting fill error records no hole (c04) | **passes** |

## New variants on the changed code

| Id | Wrong implementation | Result |
|---|---|---|
| n01 | `reader_step` gives `Read` for `GapFillError::Connection` | refused by `error::reader_step_tests::given_a_failed_advance_then_its_step_is_fill_for_a_gap_fill_and_read_otherwise` |
| n02 | `reader_step` gives `Read` for `GapFillError::Random` | refused by `error::reader_step_tests::given_a_marker_that_did_not_encode_then_its_step_is_read_and_one_with_no_random_bits_fill` |
| n03 | `GapFillError::Connection`'s text without the sequence | refused by `database_tests::read_tests::seam_tests::given_a_source_that_refuses_then_each_read_names_the_call_that_needed_the_connection` |
| n04 | `GapFillError::Connection` has no `source()` | **passes** (two runs; each failed only on an unstable retry test) |
| n05 | `close_now` reads the system clock for a started store | **passes** |
| n06 | `start` publishes at the system's time, not the store's clock | refused by `database_tests::live_tests::health_tests::given_a_fill_refused_on_a_read_only_connection_then_writes_refused_names_the_fill_at_once_beside_start` |

## Survivors at 5ab1790

### R2-1. `GapFillError::Connection` has no `source()` (class a)

```diff
--- a/crates/gotoes-postgres/src/gap_fill.rs
+++ b/crates/gotoes-postgres/src/gap_fill.rs
@@ -89,7 +89,7 @@ impl StdError for GapFillError {
             Self::Encode(_) => None,
             Self::Random { cause, .. } => Some(cause),
             Self::Statement { source, .. } => Some(source),
-            Self::Connection { source, .. } => Some(&**source),
+            Self::Connection { .. } => None,
         }
     }
 }
```

No test refused it. The other variants written with this arm have
`source()`, so leaving it out here is an easy slip. With it out, an
application that walks a fill failure's error chain loses the pool's
error. `ReaderFailureCause` takes its SQLSTATE from that chain, so a
connection refused with a SQLSTATE (for example 53300 or 57P03) would
reach the handler without one. Needed: a test that builds a fill whose
source fails with a `tokio_postgres` error that has a SQLSTATE (or any
error), and asserts that `source()` is that error and that the report's
`cause.sqlstate()` carries it. `seam_tests` already has a refusing source
that could be used for this.

### R2-2. A started store's `closed` time is read from the system, not the store's clock (class a)

```diff
--- a/crates/gotoes-postgres/src/health/tracker.rs
+++ b/crates/gotoes-postgres/src/health/tracker.rs
@@ -143,7 +143,8 @@ impl HealthTracker {
             .lock()
             .unwrap_or_else(PoisonError::into_inner)
             .clone();
-        self.close(clock.map_or_else(Timestamp::now, |read| read()));
+        let _ = clock;
+        self.close(Timestamp::now());
     }
```

No test refused it.
`database_tests::live_tests::health_change_tests::given_a_started_store_when_it_is_closed_then_it_is_failed_with_closed_and_the_handler_is_not_called`
asserts only `health.since >= before`. The system's time is later than
the test clock's reading, so the variant passes. Applications can set the
store's clock (`with_clock` is public), and with this variant a store
with its own clock reports `closed` since the system's time. Needed:
assert `health.since == before` in that test (nothing moves the clock
between the reading and `close`), or advance the test clock well past
the system's time before closing.

### R2-3. B1 from round 1: health published at the failure's time (class b)

The diff is B1's below. No test was added, and it still passes. Needed:
B1's test.

### R2-4. B2 from round 1: a non-waiting fill that fails with an error records no hole (class b)

The diff is B2's below. No test was added, and it still passes. Needed:
B2's test.

No class (c) variant passed in round 2.

---


# Slice E6, test adversary review, round 1

Base 043d866 (main merged in at c5e8854). Every attempt was made in a
scratch worktree at a72dc68, one edit at a time, each run with
`CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres
--lib`, then the whole package (`--no-fail-fast`) when the library tests
passed. The baseline run passed all 813 tests. The worktree has been
removed, and the original tree has not been edited apart from this file.

91 wrong implementations were tried: 72 were refused, 5 are equivalent
(they change no result), and 14 passed. Of the 14, 12 are class (a)
(A1 to A12) and 2 are class (b) (B1, B2). None is class (c).

A note on the runs. Another process was running the mutation gate on the
same 4-core machine at the same time. Under that load
`database_tests::live_tests::retry_tests::given_its_queries_fail_then_the_handler_sees_each_attempt_with_one_start_time_and_the_back_off_between_them`
and
`database_tests::live_tests::retry_tests::given_its_queries_failed_when_they_work_again_then_the_stream_delivers_and_a_later_failure_is_a_new_problem`
failed in about a third of the runs, at the 3 s wait in `Kept::at_least`
(`live_tests.rs:304`), for edits that cannot affect them. A variant that
only these two tests refused is counted as passing. Where the result was
in doubt (f05, l03) the variant was run again, and both passed every test
on the second run.

## Surviving variants: class (a)

### A1. `reader_failing` takes `since` from the last escalated problem, not the earlier one (class a)

```diff
--- a/crates/gotoes-postgres/src/health/evaluate.rs
+++ b/crates/gotoes-postgres/src/health/evaluate.rs
@@ -115,7 +115,7 @@ fn reader_failing(inputs: &HealthInputs, now: Instant) -> Option<Tracked> {
         if !problem_escalated(problem.since.monotonic, now) {
             continue;
         }
-        since = Some(earlier(since, problem.since));
+        since = Some(problem.since);
         details.push(format!("{name}: {}", problem.detail));
     }
```

No test refused it. The only test with both problems,
`health::tests::input_tests::given_both_reader_problems_then_reader_failing_names_each_since_the_earlier`,
starts the checkpoint problem first. The loop visits checkpoint last, so
"last" and "earliest" give the same answer there. When a delivery problem
starts before a checkpoint problem, `reader_failing.since` is wrong
(Go `readerFailing` keeps the earlier one). Needed: the same test with the
delivery problem starting first, so that the expected `since` is
delivery's.

### A2. The next threshold crossing leaves out the checkpoint problem (class a)

```diff
--- a/crates/gotoes-postgres/src/health/evaluate.rs
+++ b/crates/gotoes-postgres/src/health/evaluate.rs
@@ -178,10 +178,6 @@ pub(crate) fn next_threshold_crossing(inputs: &HealthInputs, now: Instant) -> Op
             .delivery
             .as_ref()
             .map(|problem| (problem.since, READER_ERROR_ESCALATION)),
-        inputs
-            .checkpoint
-            .as_ref()
-            .map(|problem| (problem.since, READER_ERROR_ESCALATION)),
     ];
```

No test refused it. Every test of `next_threshold_crossing` or
`next_crossing` uses a hole, a lag or a delivery problem. A store whose
only problem is its checkpoint never publishes `reader_failing` at five
minutes: a later failed attempt changes no input, so nothing evaluates the
inputs again. Go's `nextThresholdCrossing` loops over every problem in
`failing`. Needed: a tracker test like
`given_a_problem_that_reaches_its_threshold_with_no_further_attempt_then_the_crossing_publishes_reader_failing`
with a `ReaderStep::Checkpoint` failure, asserting `next_crossing` is
`since + READER_ERROR_ESCALATION`.

### A3. A failed read that the server refused is counted as a refused fill (class a)

```diff
--- a/crates/gotoes-postgres/src/health/inputs.rs
+++ b/crates/gotoes-postgres/src/health/inputs.rs
@@ -110,7 +110,7 @@ pub(crate) fn refused_source(failure: &ReaderFailure) -> Option<WriteSource> {
         ReaderStep::Fill => Some(WriteSource::Fill),
         ReaderStep::Checkpoint => Some(WriteSource::Checkpoint),
         ReaderStep::Erase(_) => Some(WriteSource::Erase),
-        ReaderStep::Read => None,
+        ReaderStep::Read => Some(WriteSource::Fill),
     }
 }
```

No test refused it. If a read step fails with 42501, for example when an
operator revokes SELECT from the store's role, `writes_refused` names
`fill (SQLSTATE 42501)`, although the store wrote nothing. Needed: an
input test that records a `ReaderStep::Read` failure with SQLSTATE 42501
and 25006 and asserts that no source is set and `record_failure` changes
only the delivery problem.

### A4. On a server in recovery, the start refusal names the read-only connection (class a)

```diff
--- a/crates/gotoes-postgres/src/store/start.rs
+++ b/crates/gotoes-postgres/src/store/start.rs
@@ -215,10 +215,10 @@ impl ServerRole {
     pub(super) fn refusal(self) -> Option<String> {
-        let reason = if self.in_recovery {
-            "server is in recovery"
-        } else if self.read_only {
+        let reason = if self.read_only {
             "connection is read-only"
+        } else if self.in_recovery {
+            "server is in recovery"
         } else {
             return None;
         };
```

No test refused it. On a hot standby `transaction_read_only` is always on
(Go's comment on `serverRole`), so both flags are true. This variant then
reports "primary: connection is read-only at Start" in place of "primary:
server is in recovery at Start". Nothing tests `ServerRole::refusal`: the
`in recovery` string appears only as a literal handed to the tracker in
`tracker_tests.rs`. Needed: a unit test of `ServerRole::refusal` over all
four combinations of `in_recovery` and `read_only`, as Go's `mismatch`
table has them. The case with both true must give "server is in
recovery".

### A5. A failed server-role query is returned as `StartError::Check` (class a)

```diff
--- a/crates/gotoes-postgres/src/store/start.rs
+++ b/crates/gotoes-postgres/src/store/start.rs
@@ -60,7 +60,7 @@ impl<S: ConnectionSource, C: Clock> Store<S, C> {
             let role = read_server_role(client)
                 .await
-                .map_err(|source| StartError::ServerRole {
+                .map_err(|source| StartError::Check {
                     table_name: table_name.clone(),
                     source,
                 })?;
```

No test refused it. An application that matches on
`StartError::ServerRole` never sees it, and the text becomes the schema
check's. Needed: a database test whose role query fails after the schema
check passes. One way: a role with no access to `pg_is_in_recovery()`
(`REVOKE EXECUTE ... FROM PUBLIC`), or a `ConnectionSource` whose
connection is closed after the check. The test asserts
`StartError::ServerRole { table_name, .. }`.

### A6. `StartError::ServerRole`'s text leaves out the endpoint (class a)

```diff
--- a/crates/gotoes-postgres/src/error/start.rs
+++ b/crates/gotoes-postgres/src/error/start.rs
@@ -133,7 +133,7 @@ impl fmt::Display for StartError {
             Self::ServerRole { table_name, source } => write!(
                 formatter,
-                "postgresstore: ask whether the server of {table_name} on endpoint primary is in recovery or read-only: {source}"
+                "postgresstore: ask whether the server of {table_name} is in recovery or read-only: {source}"
             ),
```

No test refused it. The text differs from Go's `readServerRole` error,
which is the reference. `src/error/start_tests.rs` tests the text of the
other variants but not this one. Needed: a test in `start_tests.rs` that
builds `StartError::ServerRole` and asserts Go's text word for word.

### A7. `StartError::ServerRole` has no `source()` (class a)

```diff
--- a/crates/gotoes-postgres/src/error/start.rs
+++ b/crates/gotoes-postgres/src/error/start.rs
@@ -166,9 +166,8 @@ impl std::error::Error for StartError {
         match self {
-            Self::Check { source, .. }
-            | Self::ServerRole { source, .. }
-            | Self::Reader { source, .. } => Some(source),
+            Self::Check { source, .. } | Self::Reader { source, .. } => Some(source),
+            Self::ServerRole { .. } => None,
```

No test refused it (the only failure was a run of the unstable retry test
in the whole-package pass; every library test passed). An application
that walks the error chain loses the driver's error. Needed: the
`start_tests.rs` test of A6 also asserts that `source()` is the
`ReadError`.

### A8. The checkpoint's back-off is measured on the system's monotonic time, not the store's clock (class a)

```diff
--- a/crates/gotoes-postgres/src/store/failure.rs
+++ b/crates/gotoes-postgres/src/store/failure.rs
@@ -134,7 +134,7 @@ impl<S: ConnectionSource, C: Clock> Store<S, C> {
         let not_yet = match problems.checkpoint_retry {
             RetryAt::Now => false,
-            RetryAt::At(retry_at) => self.parts.clock.instant() < retry_at,
+            RetryAt::At(retry_at) => std::time::Instant::now() < retry_at,
             RetryAt::Never => true,
         };
```

Passed on both runs. On the first run only the unstable retry test failed;
on the second run all 813 tests passed. Applications can set the clock
(`PostgresStore::with_clock` is public). With a clock the application
controls, the checkpoint is tried again on real time and not on the
store's clock, which the slice says it uses.
`database_tests::live_tests::reader_tests::given_a_role_without_insert_when_a_checkpoint_is_due_then_it_is_tried_again_only_after_its_back_off`
refused the variant that drops the retry time (f10), but not this one.
Needed: in that test, advance the store's clock by the back-off and assert
the retry comes at once, within much less real time than the back-off.

### A9. The delivery problem is recorded in health only after the handler's call returns (class a)

```diff
--- a/crates/gotoes-postgres/src/store/failure.rs
+++ b/crates/gotoes-postgres/src/store/failure.rs
@@ -110,9 +110,9 @@ impl<S: ConnectionSource, C: Clock> Store<S, C> {
         let report = problems.reads.record(attempt, at, progressed);
-        self.health().problem_failed(&report, self.timestamp());
         if let Next::RetryIn(delay) = report.next {
-            self.report(report).await;
+            self.report(report.clone()).await;
+            self.health().problem_failed(&report, self.timestamp());
             self.wait_for_retry(running.wake, delay).await;
             return ControlFlow::Continue(());
         }
```

No test refused it. Go's `handleReadFailure` calls `problemFailed` before
`report`. The handler may block, as its documentation allows. With this
variant, a refused fill does not appear in `writes_refused` until the
handler returns, and a handler that reads `store.health()` during its
call does not see it. For an unrecoverable failure the problem is never
recorded at all. Needed: a database test on a read-only connection whose
reader failure handler blocks, and which, during the call, asserts that
`current_health()` already names `fill (SQLSTATE 25006)`.

### A10. The health change task never updates the last `Health` it handed on (class a)

```diff
--- a/crates/gotoes-postgres/src/store/health.rs
+++ b/crates/gotoes-postgres/src/store/health.rs
@@ -69,7 +69,7 @@ where
                 .health_change_handler
                 .call(next.clone())
                 .await;
-            delivered = Some(next);
+
         }
```

No test refused it. Every call compares the published `Health` with the
one from `start`. Suppose `Health` changes during a call and then changes
back to what the call was given. The handler is then called again with
the same `Health`. The documentation says "each call differs from the one
before" and that a change undone during a call is not passed. Needed: a
health change test whose handler blocks on its second call while a source
is set and then cleared (for example a refused fill that is then filled
by a writable store, or a hole that closes before 30 s). After release,
the test asserts that no third call is made.

### A11. A successful fill does not clear the `start` source (class a)

```diff
--- a/crates/gotoes-postgres/src/store/contiguity.rs
+++ b/crates/gotoes-postgres/src/store/contiguity.rs
@@ -214,12 +214,7 @@ impl<S: ConnectionSource, C: Clock> Store<S, C> {
             .map_err(AdvanceFailure::Fill)?;
-        if filled {
-            // Go: `writeAccepted(writeSourceFill)` in `fillGap` and
-            // `fillGapWithoutWaiting`.
-            self.health()
-                .write_accepted(WriteSource::Fill, self.timestamp());
-        }
+        let _ = WriteSource::Fill;
         Ok(filled)
```

No test refused it. A store started on a read-only connection that later
becomes writable keeps `writes_refused` with `start` after its first
accepted fill. The source clears only when a checkpoint is accepted, which
may never happen while no checkpoint is due. Needed: a database test that
starts a store where `start` is refused and then makes the role writable
(`ALTER ROLE ... SET default_transaction_read_only = off` and a new
connection, or a source that hands out a writable connection after
start). With a hole and no checkpoint due, it asserts that `start` clears
once the fill succeeds.

### A12. The health is started after the reader task is spawned (class a)

```diff
--- a/crates/gotoes-postgres/src/store/lifecycle.rs
+++ b/crates/gotoes-postgres/src/store/lifecycle.rs
@@ -229,11 +229,11 @@ where
         live.install(Arc::clone(&reader), || {
+            let mut tasks = self.spawn_reader(&runtime, reader, waking, start_failure);
             let started = self.health().start(refused_at_start, self.timestamp());
-            let mut tasks = started
+            tasks.extend(started
                 .map(|started| self.spawn_health(&runtime, started))
-                .unwrap_or_default();
-            tasks.extend(self.spawn_reader(&runtime, reader, waking, start_failure));
+                .unwrap_or_default());
             tasks
         })
```

Passed on both runs (the first run's only failure was the unstable retry
test). The code's own comment says why the order matters. On a
multi-thread runtime the reader can handle the start's recoverable failure
before `health().start`. `update` then drops it: the fill refused at start
is missing from `writes_refused` until the next attempt, and the
problem's first failure is lost. It is a race, and a current-thread test
cannot lose it. Needed: a multi-thread database test, repeated several
times, that starts a store whose start-time fill is refused for want of
INSERT (so `start` itself is not refused). It asserts that the first
`Health` handed to the change handler already names `fill`. This test
refuses the variant only some of the time. A test that refuses it every
time would need a test-only hook, which CLAUDE.md forbids. The founder may
prefer to accept this one and record it.

### Note on A5 to A7: the server-role failure path has no test at all

These are listed separately above. Note that no test reaches
`read_server_role`'s error. One database test that makes the role query
fail and asserts the variant, the text and `source()` would refuse A5, A6
and A7 together.

## Surviving variants: class (b)

### B1. A recoverable failure's health is published at the failure's time, not at the time it is recorded (class b)

```diff
--- a/crates/gotoes-postgres/src/store/failure.rs
+++ b/crates/gotoes-postgres/src/store/failure.rs
@@ -110,7 +110,7 @@ impl<S: ConnectionSource, C: Clock> Store<S, C> {
         let report = problems.reads.record(attempt, at, progressed);
-        self.health().problem_failed(&report, self.timestamp());
+        self.health().problem_failed(&report, at);
```

No test refused it. The only change is the `since` of a `Health` whose
state changes on this failure. In the running loop `at` was read
microseconds before. For the proof's failure at start, `at` precedes the
rest of start (prefill, `LISTEN`), so `Health.since` can come before the
time start published. On a store clock that does not move during start,
nothing can see this. Needed: a database test that starts on a role
without INSERT with a hole, with a clock that moves between the proof and
the end of `start`, and asserts `Health.since` is not before the time
`start` published.

### B2. A non-waiting fill that fails with an error does not record the hole (class b)

```diff
--- a/crates/gotoes-postgres/src/store/contiguity.rs
+++ b/crates/gotoes-postgres/src/store/contiguity.rs
@@ -197,7 +197,7 @@ impl<S: ConnectionSource, C: Clock> Store<S, C> {
         let filled = self.fill(missing, wait).await;
-        if !matches!(filled, Ok(true)) {
+        if matches!(filled, Ok(false)) {
             found(missing);
         }
```

No test refused it.
`database_tests::reader_step_tests::given_a_hole_and_a_held_sequence_when_advanced_then_each_is_recorded_where_the_advance_meets_it`
covers the waiting fill and the held sequence, but not a non-waiting fill
that fails. This happens only when the second missing sequence of an
advance fails after the first was filled. The next attempt then records
the hole one back-off (1 s) late, so `hole_open` comes one second late.
Go's `fillOrStop` records it on `err != nil`. Needed: a reader step test
where the first missing sequence is filled and the next fill fails with an
error (for example a role whose INSERT is revoked between the two, or a
connection source that fails on its second connection). It asserts that
the second sequence is recorded.

## Class (c) variants that passed

None.

## Equivalent variants (no result changes)

- t08: `publish_locked` wakes the delivery task when nothing was
  published. `undelivered` then finds nothing to hand on.
- t11: `start` does not wake the crossing task. That task is spawned
  after `start` and reads the next crossing before it waits.
- d02: `sqlstate_of` returns `""` for a cause with no SQLSTATE.
  `refused_source` is `Some` only with a SQLSTATE, so that branch is never
  reached.
- e01: `prove_to_tip` does not call `reader_reached`. It runs only at
  start, before the health is started, when `update` changes nothing.
- f04: success does not reset `checkpoint_retry` to `Now`. A success
  comes only once the retry time has passed, so the old time never delays
  a later checkpoint.

## Refused variants

| Id | Wrong implementation | Refused by |
|---|---|---|
| m01 | a stopped reader is `Degraded`, not `Failed` | `database_tests::live_tests::health_tests::given_the_reader_stops_on_a_dropped_table_then_it_is_failed_with_reader_stopped_naming_the_failure` |
| m02 | reasons not sorted by condition | `database_tests::live_tests::health_change_tests::given_several_changes_during_a_call_then_the_next_call_carries_the_latest_health` |
| m03 | `earlier` keeps the later start | `health::tests::input_tests::given_both_reader_problems_then_reader_failing_names_each_since_the_earlier` |
| m04 | `reader_failing` ignores the five-minute threshold | `database_tests::live_tests::checkpoint_report_tests::given_a_started_store_on_a_role_without_insert_when_a_historical_reads_checkpoint_is_refused_then_health_reports_it_until_one_is_recorded` |
| m06 | details joined with `, ` | `health::tests::input_tests::given_both_reader_problems_then_reader_failing_names_each_since_the_earlier` |
| m07 | `hole_open` at `>` 30 s | `health::tests::condition_tests::given_a_hole_recorded_then_it_is_reported_once_held_for_hole_open_after` |
| m08 | `checkpoints_not_advancing` at `>` 5 min | `database_tests::live_tests::health_tests::given_a_writable_store_whose_checkpoints_are_refused_then_checkpoints_not_advancing_is_reported_five_minutes_after_rows_pass_the_checkpoint` |
| m09 | lag detail names P, not P+1 | same as m08 |
| m10 | crossing filter `>=` now | `database_tests::live_tests::health_change_tests::given_several_changes_during_a_call_then_the_next_call_carries_the_latest_health` (timeout) |
| m12 | `closed` since now, not the close time | `health::tests::input_tests::given_a_store_closed_then_it_is_failed_since_it_was_closed` |
| m13 | any new hole keeps the old record | `health::tests::condition_tests::given_another_sequence_recorded_then_its_time_starts_again` |
| m14 | hole clears only past it (`>`) | `health::tests::condition_tests::given_the_watermark_passes_the_hole_then_the_record_clears` |
| m15 | lag from P, not P+1 | `health::tests::condition_tests::given_the_watermark_only_one_past_the_checkpoint_then_nothing_is_tracked` |
| m16 | a rise of P does not restart the lag | `health::tests::condition_tests::given_a_rise_of_the_persisted_watermark_then_the_time_starts_again_from_it` |
| m17 | every failure overwrites the problem's record | `health::tests::input_tests::given_a_problem_then_reader_failing_holds_from_five_minutes_with_its_first_failure` |
| m18 | `changed \|\| record_refusal(..)` skips the refusal | `database_tests::live_tests::health_tests::given_a_fill_refused_on_a_read_only_connection_then_writes_refused_names_the_fill_at_once_beside_start` |
| m20 | delivery's end does not clear fill | `database_tests::live_tests::health_tests::given_a_refused_fill_when_the_hole_closes_and_the_reader_advances_then_the_fill_and_the_problem_clear` |
| m21 | checkpoint's end does not clear checkpoint | `health::tests::input_tests::given_the_checkpoint_problem_ended_then_it_and_the_checkpoint_source_clear` |
| m22 | erasure's end does not clear start | `health::tests::input_tests::given_the_erasure_problem_ended_then_erase_start_and_erasure_overdue_clear` |
| m23 | an accepted checkpoint does not clear checkpoint | `health::tests::input_tests::given_a_write_accepted_then_start_clears_and_a_checkpoint_clears_its_own_source` |
| m24 | an accepted write does not clear start | same as m23 |
| m25 | `stop` keeps the problems | `health::tests::input_tests::given_the_reader_stopped_then_it_is_failed_and_its_problems_are_no_longer_failing` |
| t01 | `since` always now | `health::tests::tracker_tests::given_a_degraded_start_then_it_is_handed_on_and_since_moves_only_with_the_state` |
| t02 | `since` the evaluation's, never kept | same as t01 |
| t03 | start's `Health` always taken as delivered | `database_tests::live_tests::health_change_tests::given_a_handler_that_blocks_then_health_and_close_do_not_wait_for_it` |
| t04 | start's `Ok` handed to the handler | `database_tests::live_tests::health_tests::given_checkpoints_refused_for_want_of_insert_then_writes_refused_holds_between_attempts_with_one_change_until_a_check_finds_none_due` |
| t05 | a second close publishes again | `health::tests::tracker_tests::given_close_before_start_when_start_follows_then_health_stays_closed_and_a_second_close_does_nothing` |
| t06 | `undelivered` ignores the phase | same as t05 |
| t07 | `update` changes inputs before start and after close | `database_tests::read_tests::refusal_tests::given_a_read_only_connection_when_a_read_would_record_a_checkpoint_then_it_succeeds_and_warns` |
| t09 | `rebuilt_at` after start | `health::tests::tracker_tests::given_a_tracker_not_started_when_rebuilt_then_not_started_is_since_then` |
| t10 | `start` does not wake the delivery task | `database_tests::live_tests::health_change_tests::given_a_handler_that_blocks_then_health_and_close_do_not_wait_for_it` |
| t12 | crossing task woken only on a publish | `database_tests::live_tests::health_tests::given_a_writable_stores_reader_waiting_in_its_fill_then_the_hole_is_tracked_while_it_waits_and_reported_after_thirty_seconds` |
| t13 | `checkpoint_refused` always reports not recorded | `database_tests::live_tests::checkpoint_report_tests::given_a_started_store_on_a_role_without_insert_when_a_historical_reads_checkpoint_is_refused_then_health_reports_it_until_one_is_recorded` |
| g02 | read-only connection not a refusal | `database_tests::live_tests::health_tests::given_a_fill_refused_on_a_read_only_connection_then_writes_refused_names_the_fill_at_once_beside_start` |
| g04 | start's refusal dropped | same as g02 |
| g05 | detail without " at Start" | same as g02 |
| l01 | `health().start(None, ..)` | same as g02 |
| f01 | failed advance not recorded in health | same as g02 |
| f02 | failed checkpoint not recorded | same as t04 |
| f03 | checkpoint success does not end the problem | same as t04 |
| f06 | report after the back-off | `database_tests::live_tests::reports_tests::given_a_slow_handler_then_the_reader_waits_for_each_call_before_its_back_off` |
| f07 | back-off on Tokio's timer, not the clock | `database_tests::live_tests::recovery_tests::given_a_refused_fill_while_running_then_the_reader_tries_again_after_1_s_each_time` |
| f09 | `LISTEN` task not stopped | `database_tests::live_tests::failure_tests::given_its_table_is_dropped_then_every_live_poll_and_every_later_live_query_yield_the_readers_error` |
| f10 | checkpoint retry time never set | `database_tests::live_tests::reader_tests::given_a_role_without_insert_when_a_checkpoint_is_due_then_it_is_tried_again_only_after_its_back_off` |
| f11 | `reader_stopped` detail in `Debug` form | same as m01 |
| f14 | checkpoint success ends the delivery problem | same as t04 |
| h02 | crossing task never evaluates | same as m10 |
| h03 | crossing waited 1 s late | same as m10 |
| h04 | lag measured against the reader's own watermark | same as m08 |
| d01 | first failure detail without the cause text | `health::tests::tracker_tests::given_a_problem_that_reaches_its_threshold_with_no_further_attempt_then_the_crossing_publishes_reader_failing` |
| r01 | refusal detail always the cause text | same as t13 |
| r02 | refusal also warned on a started store | same as t13 |
| r03 | refusal never recorded in health | same as t13 |
| c01 | hole not recorded before a waiting fill | same as t12 |
| c02 | hole not recorded when the fill stops | `database_tests::reader_step_tests::given_a_hole_and_a_held_sequence_when_advanced_then_each_is_recorded_where_the_advance_meets_it` |
| c05 | hole recorded only on a fill error | same as c02 |
| w01 | accepted checkpoint not reported | same as t13 |
| e02 | `advance_to_tip` does not report the watermark | same as m20 |
| e03 | running reader has no hole recorder | same as m02 |
| s01 | stop recorded after the streams wake | `shared_reader::tests::given_the_reader_fails_then_its_failure_is_kept_and_recorded_before_the_streams_are_woken` |
| u01 | lag not reported after an advance | same as m08 |
| u02 | delivery success not reported | same as m20 |
| u03 | start's recoverable failure ignored | `database_tests::live_tests::reader_tests::given_a_read_only_connection_and_a_hole_when_started_then_start_succeeds_and_the_reader_backs_off` |
| u04 | failure time from the system, not the clock | same as g02 |
| l02 | `close` leaves health started | `database_tests::live_tests::health_change_tests::given_a_started_store_when_it_is_closed_then_it_is_failed_with_closed_and_the_handler_is_not_called` |
| o01 | `log_level` always `Warn` | `database_tests::live_tests::reports_tests::given_the_reader_fails_unrecoverably_then_the_handler_receives_it_once_marked_stopped` |
| o02 | `log_message` ignores `Stopped` | same as o01 |
| o03 | `LogLevel` `Display` ignores padding | `log_level::tests::given_the_levels_then_warn_is_below_error_and_they_display_as_slog_names_them` |
| o04 | default message ignores `Stopped` | same as o01 |
| k01 | handler call not awaited | same as m02 |
| k02 | `with_clock` does not re-date the build | `database_tests::append_tests::store_append_tests::owner_and_clock_tests::given_a_sequence_taken_by_a_gap_marker_when_appended_then_the_retry_stores_the_clock_s_reading_for_it` |
| k03 | handler run inline, not on the blocking pool | same as t03 |

## Tests needed

1. A1: `given_both_reader_problems_...` with delivery starting first.
2. A2: a tracker crossing test with a checkpoint-only problem.
3. A3: an input test that a read step's 42501 or 25006 sets no source.
4. A4: a unit test of `ServerRole::refusal` over the four combinations.
5. A5, A6, A7: a test that makes the role query fail and asserts
   `StartError::ServerRole`, Go's text and `source()`. Also a
   `start_tests.rs` test of the text and `source()`.
6. A8: the checkpoint retry happens when the store's clock is advanced,
   without real time passing.
7. A9: during the reader failure handler's call, `health()` already names
   the refused fill.
8. A10: a change undone during a health change call gives no repeated
   call.
9. A11: an accepted fill clears `start`.
10. A12: on a multi-thread runtime, the first `Health` handed on after a
    start whose fill was refused names `fill`. This test refuses the
    variant only some of the time; see A12.
11. B1: `Health.since` of a start-time failure is not before `start`'s.
12. B2: a non-waiting fill that fails with an error records its hole.

## Entries for TIDY.md

1. `reviews/E6/adversary.md`, round 2, R2-1, class (a): `GapFillError::Connection`
   can lose its `source()` and no test notices. Test that would refuse it:
   a fill whose connection source fails, asserting that `source()` is the
   source's error and that the reader failure's `cause.sqlstate()` carries
   its SQLSTATE.
2. `reviews/E6/adversary.md`, round 2, R2-2, class (a): `close_now` can read
   the system clock for a started store. Test that would refuse it:
   `health_change_tests::given_a_started_store_when_it_is_closed_then_it_is_failed_with_closed_and_the_handler_is_not_called`
   asserting `health.since == before`, not `>=`.
3. `reviews/E6/adversary.md`, round 2, R2-3 (round 1 B1), class (b):
   `problem_failed(&report, at)` in place of the store's time now. Test
   that would refuse it: a start whose proof fails recoverably, with a
   store clock that moves between the proof and the end of `start`,
   asserting that `Health.since` is not before the time `start` published.
4. `reviews/E6/adversary.md`, round 2, R2-4 (round 1 B2), class (b): a
   non-waiting fill that fails with an error does not record its hole.
   Test that would refuse it: a reader step test where the first missing
   sequence is filled and the next fill fails with an error, asserting that
   the second sequence is recorded.
