Commit: f27d751c119625d5b4571bf9d7026122b1824db1
Verdict: capped

# Slice E3: test adversary, round 2 (the last)

I reviewed f27d751 on slice-E3, against Go `/home/user/gotoes` at d9c89c7,
in a detached worktree. Each wrong implementation was run with
`CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres
--no-fail-fast`. The baseline is 641 tests, all of which pass. Every change
was reverted, and the worktree has been removed.

- **The 20 survivors of round 1 are all caught now.**
- **I tried 6 new wrong implementations on the code changed since
  0353d0b. 3 passed:** 2 of class (a) and 1 of class (b).

This is round two, so the verdict is `capped`.

## Round 1 (0353d0b): fail, 20 survivors, now each caught

| Variant | Wrong implementation | Caught at f27d751 by |
|---|---|---|
| a01 | a `LatestN` start ignores the filters | `selection_tests::given_a_filter_then_the_latest_n_are_the_latest_that_match_it` |
| a02 | at-least check against `MAX(seq)` | `selection_tests::given_at_least_a_rolled_back_sequence_then_the_read_is_not_refused` |
| a03 | boundaries ignore `to_seq` | `selection_tests::given_an_upper_bound_then_the_boundary_is_the_latest_of_its_type_at_or_below_it` |
| a05 | no fill waits | `seam_tests::given_a_held_sequence_directly_above_the_watermark_then_the_read_waits_in_its_fill_not_by_polling` |
| a07 | `missing < bound` | `fill_tests::given_a_cached_watermark_below_a_sequence_erased_at_the_persisted_watermark_then_it_is_passed` |
| a09 | watermark starts at the start, not the persisted watermark | both `watermark_read_tests` relay tests, whose relay is now used |
| a14 | an error ends the stream | `stream_error_tests` (3 tests) |
| a15 | rows that do not scan are skipped | `stream_error_tests` (2 tests) |
| a16 | a scan failure drops the events before it (redone on the new code) | `stream_error_tests::given_a_row_that_does_not_read_then_the_events_before_it_come_and_then_its_error_on_every_poll` |
| a17 | a historical end is not terminal | `selection_tests::given_a_read_to_its_end_then_the_stream_is_terminated_and_stays_ended` |
| a18 | the time start is not rounded | `selection_tests::given_a_time_start_half_a_microsecond_after_an_event_then_it_is_rounded_up_past_it` |
| a19 to a22 | expiry, agent or key fields wrong in a read event | `selection_tests::given_an_event_with_every_field_then_the_read_gives_each_as_appended` |
| a23 | the snapshot ignores its filters | `snapshot_tests::given_filters_then_the_snapshot_holds_only_the_events_they_match` |
| a24 | boundaries not deferred with `at_least` | `selection_tests::given_at_least_then_the_boundary_is_read_at_the_first_poll_not_when_the_query_is_made` |
| a27 | every failed fill statement is treated as a refusal | `fill_tests::given_a_fill_that_fails_otherwise_then_the_read_fails_naming_the_sequence` |
| a29 | a failed boundary read gives an empty stream | `selection_tests::given_no_table_when_a_boundary_is_read_then_the_stream_is_refused_with_its_error` |
| a32 | the fill warning is given once per store | `refusal_tests::given_two_reads_on_one_store_when_each_fill_is_refused_then_each_read_warns_once` |

## Round 2: new wrong implementations

### Caught

| Variant | Wrong implementation | Caught by |
|---|---|---|
| b03 | time start `replace_offset(UTC)` in place of the conversion | `query_sql::tests::given_a_time_start_when_built_then_it_uses_an_inclusive_utc_parameter` |
| b04 | time start sent with its own offset | the same test |
| b05 | scan and connection errors written without their cause chain | `stream_error_tests::given_a_row_that_does_not_read_…_on_every_poll` |

I read `conflict_reason` and `batch_position` (f27d751).
`error/tests.rs` and `duplicate_tests.rs` pin each arm with distinct
values, for example position 3 against batch index 1. I found no wrong
implementation of them that passes.

### Survivors

#### b01: a failing first row's error is not kept (class b)

```diff
--- a/crates/gotoes-postgres/src/ordered_reader.rs
@@ next_batch_below
         if let Some(failure) = failure {
-            self.failure = Some(failure.clone());
             if events.is_empty() {
                 return Err(Error::Read(failure));
             }
+            self.failure = Some(failure);
             return Ok(events);
         }
```

No test caught it.

- **What Go does:** `readMatching` sets `r.failure` whether or not events
  came before the row. Every later `nextBatchBelow` returns that failure.
- **What the variant does:** when the first row fails, the next poll reads
  the table again. While the row is unchanged, it gives the same error
  again, so the existing test passes.
- **When the results differ:** if the row is erased or corrected between
  polls, the stream goes on with later events where Go keeps failing.
- **Why class (b):** it needs a row that does not scan, which is the same
  input outside realistic use as round 1's a15 and a16.

**Test that would refuse it:** a first row that does not read gives its
error. Then update the row's `created` to a valid time, poll again, and
assert the same error.

#### b02: the at-least target is cleared before it is checked (class a)

```diff
--- a/crates/gotoes-postgres/src/ordered_reader/start.rs
@@ refuse_uncommitted
-        let Some(wanted) = self.selection.at_least else {
+        let Some(wanted) = self.selection.at_least.take() else {
             return Ok(());
         };
         let highest = self.store.highest_assigned().await?;
         if highest.is_some_and(|highest| wanted <= highest) {
-            self.selection.at_least = None;
             return Ok(());
         }
```

No test caught it.

- **The refused poll is right:** the first poll of a read whose `at_least`
  has not been assigned gives `SequenceNotCommitted`.
- **The next poll is wrong:** under the `QueryStream` rule, an error does
  not end the stream, so the next poll runs `start` again. That poll now
  has no target and reads without the check.
- **What Go does:** it marks the outcome done only on success
  (`awaitAtLeast`, `atLeastOutcome.done`), so every poll is refused until
  the sequence is assigned.
- **Why class (a):** `take()` is the idiomatic slip. A read-your-writes
  reader that polls on after the error gets a read without its guarantee.

**Test that would refuse it:** in
`given_at_least_a_sequence_never_assigned_then_the_read_is_refused_…`,
poll one stream twice. Both items should be `SequenceNotCommitted`.

#### b06: a connection failure is not named by the call that needed it (class a)

```diff
--- a/crates/gotoes-postgres/src/store/read.rs
@@ rows_in
-            Err(error) => return Err(ReadError::connection(context, error)),
+            Err(error) => return Err(ReadError::connection("take a connection", error)),
--- a/crates/gotoes-postgres/src/store/contiguity.rs
@@ fill
-            ReadError::connection(format!("fill gap at sequence {missing}"), error)
+            ReadError::connection("take a connection", error)
```

No test caught it.

- **What 5d40f04 changed:** it gave these failures Go's texts, which name
  the statement whose `database/sql` call took the connection. Examples
  are `get event by sequence: …`, `fill gap at sequence N: …` and
  `look up the sequence of T.seq on primary: …`.
- **What no test does:** none makes the source fail, so none reads the
  text. This variant restores round 1's text and passes.
- **Why class (a):** a pool timeout or a server that is down is a
  realistic input, and the text is what an application logs or the
  server returns.

**Test that would refuse it:** a `ConnectionSource` whose `connection()`
fails (the seam tests already wrap one). Assert the texts of
`event_by_seq`, of a historical read, of a fill (the source fails only
for the fill's connection) and of an `at_least` read's sequence lookup.

## Class (c) variants that passed

None.

## Entries for TIDY.md

1. `reviews/E3/adversary.md`, b02, class (a): the at-least target is
   cleared before its check. A refused read's next poll then reads
   without the check. **Test needed:** poll one stream twice with
   `at_least` above every sequence assigned; both items are
   `SequenceNotCommitted`.
2. `reviews/E3/adversary.md`, b06, class (a): connection failures are not
   named by the call that needed the connection. **Test needed:** a
   `ConnectionSource` that fails, asserting Go's text for `event_by_seq`,
   a historical read, a fill and the at-least sequence lookup.
3. `reviews/E3/adversary.md`, b01, class (b): a failing first row's error
   is not kept, so a later poll reads again. **Test needed:** after the
   first row's error, correct the row and poll again; the same error
   comes back.
