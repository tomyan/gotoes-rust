Commit: 1c5c8a603d6d2c4c41691e7a04d2ce388714ea31
Verdict: fail

# Adversary review of slice P7, second round (the store's buffer of recent events)

Base: ef601ae5b80f4ffe193d01887e2636ffbbd5acc1 (slice P5's reviewed head). Go
reference: `postgresstore` at 9bdd029 (`buffer.go`, `shared_reader_buffer.go`,
`buffer_erase.go`).

Method: 90 wrong implementations of `crates/gotoes-postgres/src/buffer/`,
each applied alone in a scratch worktree of the commit and run against
`timeout 200 cargo nextest run -p gotoes-postgres` (228 tests; the unmodified
commit passes all of them). Every attempt of the first round was re-tried,
and fresh ones were made across the whole input surface: sequence values
(non-positive, the lowest, the highest), sets of erased keys, counts
(entries, bytes, the prefill's rows), order of rows and of calls, and the
boundaries of each comparison. Each family that passed was then run against
four probe tests written in the scratch worktree (not committed); each probe
passes on the commit and refuses every member of its family.

Result: 70 caught, 20 passed. Of the 20: eleven are class (b) in four
families (findings 1 to 4); two are bound-only or class (c); seven are not
wrong for any input the contract allows. The first round's class (a)
finding (prefill sets the floor whether or not the read stopped early) is
now refused, in all three forms, by
`prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
and the golden file. Every first-round class (b) and (c) variant is now
caught except the eviction `max` (finding 4), which was "not reachable" then
and is reachable now that the floor wraps.

The verdict is fail because class (b) variants passed. No class (a) variant
passed.

## Wrong implementations that passed

### 1. Sequences at or below zero: class (b), six variants

Every test and golden script uses sequences of 1 and above, except the
wrapping test at `i64::MIN`. A clamp at zero anywhere a sequence or the
floor is handled passes. Go applies none: `Seq - 1`, `floor = Seq`,
`watermark = Seq`, `position < floor` on plain int64.

```diff
# r37: prefill
-            self.buffer.floor = oldest.metadata.seq.wrapping_sub(1);
+            self.buffer.floor = (oldest.metadata.seq.wrapping_sub(1)).max(0);
# n1: eviction
-            self.floor = oldest.metadata.seq;
+            self.floor = oldest.metadata.seq.max(0);
# n3: take
-        self.watermark = seq;
+        self.watermark = seq.max(0);
# n4: read reports the floor
-            floor: self.buffer.floor,
+            floor: self.buffer.floor.max(0),
# n6: read judges "below"
-        let (outcome, queued) = if position < self.buffer.floor {
+        let (outcome, queued) = if position < self.buffer.floor.max(0) {
# n7: first_above
-            .partition_point(|entry| entry.metadata.seq <= seq)
+            .partition_point(|entry| entry.metadata.seq <= seq.max(0))
```

(`cover(watermark.max(0))` and "floor 0 for an oldest row at or below 0"
in the `if seq > 0` form are caught, by the golden file and the wrapping
test.)

Why (b): each is a plausible "a sequence or floor is never negative" guard,
but a PostgreSQL store's sequences start at 1, so they change results only
for rows at sequence 0 or below.

Test needed (refuses all six): one script on non-positive sequences. The
probe used: bound 20, `cover(-4)`, a prefill that stopped early with rows
-6, -7 of 10 bytes (floor -8), then `take` -5 and -3 of 10 bytes (two
evictions, floor -6); stats `(2, 20, -5, -3, -3)`; `read(-7)` is
`BelowFloor` with floor -6 and `queued` 2; `read(-6)` finds -5 with floor
-6, `queued` 1, watermark -3; `read(-5)` finds -3 with `queued` 0. Better
still, a golden script of the same shape, or random golden scripts that
start at a random sequence that may be 0 or below.

### 2. A prefill that read every row resets what the buffer held: class (b), two variants

```diff
# p3
+        if !stopped_early { self.buffer.floor = 0; }
         if let (true, Some(oldest)) = (stopped_early, newest_first.last()) {
# p4: the fill starts from an empty buffer
+        self.buffer = EventBuffer::new(self.buffer.bound());
         if let (true, Some(oldest)) = (stopped_early, newest_first.last()) {
```

(p4 adds a `bound()` accessor to `EventBuffer`.)

Go's `prefill` changes the floor only when the read stopped early, and adds
the rows to whatever is held. p3 is a natural reading of Go's comment
("otherwise the buffer holds every row there is"). The tests give a prefill
on a buffer that already holds a floor above 0 only when it stopped early
(`given_a_higher_floor_held_then_an_early_stop_sets_the_floor_below_its_oldest_row`).
Why (b): Start runs the prefill once on a new buffer, whose floor is 0 and
which holds nothing, so the store does not send this order of calls.

Test needed (refuses both): bound 10, `take` 1 to 6 of 10 bytes (floor 5,
entry 6), `begin_read`, `prefill(vec![], false)`, `end_read`; the floor is
still 5 and the stats are `(1, 10, 6, 6, 6)`.

### 3. `cover` ends the read in progress: class (b), two variants

```diff
# c1
     pub(crate) fn cover(&mut self, watermark: i64) {
         self.watermark = watermark;
+        self.erased_while_reading.clear();
# c2
         self.watermark = watermark;
+        self.reading = false;
```

Go's `takeRows` calls `cover(to)` just before its deferred `endRead`, so
merging the two is a plausible restructure; Go's `cover` changes only the
watermark. No test calls `cover` between `begin_read` and a later `take` or
`drop_erased`. Why (b): the store does not make that call order.

Test needed (refuses both): `begin_read`, `drop_erased({5})`, `cover(4)`,
`drop_erased({6})`, `take(entry(5, 10))`, `take(entry(6, 10))`, `end_read`;
no entry is held and the watermark is 6.

### 4. Eviction never lowers the floor: class (b)

```diff
-            self.floor = oldest.metadata.seq;
+            self.floor = self.floor.max(oldest.metadata.seq);
```

The first round counted this as not wrong for any reachable state. It is
reachable now: the commit's wrapping floor (prefill stopped early at
`i64::MIN` gives floor `i64::MAX`) leaves the floor above the entries, and
so does a full prefill of rows below a floor already held (finding 2's
call order). Go sets the floor to the evicted sequence. Why (b): only those
inputs reach it.

Test needed: bound 0, `cover(3)`, `prefill(vec![entry(i64::MIN, 0)], true)`
(floor `i64::MAX`), `take(entry(i64::MIN + 1, 1))`; the floor is `i64::MIN`
and `read(0)` is `Nothing`. The probe of finding 1 also refuses it in
the clamp form (n1).

## One test for the whole surface

All four families are call orders or values that the store does not
produce but that the type accepts. The golden random scripts follow the
store's order only (`begin_read`, `take`, `cover`, `end_read`, erasures,
reads) and start at sequence 1. Random golden scripts that also draw
`prefill` (stopped early or not) at any point, `cover` inside a read, and a
starting sequence that may be 0, negative or near `i64::MIN`, would refuse
the four families and the like variants still unwritten. The four unit
tests above name each behaviour.

## Bound beyond every size the tests use, and class (c) (not counted)

- r34 `prefill` stops adding rows once more than three sequences were
  erased during its read: class (c) and bound-only. The tests give a prefill
  0, 1 and 2 erased sequences and reads that take rows up to 6.
  ```diff
           for entry in newest_first.into_iter().rev() {
  +            if self.erased_while_reading.len() > 3 { break; }
               self.add_unless_erased(entry);
  ```
  Test that would refuse it: a prefill during whose read four or more
  sequences are erased and whose other rows are all held.
- p5 `prefill` adds only the newest 1000 rows it is given
  (`newest_first.into_iter().take(1000).rev()`): bound-only. Go's limit is in
  the query (`LIMIT 1000`), so the store never gives more; the tests give
  from 0 to 1000 rows. Test that would refuse it: a prefill given 1001 rows
  holds all 1001 (bound permitting).

## Passed, but not wrong for any input the contract allows (not counted)

- f_evict_room_first: eviction before the push, `while bytes + new > bound
  && !entries.is_empty()`. Equal to Go's push-then-evict in every case.
- f_stats_bytes_recount: `bytes` in the stats summed from the entries. The
  counter always equals that sum.
- o3: `prefill` sorts the rows by sequence. Equal for rows given newest
  first, as the contract says.
- s2, t2, t3: the erased set consulted only while `reading`, or `take`
  adds directly when no read is in progress. The set is empty whenever
  `reading` is false.
- t1: `take` sets the watermark before it adds the row. Same result.

## Caught by the tests (70)

Each line gives the variant, the number of tests that failed, and one unit
test among them (or "golden only": only
`buffer::tests::golden::every_script_gives_the_stats_floor_and_reads_go_recorded_after_each_step`).
Prefix `e`/`f` is `EventBuffer` and the default bound; `r`, `n`, `o`, `b`,
`s`, `p`, `d` are `ReaderBuffer`. The `r` and `e` numbers match the first
round's list in order; `r23a`-`c` are the first round's class (a) finding,
`r24`-`r33` its findings 2 to 11, `r35` the queued count below the floor.

- e1_evict_ge: 10 tests; `erasure::given_an_erased_row_larger_than_the_bound_then_it_evicts_nothing`
- e2_evict_to_empty: 4 tests; `event_buffer::given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing`
- e3_evict_once: 3 tests; `event_buffer::given_a_row_that_needs_several_evictions_then_the_floor_is_the_last_sequence_evicted`
- e4_floor_newoldest_minus1: 2 tests; `event_buffer::given_a_row_that_needs_several_evictions_then_the_floor_is_the_last_sequence_evicted`
- e5_floor_plus_one: 3 tests; `event_buffer::given_a_row_that_needs_several_evictions_then_the_floor_is_the_last_sequence_evicted`
- e6_first_above_arith: 6 tests; `erasure::given_a_read_in_progress_then_erasures_remove_held_entries_and_keep_out_later_ones`
- e7_first_above_lt: 22 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- e8_drop_no_bytes: 6 tests; `erasure::given_a_read_in_progress_then_erasures_remove_held_entries_and_keep_out_later_ones`
- e9_drop_raises_floor: 1 tests; golden only
- e10_drop_leading: 5 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- e11_drop_first_only: 5 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- e12_drop_reset_floor: 3 tests; `event_buffer::given_every_entry_erased_then_the_stats_are_zero_and_later_rows_are_bounded_as_before`
- e13_newest_empty_floor: 2 tests; `event_buffer::given_every_entry_erased_then_the_stats_are_zero_and_later_rows_are_bounded_as_before`
- f_default_bound: 2 tests; `event_buffer::given_two_hundred_mebibytes_added_then_bytes_never_exceed_the_default_bound`
- f_evict_before_push: 5 tests; `event_buffer::given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing`
- f_floor_first_eviction_only: 10 tests; `event_buffer::given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing`
- f_evict_count_bytes_without_new: 11 tests; `event_buffer::given_a_buffer_at_its_bound_when_a_row_and_twice_the_bound_above_it_are_added_then_the_bound_holds_and_that_row_is_evicted`
- f_stats_swap: 23 tests; `erasure::given_no_read_in_progress_then_erased_entries_go_and_the_watermark_and_floor_stay`
- f_drop_floor_to_max_erased_below: 8 tests; `erasure::given_a_read_that_has_ended_then_a_row_taken_before_the_next_read_begins_is_held`
- r1_cover_max: 2 tests; `reader_buffer::cover_sets_the_watermark_it_is_given_and_changes_nothing_else`
- r2_take_erased_keeps_wm: 2 tests; `erasure::given_an_erased_row_larger_than_the_bound_then_it_evicts_nothing`
- r3_prefill_no_floor: 7 tests; `prefill::given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row`
- r4_prefill_floor_oldest: 7 tests; `prefill::given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row`
- r5_prefill_newest_first: 10 tests; `prefill::given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row`
- r6_prefill_ignores_erased: 3 tests; `prefill::given_a_row_erased_while_the_fill_is_read_then_the_buffer_holds_only_the_other_row`
- r7_end_no_clear: 3 tests; `erasure::given_a_read_that_has_ended_then_a_row_taken_before_the_next_read_begins_is_held`
- r8_end_reading_stays: 2 tests; `erasure::given_a_read_that_has_ended_then_an_erasure_after_it_is_not_kept_for_the_next_read`
- r9_drop_always_keep: 3 tests; `erasure::given_a_read_that_has_ended_then_an_erasure_after_it_is_not_kept_for_the_next_read`
- r10_keep_above_wm: 4 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r11_keep_lowest: 3 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r12_below_le: 27 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r13_below_nonempty: 1 tests; golden only
- r14_below_by_oldest: 9 tests; `erasure::given_a_read_in_progress_when_a_row_is_erased_before_it_is_taken_then_the_buffer_never_holds_it`
- r15_below_q0: 4 tests; `prefill::given_a_read_that_stopped_after_four_of_five_rows_then_the_floor_is_just_below_the_oldest_taken`
- r16_found_q_from_first: 3 tests; `reader_buffer::a_read_passes_over_entries_that_do_not_match`
- r17_found_q_newest_minus: 4 tests; `prefill::given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_floor_is_zero`
- r18_nothing_q_above: 3 tests; `reader_buffer::a_read_passes_over_entries_that_do_not_match`
- r19_nothing_floor0: 1 tests; golden only
- r20_read_wm_max_newest: 2 tests; `reader_buffer::cover_sets_the_watermark_it_is_given_and_changes_nothing_else`
- r21_filter_from_zero: 1 tests; `reader_buffer::the_filter_is_asked_only_about_entries_above_the_position`
- r22_neg_pos_zero: 3 tests; `prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
- r23a_prefill_floor_always: 2 tests; `prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
- r23b_prefill_floor_or_nonempty: 2 tests; `prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
- r23c_prefill_floor_ignore_flag: 2 tests; `prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
- r24_take_max: 2 tests; `reader_buffer::take_sets_the_watermark_to_its_row_with_no_read_in_progress_and_when_the_watermark_is_higher`
- r25_take_ignore_below: 2 tests; `reader_buffer::take_sets_the_watermark_to_its_row_with_no_read_in_progress_and_when_the_watermark_is_higher`
- r26_take_wm_only_reading: 3 tests; `prefill::given_a_higher_floor_held_then_an_early_stop_sets_the_floor_below_its_oldest_row`
- r27_prefill_floor_max: 2 tests; `prefill::given_a_higher_floor_held_then_an_early_stop_sets_the_floor_below_its_oldest_row`
- r28_prefill_raise_wm: 2 tests; `prefill::given_rows_above_the_watermark_then_prefill_leaves_the_watermark`
- r29_clear_at_begin: 3 tests; `erasure::given_a_read_that_has_ended_then_a_row_taken_before_the_next_read_begins_is_held`
- r30_begin_also_clears: 2 tests; `erasure::given_a_second_begin_during_a_read_then_the_erasures_are_kept`
- r31_remove_not_contains: 2 tests; `erasure::given_an_erased_sequence_then_it_is_kept_out_each_time_it_is_given`
- r32_skip_held: 2 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r33_keep_above_newest: 2 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r35_below_q_first_above: 1 tests; golden only
- r36_prefill_saturating: 2 tests; `prefill::given_an_early_stop_at_the_lowest_sequence_then_the_floor_wraps_to_the_highest`
- r19b_found_floor0: 2 tests; `reader_buffer::given_evicted_rows_then_a_read_below_the_floor_says_so_and_one_at_the_floor_finds_the_oldest_entry`
- n2_cover_nonneg: 1 tests; golden only
- n5_prefill_floor_plain_minus_nonneg: 2 tests; `prefill::given_an_early_stop_at_the_lowest_sequence_then_the_floor_wraps_to_the_highest`
- o1_read_last_match: 16 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- o2_drop_swap_remove: 2 tests; `erasure::given_no_read_in_progress_then_erased_entries_go_and_the_watermark_and_floor_stay`
- b1_below_minus1: 7 tests; `prefill::given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row`
- b2_found_q_no_minus1: 14 tests; `prefill::given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_floor_is_zero`
- b3_evict_len2: 5 tests; `event_buffer::given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing`
- s1_clear_begin_consult_reading: 2 tests; `erasure::given_a_second_begin_during_a_read_then_the_erasures_are_kept`
- p1_floor_after_add: 2 tests; `prefill::given_more_than_the_bound_read_then_adding_evicts_the_oldest_and_raises_the_floor_further`
- p2_floor_from_kept: 2 tests; `prefill::given_the_oldest_row_of_an_early_stop_erased_then_the_floor_is_still_just_below_it`
- p6_floor_newest_row: 6 tests; `prefill::given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row`
- p7_floor_when_more_than_one: 2 tests; `prefill::given_an_early_stop_at_the_lowest_sequence_then_the_floor_wraps_to_the_highest`
- d1_drop_erased_lowers_wm: 2 tests; `prefill::given_a_higher_floor_held_then_an_early_stop_sets_the_floor_below_its_oldest_row`

## Notes

- Five variants are refused by the golden file alone: e9 (`drop_erased`
  raises the floor), r13 ("below" only with entries held), r19 (`Nothing`
  reports floor 0), r35 (`BelowFloor` counts from the position) and n2
  (`cover` clamps at zero). A unit test for each would name the behaviour.
- Survivors were found by `cargo nextest run` only; `scripts/check` was not
  run on them.
