Commit: a72dc681a69cda4975ac084dc6eb591404730f06
Verdict: fail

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
