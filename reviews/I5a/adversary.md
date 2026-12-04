Commit: bc6b2cfb97250b8014abb6ea8fc063f72349a46f
Verdict: pass

The code is identical to 5314fc19a16de88665df1fbb40ae04ea930a4ac5, checked
with git. `git diff 5314fc1 bc6b2cf` touches only `MAPPING.md`, `TIDY.md`,
`reviews/I5a/cold.md` and `reviews/I5a/fidelity.md`. Nothing changed under
`crates/`, `golden/` or `scripts/`, or in `Cargo.toml` or `Cargo.lock`. The
confirmation at 5314fc1 below therefore holds for this commit, and no tests
were run again.

# Test-adversary review of slice I5a, round 2, confirmed after the merges of main

## Confirmation at 5314fc19a16de88665df1fbb40ae04ea930a4ac5

5314fc1 merges main at 74053de (slice I4) into slice-I5a. I4 changes
`gotoes-authorise`, `MAPPING.md` and `TIDY.md`.
`git diff 90e1e75 5314fc1 -- crates/gotoes-postgres` is empty. No new
variants were tried.

Unchanged, the commit passes all 430 tests. All round-1 and round-2 diffs
applied cleanly with `git apply`. Each attempt was run with
`timeout 300 cargo nextest run -p gotoes-postgres --no-fail-fast`:
- all 31 round-1 wrong implementations are still refused, each by as many
  failing tests as at 90e1e75;
- F1 and F2 are still refused, each by 17 tests;
- E1 and E6 still pass, and still give the same result for every input.

No class (a), (b) or (c) variant passes.


## Confirmation at 90e1e754e3670bf951ac8b1cc286fc2febaba201

The slice was brought up to the new main: merge commit 9921f3a of
origin/main at f3bf678 (slice I1), then 90e1e75, which removes
`handover/I5a.md`. No new variants were tried at this commit.

Unchanged, the commit passes all 430 tests. Round 2 counted 433. All the
merged changes inside the crate are in `buffer/` and `internal_row/` (slice
I1): its buffer tests were reduced, and none of those tests covers a
behaviour of this slice.

Each attempt was run with
`timeout 300 cargo nextest run -p gotoes-postgres --no-fail-fast`. The
round-1 and round-2 diffs all applied cleanly with `git apply`, and none had
to be redone by hand.
- All 31 round-1 wrong implementations are still refused, each by the same
  number of failing tests as before.
- Round 2's F1 and F2 (the schema check deriving constraint or index names
  from a fixed table) are still refused, each by 17 tests.
- E1 and E6 still pass, and they still give the same result for every input.

No class (a), (b) or (c) variant passes.

## Round 2 (eee506c410452adeb9eee1c03ac45c045858d214)

Between round 1 (6759043) and this commit, only tests and records changed.
`git diff 6759043 eee506c` shows no change outside test files and `.md`
files. Three tests changed:
- the append statement tests and the schema-check golden tests now check
  the cases with a refused table name under an accepted name put in its
  place;
- `reader_failure::tests::given_a_second_failure_with_another_step_and_cause_then_the_problem_goes_on_with_them`
  now checks by address that the cause's error value is the one given.

The unchanged commit passes all 433 tests. Each round-1 diff below was
applied again with `git apply` and run with
`timeout 300 cargo nextest run -p gotoes-postgres --no-fail-fast`:
- all 31 round-1 wrong implementations are still refused, each by the same
  number of failing tests as in round 1;
- E1 and E6 still pass, and are still equivalent.

New attempts on the code the changed tests reach:

F1. The schema check compares constraint names derived from a fixed table:
```diff
-            let name = constraint_name(table_name.as_str(), want.suffix);
+            let name = constraint_name("events", want.suffix);
```
Caught by `schema_check::catalogue_tests::given_the_rows_of_a_table_of_another_name_then_every_index_and_constraint_is_missing`,
`schema_check::tests::given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference`
and others.

F2. The same for index names (`index_name("events", want.suffix)`). Caught
by `schema_check::tests::given_a_column_the_operator_added_then_the_table_is_accepted`,
`schema_check::catalogue_tests::given_the_rows_in_another_order_then_the_result_is_the_same`
and others.

`ReaderProblem::record` returning a new cause with the same text instead of
the one given would be a deliberate edit. The new address check now refuses
it.

No class (a), (b) or (c) variant passed in round 2.

## Round 1 (67590438ed5bab08a4128918b481d655b387cd75)

Base 6fbc6a026766dc5a8c6a51bdcf4f0d18c2e95f9c. Every attempt was applied in a
scratch worktree and run with
`timeout 300 cargo nextest run -p gotoes-postgres --no-fail-fast` (433 tests,
the database tests included). The unchanged commit passes all 433.

31 wrong implementations were tried. Every one was refused by at least one
test. Two further edits passed, and both are equivalent: no input gives a
different result (see "Equivalent edits").

## TableName and TableNameError

A1. `TryFrom<String>` skips the check:
```diff
-        validate_table_name(&table_name)?;
         Ok(Self(table_name))
```
Caught by `table_name::tests::a_refused_table_name_is_refused_the_same_way_whichever_way_it_is_made`.

A2. `Display` ignores width and padding:
```diff
-        formatter.pad(&self.0)
+        formatter.write_str(&self.0)
```
Caught by `table_name::tests::a_table_name_is_written_read_and_compared_as_the_name_it_holds`.

Other boundaries were read against the tests and not run: a digit allowed
first is refused by `a_digit_is_refused_first_and_accepted_anywhere_after`;
`<` for `<=` at 63 bytes by `a_name_of_32_bytes_is_the_longest_accepted_whatever_its_characters`;
the length checked before the characters by
`a_character_refused_in_a_name_that_is_also_too_long_is_reported_and_not_the_length`;
a 0-based position by `each_refusal_is_its_own_error_value`.

## SQL builders taking &TableName (the argument ignored, a fixed name written)

D1. `erase_expired_statement` writes `events`:
```diff
-            "\n\t\tDELETE FROM {table_name}\n\t\tWHERE seq IN (\n\t\t\tSELECT seq FROM {table_name}...
+            "\n\t\tDELETE FROM events\n\t\tWHERE seq IN (\n\t\t\tSELECT seq FROM events...
```
Caught by `erasure::golden_tests::given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos`.

D2. The overdue read writes `events`:
```diff
-            "\n\t\tSELECT min(erasure_expires_at) FROM {table_name}...
+            "\n\t\tSELECT min(erasure_expires_at) FROM events...
```
Caught by `erasure::golden_tests::given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos`.

D3. The aggregate erasure writes `events`:
```diff
-            "\n\t\tDELETE FROM {table_name}\n\t\tWHERE owner = $1...
+            "\n\t\tDELETE FROM events\n\t\tWHERE owner = $1...
```
Caught by `erasure::golden_tests::given_each_erase_aggregate_call_go_was_given_then_the_statement_or_refusal_is_gos`.

D4. The mismatched-checkpoint message writes `quote_events`:
```diff
-            "watermark checkpoint {id} at sequence {seq} in {table_name} claims sequence {claimed}"
+            "watermark checkpoint {id} at sequence {seq} in quote_events claims sequence {claimed}"
```
Caught by `checkpoint::tests::every_golden_stored_checkpoint_is_read_as_go_reads_it`.

D5. The same for the message about a payload that does not decode. Caught by
`checkpoint::tests::every_golden_stored_checkpoint_is_read_as_go_reads_it` and
`checkpoint::tests::the_four_times_go_accepts_outside_rfc_3339_are_refused_as_not_decoding`.

D6. The gap-marker insert writes `quote_events`:
```diff
-         \t\tINSERT INTO {table_name} (seq, id, ...
+         \t\tINSERT INTO quote_events (seq, id, ...
```
Caught by `gap_marker::tests::every_golden_message_is_the_text_go_builds`.

## apply_schema and ApplySchemaError

B7. The lock step's failure reported as the drop step:
```diff
-        .map_err(|source| ApplySchemaError::LockForRetiredColumnMigration { source })?;
+        .map_err(|source| ApplySchemaError::DropRetiredColumns { source })?;
```
Caught by `database_tests::apply_schema_failure_tests::given_another_session_reading_the_table_when_applied_then_the_lock_step_times_out`.
Each of the other three migration steps, and CreateTable, has its own
database test that matches the variant (read, not run).

## Error

B1. The wrapped TableNameError given as the source, so `source` is not transparent:
```diff
-            Self::TableName(error) => std::error::Error::source(error),
+            Self::TableName(error) => Some(error),
```
Caught by `error::tests::given_a_refused_table_name_then_the_error_holds_it_with_its_text_and_no_source`.

B2. The same for ApplySchemaError:
```diff
-            Self::ApplySchema(error) => std::error::Error::source(error),
+            Self::ApplySchema(error) => Some(error),
```
Caught by `public_api::database_tests::given_only_public_items_then_a_failed_statement_is_matched_and_converted`.

## ReaderErrorCause

A7. SQLSTATE read only from the top error, without walking the chain:
```diff
-        next = current.source();
+        next = None;
```
Caught by `database_tests::reader_error_tests::given_a_cause_whose_chain_holds_a_server_error_then_its_sqlstate_is_found_in_the_chain`
and `..._given_a_joined_cause_then_its_sqlstate_is_the_first_found_in_gos_order`.

A8. A bare `DbError` not recognised:
```diff
-            .and_then(tokio_postgres::Error::code)
-            .or_else(|| current.downcast_ref::<DbError>().map(DbError::code));
+            .and_then(tokio_postgres::Error::code);
```
Caught by `database_tests::reader_error_tests::given_a_cause_whose_chain_holds_a_server_error_then_its_sqlstate_is_found_in_the_chain`.

C13. The search starts at the source and skips the error itself:
```diff
-    let mut next = Some(error);
+    let mut next = error.source();
```
Caught by the same test.

A10. A joined cause takes the measurement's SQLSTATE before the run's:
```diff
-        let sqlstate = run.sqlstate.or_else(|| first_sqlstate(&*measure_error));
+        let sqlstate = first_sqlstate(&*measure_error).or(run.sqlstate);
```
Caught by `database_tests::reader_error_tests::given_a_joined_cause_then_its_sqlstate_is_the_first_found_in_gos_order`.

A31. A joined cause searches only the run's error:
```diff
-        let sqlstate = run.sqlstate.or_else(|| first_sqlstate(&*measure_error));
+        let sqlstate = run.sqlstate;
```
Caught by the same test.

C1. `source()` returns the last error and not the first:
```diff
-        self.errors.first().map(|error| &**error as _)
+        self.errors.last().map(|error| &**error as _)
```
Caught by `reader_error::tests::given_a_failed_run_whose_measurement_failed_then_the_cause_holds_both_errors_in_gos_order`.

C2. `errors()` yields only the first:
```diff
-        self.errors.iter().map(|error| &**error)
+        self.errors.iter().take(1).map(|error| &**error)
```
Caught by the same test and by `database_tests::reader_error_tests::given_a_joined_cause_then_its_sqlstate_is_the_first_found_in_gos_order`.

## ReaderProblem::record and Retry

B3. The back-off count is reset after it is incremented, not before:
```diff
+        self.back_off = self.back_off.saturating_add(1);
         if progressed { self.back_off = 0; }
-        self.back_off = self.back_off.saturating_add(1);
```
Caught by `reader_failure::tests::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again`
and `reader_failure::table_tests::given_every_run_then_each_failed_attempt_is_recorded_as_go_records_it`.

B4. `since` is moved to every attempt:
```diff
-        let since = *self.since.get_or_insert(now);
+        self.since = Some(now); let since = now;
```
Caught by five tests, including `reader_failure::tests::given_failures_in_a_row_then_each_has_the_first_ones_time_the_next_count_and_a_doubled_delay`.

B5. The delay set from the attempt count and not the back-off count:
```diff
-            Retry::BackOff => Next::RetryIn(self.retry_delay()),
+            Retry::BackOff => Next::RetryIn(reader_retry_delay(count.get())),
```
Caught by `reader_failure::tests::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again` and the table test.

B6. `end` leaves the back-off count as it is:
```diff
-        *self = Self::default();
+        self.since = None; self.attempts = None;
```
Caught by `reader_failure::tests::given_the_problem_ended_then_the_next_failure_begins_a_new_one`,
`..._given_no_failed_attempt_then_the_delay_is_the_first` and the table test.

C19. Only `Retry::BackOff` counts toward the back-off:
```diff
-        self.back_off = self.back_off.saturating_add(1);
-            Retry::BackOff => Next::RetryIn(self.retry_delay()),
+            Retry::BackOff => { self.back_off = self.back_off.saturating_add(1); Next::RetryIn(self.retry_delay()) }
```
Caught by `reader_failure::tests::given_an_attempt_with_its_next_and_its_measurement_then_the_error_carries_them_as_given`.

C20 and C21. An attempt that moved the watermark also restarts `since`
(`self.since = Some(now)` in the `progressed` branch, or the returned `since`
replaced by `now`). Caught by
`reader_failure::tests::given_an_attempt_that_moved_the_watermark_then_the_problem_goes_on_and_the_delay_starts_again` and the table test.

E7. An attempt that moved the watermark also restarts the attempt count
(`self.attempts = Some(NonZeroU32::MIN)` in the `progressed` branch). Caught by the same two tests.

## Default log record (reader_error_log.rs)

B8. Unknown overdue alerts from exactly one hour of failing (`>=` for `>`).
Caught by four tests, including the level table
`reader_error_log::table_tests::given_every_case_of_the_level_table_then_the_level_message_and_keys_are_gos`.

B9. Escalation only after more than five minutes (`>` for `>=`). Caught by
five tests, including `reader_error_log::tests::given_a_problem_then_it_has_escalated_once_it_has_lasted_five_minutes`.

B10. The erasure alert ignores the previous run's measurement:
```diff
     overdue_age(Some(report.overdue)) > ERASURE_OVERDUE_ALERT
-        && overdue_age(report.previous) > ERASURE_OVERDUE_ALERT
```
Caught by four tests, including the level table.

C4. `overdue` written as `unknown` when no row is due as well as when the
measurement failed. Caught by
`reader_error_log::table_tests::given_every_whole_record_then_each_attribute_has_gos_key_and_value_in_gos_order`.

E8. A stopped erase step logged at the erasure level and not at Error:
```diff
+        (Next::Stopped, ReaderStep::Erase(_)) => erasure_overdue_alerting(reader_error),
         (Next::Stopped, _) => true,
```
Caught by the level table and `reader_error_log::tests::given_a_stopped_erase_step_then_it_is_logged_as_the_reader_stopped`.

## Equivalent edits (passed, no wrong result)

E1. `.rev()` removed from `longest_derived_identifier`. `.rev()` only
decides which name is returned when several share the greatest length.
With the current schema the longest derived name,
`idx_<t>_owner_schema_type_seq_desc`, is the only one of its length, so the
result is the same for every table name. The edit would matter only if the
schema later gained a suffix of the same length; it is not a wrong
implementation today.

E6. The `tokio_postgres::Error` downcast removed from `first_sqlstate`,
leaving only `DbError`. A driver error's `source()` is its `DbError`, so the
walk down the chain finds the same code one step later. The result is the
same for every input.

## Class (c) variants that passed

None.

## Not covered by this run

nextest does not run doctests. The examples in `TableName`, `Error`,
`ReaderError` and `apply_schema` (`no_run`) are compiled only by
`cargo test --doc`, which `scripts/check` would have to run. This review did
not depend on them.
