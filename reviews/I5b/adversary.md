Commit: 50874b4cb4fb5a98d9014e25d3d1efdb9d50af81
Verdict: pass

# Adversary review, slice I5b, round 1

Base ba372f0. Go reference /home/user/gotoes at d9c89c7. Each attempt was
applied in a scratch worktree at the reviewed commit and run with
`timeout 300 cargo nextest run -p gotoes-postgres --no-fail-fast`, with the
database setup script. Baseline: 438 tests, all pass. Paths below are
under `crates/gotoes-postgres/src/`.

Every attempt was caught. No wrong implementation of class (a), (b) or (c)
passed.

## Attempts

### 1. Prefill floor off by one (the oldest row, not one below it)

```diff
-            let below = Seq::try_from(oldest.metadata.seq.get() - 1).ok();
+            let below = Some(oldest.metadata.seq);
```
(`buffer/reader_buffer.rs`) Caught by the prefill tests, e.g.
`buffer::tests::prefill::given_a_read_that_stopped_after_four_of_five_rows_then_the_floor_is_just_below_the_oldest_taken`.

### 2. Prefill floor at sequence 1 falls back to the row itself instead of `None`

```diff
-            let below = Seq::try_from(oldest.metadata.seq.get() - 1).ok();
+            let below = Seq::try_from(oldest.metadata.seq.get() - 1).ok().or(Some(oldest.metadata.seq));
```
Caught by
`buffer::tests::prefill::given_an_early_stop_whose_oldest_row_is_the_first_sequence_then_there_is_no_floor`.

### 3. `held` built from the oldest entry at both ends

```diff
-            .zip(self.entries.back())
+            .zip(self.entries.front())
```
(`buffer/event_buffer.rs`) Caught by the golden script test and 10 others,
e.g. `buffer::tests::reader_buffer::given_three_rows_taken_then_the_watermark_is_the_last_and_the_stats_count_them`.

### 4. `first_above` compares strictly

```diff
-            .partition_point(|entry| Some(entry.metadata.seq) <= position)
+            .partition_point(|entry| Some(entry.metadata.seq) < position)
```
Caught by 11 tests, e.g.
`buffer::tests::reader_buffer::a_read_finds_the_first_entry_above_the_position`.

### 5. A position of `None` is never below the floor

```diff
-        let (outcome, queued) = if position < floor {
+        let (outcome, queued) = if position.is_some() && position < floor {
```
(`buffer/reader_buffer.rs`) Caught by
`buffer::tests::reader_buffer::given_evicted_rows_then_a_read_below_the_floor_says_so_and_one_at_the_floor_finds_the_oldest_entry`,
the golden script test and a prefill test.

### 6. `age()` measured on the wall clock

```diff
-        self.at_instant
-            .saturating_duration_since(self.since_instant)
+        Duration::try_from(self.at - self.since).unwrap_or_default()
```
(`reader_error.rs`) Caught by
`reader_error_log::tests::clock_tests::given_a_wall_clock_set_back_or_forward_during_a_problem_then_the_level_follows_the_monotonic_age`,
`..._given_an_unknown_overdue_age_and_a_wall_clock_set_forward_then_the_alert_follows_the_monotonic_age`
and
`reader_failure::tests::given_a_wall_clock_set_back_between_attempts_then_the_age_is_the_monotonic_time_since_the_first`.

### 7. `problem_escalated` strict at the five-minute boundary

```diff
-    at.saturating_duration_since(since) >= READER_ERROR_ESCALATION
+    at.saturating_duration_since(since) > READER_ERROR_ESCALATION
```
Caught by 5 tests, e.g.
`reader_error_log::tests::given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes`.

### 8. Unknown overdue age alerts at exactly the threshold

```diff
-        return failure.age() > ERASURE_OVERDUE_ALERT;
+        return failure.age() >= ERASURE_OVERDUE_ALERT;
```
Caught by 4 tests, e.g.
`reader_error_log::tests::given_a_failed_run_then_the_rule_reads_the_measurements_or_the_time_failing_and_not_both`.

### 9. `record` takes the monotonic start from this attempt, not the first

```diff
-            since_instant: since.monotonic,
+            since_instant: now.monotonic,
```
(`reader_failure.rs`) Caught by
`reader_failure::table_tests::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it`
and
`reader_failure::tests::given_a_wall_clock_set_back_between_attempts_then_the_age_is_the_monotonic_time_since_the_first`.

### 10. `record` takes the wall-clock start from this attempt

```diff
-            since: since.wall,
+            since: now.wall,
```
Caught by 6 tests, e.g.
`reader_failure::tests::given_failures_in_a_row_then_each_has_the_first_ones_time_the_next_count_and_a_doubled_delay`.

### 11. The level passes the instants in the wrong order

```diff
-        (Next::RetryIn(_), _) => problem_escalated(failure.since_instant, failure.at_instant),
+        (Next::RetryIn(_), _) => problem_escalated(failure.at_instant, failure.since_instant),
```
(`reader_error_log.rs`) Caught by 5 tests, e.g.
`reader_error_log::tests::given_a_problem_that_has_lasted_the_threshold_then_it_logs_at_error`.

### 12. `ReaderBuffer::stats` leaves the watermark at the buffer's `None`

```diff
         BufferStats {
-            watermark: self.watermark,
             ..self.buffer.stats()
         }
```
Caught by 11 tests, e.g.
`buffer::tests::prefill::prefill_does_not_move_the_watermark`.

### 13. `age()` with its operands swapped

```diff
-        self.at_instant
-            .saturating_duration_since(self.since_instant)
+        self.since_instant.saturating_duration_since(self.at_instant)
```
Caught by 8 tests, including both clock tests.

### 14. Unknown overdue age judged by the five-minute escalation rule

```diff
-        return failure.age() > ERASURE_OVERDUE_ALERT;
+        return problem_escalated(failure.since_instant, failure.at_instant);
```
Caught by 4 tests, e.g.
`reader_error_log::tests::given_a_failed_erasure_run_then_it_is_logged_at_error_exactly_when_the_overdue_rule_holds`.

### 15. Eviction sets the floor to the next remaining entry

```diff
-            self.floor = Some(oldest.metadata.seq);
+            self.floor = self.entries.front().map(|e| e.metadata.seq);
```
(`buffer/event_buffer.rs`) Caught by 11 tests, e.g.
`buffer::tests::event_buffer::given_one_byte_over_the_bound_then_the_oldest_entry_is_evicted_and_the_floor_is_its_sequence`.

### 16. Prefill of a single-row early stop leaves the floor at `None`

```diff
-            let below = Seq::try_from(oldest.metadata.seq.get() - 1).ok();
+            let below = Seq::try_from(oldest.metadata.seq.get() - 1).ok().filter(|_| newest_first.len() > 1);
```
Caught by
`buffer::tests::golden::every_script_with_a_rust_form_gives_the_stats_floor_and_reads_go_recorded_after_each_step`.

## Considered and not run

- `StoreError::kind` for `TableNameError`, `ApplySchemaError` and `Error`:
  the only correct value is `Other`, and any other kind is refused by
  `error::tests::given_each_refused_table_name_then_its_kind_is_other_alone_and_in_the_crate_error`
  and by `assert_kind_other` in the database tests (every
  `ApplySchemaError` step, and the table name refusal through `Error`).
  An `Error::kind` that returns `Other` without delegating gives the same
  results for every error that exists, so it is not a wrong
  implementation.
- `Instant::duration_since` in place of `saturating_duration_since` in
  `age()` or `problem_escalated`: since Rust 1.60 `duration_since`
  saturates too, so the results are the same.
- `Timestamp::now` reading a local-offset wall clock: refused by
  `reader_failure::tests::now_reads_the_wall_clock_and_the_monotonic_clock_at_once`,
  which checks the offset is UTC and that both readings fall within the
  readings taken around the call.
- `None` watermark logged as something other than 0: refused by
  `reader_error_log::tests::clock_tests::given_no_watermark_then_the_record_writes_gos_zero`,
  for the stopped record and the retried record.

## Class (c) variants that passed

None.
