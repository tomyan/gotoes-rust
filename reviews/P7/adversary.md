Commit: 47641e336136608cc7ae2674f048657ba5e2e1b2
Verdict: fail

# Adversary review of slice P7, third round (the store's buffer of recent events)

Base: ef601ae5b80f4ffe193d01887e2636ffbbd5acc1 (slice P5's reviewed head). Go
reference: `postgresstore` at 9bdd029 (`buffer.go`, `shared_reader_buffer.go`,
`buffer_erase.go`). Library code is unchanged from 1c5c8a6; the commit adds
tests and 56 random golden scripts (101 scripts, 5043 steps).

Method: 104 wrong implementations of `crates/gotoes-postgres/src/buffer/`,
each applied alone in a scratch worktree of the commit and run against
`timeout 200 cargo nextest run -p gotoes-postgres` (232 tests; the unmodified
commit passes all of them). All 89 distinct attempts of the earlier rounds
were re-run, and 15 fresh ones were added across the input surface:
erased-key filters (above the floor, positive only), clamps on the
watermark and the oldest sequence, overflow-safe rewrites of every
comparison (`checked_sub`, `wrapping_add`, `saturating_add`,
`wrapping_sub` of position and floor), prefill skipping rows above the
watermark, take skipping non-positive rows.

Result: 93 caught, 11 passed. Of the 11: one is class (b) (finding 1); two
are bound-only (listed, not counted); eight are not wrong for any input the
contract allows.

All eleven class (b) variants of round two are now refused (each by the
golden file and, where shown below, a named unit test): r37, n1, n3, n4,
n6, n7 (sequences at or below zero), p3, p4 (a full prefill resets what is
held), c1, c2 (`cover` ends the read) and e15 (eviction never lowers the
floor).

The verdict is fail because of one class (b) variant.

## Wrong implementation that passed

### 1. `first_above` written as "below position + 1", saturating: class (b)

```diff
     pub(crate) fn first_above(&self, seq: i64) -> usize {
         self.entries
-            .partition_point(|entry| entry.metadata.seq <= seq)
+            .partition_point(|entry| entry.metadata.seq < seq.saturating_add(1))
     }
```

At `seq == i64::MAX` the bound saturates to `i64::MAX`, so an entry at
`i64::MAX` counts as above position `i64::MAX`: a read from `i64::MAX`
finds the entry at `i64::MAX` itself, where Go's `sort.Search(... Seq >
seq)` gives `len(entries)` and the read finds nothing. (The `wrapping_add`
form is caught by
`event_buffer::first_above_is_the_index_of_the_first_entry_with_a_higher_sequence`
and the wrapping test.)

Why (b) and not (c): it is an overflow-minded way to write the comparison,
written without singling out an input; it changes results only for a row
at sequence `i64::MAX` read from position `i64::MAX`, which no store
reaches. The new random scripts start at 1, 0, -1, -7, -1000, `i64::MIN`,
`i64::MIN + 1` and `i64::MIN + 6`; none reaches the top of the range, and
no unit test holds an entry at `i64::MAX`.

Test needed (probe run in the scratch worktree; passes on the commit and
refuses the variant): bound 100, `take(entry(i64::MAX - 1, 1))`,
`take(entry(i64::MAX, 1))`; `read(i64::MAX, every)` is `Nothing` and
`read(i64::MAX - 1, every)` finds `i64::MAX`. This closes the family of
sequences at the top of the range: the matching variant on the floor
comparison (`position.saturating_add(1) <= floor`) is already caught by
`prefill::given_an_early_stop_at_the_lowest_sequence_then_the_floor_wraps_to_the_highest`.
A random golden script that ends at `i64::MAX` would hold the same in Go's
terms.

## Bound beyond every size the tests use (not counted)

- r34 `prefill` stops adding rows once more than three sequences were
  erased during its read: class (c) and bound-only. The tests give a prefill
  0, 1 and 2 erased sequences; reads that take rows have more.
  ```diff
           for entry in newest_first.into_iter().rev() {
  +            if self.erased_while_reading.len() > 3 { break; }
               self.add_unless_erased(entry);
  ```
  Test that would refuse it: a prefill during whose read four or more
  sequences are erased and whose other rows are all held.
- p5 `prefill` adds only the newest 1000 rows it is given
  (`newest_first.into_iter().take(1000).rev()`): bound-only. Go's limit is in
  the query (`LIMIT 1000`), so the store never gives more; the tests give 0
  to 1000 rows. Test that would refuse it: a prefill given 1001 rows holds
  all of them.

## Passed, but not wrong for any input the contract allows (not counted)

- f_evict_room_first: evict before the push while `bytes + new > bound` and
  entries are held; equal to Go's push-then-evict in every case.
- f_stats_bytes_recount: `bytes` in the stats summed from the entries; the
  counter always equals the sum.
- o3: `prefill` sorts its rows by sequence; equal for rows given newest
  first, as the contract says.
- s2, t2: the erased set consulted only while `reading`; the set is empty
  whenever `reading` is false.
- t1: `take` sets the watermark before it adds the row.
- g13: an eviction floor written as `seq.max(next - 1).min(seq)`, which is
  `seq`.
- h2: `Found`'s `queued` as `(len - first).saturating_sub(offset + 1)`; it
  never underflows.

## Caught by the tests (93)

Each line: the variant, the number of tests that failed, and one unit test
among them, or "golden only" when only
`buffer::tests::golden::every_script_gives_the_stats_floor_and_reads_go_recorded_after_each_step`
failed. The diffs of round two's variants are in round two's report
(`reviews/P7/adversary.md` at 662d511); the `g` and `h` variants are named
in the method above.

- e1_evict_ge: 11 tests; `erasure::given_an_erased_row_larger_than_the_bound_then_it_evicts_nothing`
- e2_evict_to_empty: 5 tests; `event_buffer::given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing`
- e3_evict_once: 3 tests; `event_buffer::given_a_row_that_needs_several_evictions_then_the_floor_is_the_last_sequence_evicted`
- e4_floor_newoldest_minus1: 2 tests; `event_buffer::given_a_row_that_needs_several_evictions_then_the_floor_is_the_last_sequence_evicted`
- e5_floor_plus_one: 4 tests; `event_buffer::given_a_row_that_needs_several_evictions_then_the_floor_is_the_last_sequence_evicted`
- e6_first_above_arith: 7 tests; `erasure::given_a_read_in_progress_then_erasures_remove_held_entries_and_keep_out_later_ones`
- e7_first_above_lt: 23 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- e8_drop_no_bytes: 6 tests; `erasure::given_a_read_in_progress_then_erasures_remove_held_entries_and_keep_out_later_ones`
- e9_drop_raises_floor: 1 tests; golden only
- e10_drop_leading: 5 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- e11_drop_first_only: 5 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- e12_drop_reset_floor: 3 tests; `event_buffer::given_every_entry_erased_then_the_stats_are_zero_and_later_rows_are_bounded_as_before`
- e13_newest_empty_floor: 2 tests; `event_buffer::given_every_entry_erased_then_the_stats_are_zero_and_later_rows_are_bounded_as_before`
- e15_evict_floor_max: 2 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- f_default_bound: 2 tests; `event_buffer::given_two_hundred_mebibytes_added_then_bytes_never_exceed_the_default_bound`
- f_evict_before_push: 7 tests; `event_buffer::given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing`
- f_floor_first_eviction_only: 13 tests; `event_buffer::given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing`
- f_evict_count_bytes_without_new: 14 tests; `event_buffer::given_a_buffer_at_its_bound_when_a_row_and_twice_the_bound_above_it_are_added_then_the_bound_holds_and_that_row_is_evicted`
- f_stats_swap: 24 tests; `erasure::given_no_read_in_progress_then_erased_entries_go_and_the_watermark_and_floor_stay`
- f_drop_floor_to_max_erased_below: 8 tests; `erasure::given_a_read_that_has_ended_then_a_row_taken_before_the_next_read_begins_is_held`
- r1_cover_max: 2 tests; `reader_buffer::cover_sets_the_watermark_it_is_given_and_changes_nothing_else`
- r2_take_erased_keeps_wm: 3 tests; `erasure::given_an_erased_row_larger_than_the_bound_then_it_evicts_nothing`
- r3_prefill_no_floor: 9 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- r4_prefill_floor_oldest: 9 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- r5_prefill_newest_first: 11 tests; `prefill::given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row`
- r6_prefill_ignores_erased: 3 tests; `prefill::given_a_row_erased_while_the_fill_is_read_then_the_buffer_holds_only_the_other_row`
- r7_end_no_clear: 3 tests; `erasure::given_a_read_that_has_ended_then_a_row_taken_before_the_next_read_begins_is_held`
- r8_end_reading_stays: 2 tests; `erasure::given_a_read_that_has_ended_then_an_erasure_after_it_is_not_kept_for_the_next_read`
- r9_drop_always_keep: 3 tests; `erasure::given_a_read_that_has_ended_then_an_erasure_after_it_is_not_kept_for_the_next_read`
- r10_keep_above_wm: 4 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r11_keep_lowest: 3 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r12_below_le: 28 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r13_below_nonempty: 1 tests; golden only
- r14_below_by_oldest: 9 tests; `erasure::given_a_read_in_progress_when_a_row_is_erased_before_it_is_taken_then_the_buffer_never_holds_it`
- r15_below_q0: 5 tests; `prefill::given_a_read_that_stopped_after_four_of_five_rows_then_the_floor_is_just_below_the_oldest_taken`
- r16_found_q_from_first: 3 tests; `reader_buffer::a_read_passes_over_entries_that_do_not_match`
- r17_found_q_newest_minus: 5 tests; `prefill::given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_floor_is_zero`
- r18_nothing_q_above: 3 tests; `reader_buffer::a_read_passes_over_entries_that_do_not_match`
- r19_nothing_floor0: 1 tests; golden only
- r20_read_wm_max_newest: 2 tests; `reader_buffer::cover_sets_the_watermark_it_is_given_and_changes_nothing_else`
- r21_filter_from_zero: 1 tests; `reader_buffer::the_filter_is_asked_only_about_entries_above_the_position`
- r22_neg_pos_zero: 4 tests; `prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
- r23a_prefill_floor_always: 2 tests; `prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
- r23b_prefill_floor_or_nonempty: 2 tests; `prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
- r23c_prefill_floor_ignore_flag: 2 tests; `prefill::given_a_read_of_every_row_whose_oldest_is_above_the_first_sequence_then_the_floor_is_zero`
- r24_take_max: 3 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- r25_take_ignore_below: 4 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- r26_take_wm_only_reading: 5 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- r27_prefill_floor_max: 3 tests; `prefill::given_a_higher_floor_held_then_an_early_stop_sets_the_floor_below_its_oldest_row`
- r28_prefill_raise_wm: 2 tests; `prefill::given_rows_above_the_watermark_then_prefill_leaves_the_watermark`
- r29_clear_at_begin: 3 tests; `erasure::given_a_read_that_has_ended_then_a_row_taken_before_the_next_read_begins_is_held`
- r30_begin_also_clears: 2 tests; `erasure::given_a_second_begin_during_a_read_then_the_erasures_are_kept`
- r31_remove_not_contains: 2 tests; `erasure::given_an_erased_sequence_then_it_is_kept_out_each_time_it_is_given`
- r32_skip_held: 2 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r33_keep_above_newest: 2 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- r35_below_q_first_above: 1 tests; golden only
- r36_prefill_saturating: 3 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- r37_prefill_floor_nonneg: 2 tests; `reader_buffer::given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero`
- r19b_found_floor0: 3 tests; `reader_buffer::given_evicted_rows_then_a_read_below_the_floor_says_so_and_one_at_the_floor_finds_the_oldest_entry`
- n1_evict_floor_nonneg: 3 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- n2_cover_nonneg: 1 tests; golden only
- n3_take_wm_nonneg: 3 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- n4_read_floor_nonneg: 2 tests; `reader_buffer::given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero`
- n5_prefill_floor_plain_minus_nonneg: 4 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- n6_below_floor_nonneg: 2 tests; `reader_buffer::given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero`
- n7_first_above_nonneg: 2 tests; `reader_buffer::given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero`
- o1_read_last_match: 17 tests; `erasure::given_a_held_entry_erased_during_a_read_then_the_read_does_not_take_it_again`
- o2_drop_swap_remove: 2 tests; `erasure::given_no_read_in_progress_then_erased_entries_go_and_the_watermark_and_floor_stay`
- b1_below_minus1: 9 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- b2_found_q_no_minus1: 15 tests; `prefill::given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_floor_is_zero`
- b3_evict_len2: 7 tests; `event_buffer::given_a_bound_of_zero_then_one_entry_is_held_and_empty_payloads_evict_nothing`
- s1_clear_begin_consult_reading: 2 tests; `erasure::given_a_second_begin_during_a_read_then_the_erasures_are_kept`
- p1_floor_after_add: 2 tests; `prefill::given_more_than_the_bound_read_then_adding_evicts_the_oldest_and_raises_the_floor_further`
- p2_floor_from_kept: 2 tests; `prefill::given_the_oldest_row_of_an_early_stop_erased_then_the_floor_is_still_just_below_it`
- p3_reset_floor_full: 2 tests; `prefill::given_entries_held_and_a_floor_above_zero_then_a_prefill_of_every_row_keeps_both`
- p4_fresh_buffer: 2 tests; `prefill::given_entries_held_and_a_floor_above_zero_then_a_prefill_of_every_row_keeps_both`
- c1_cover_ends_read: 2 tests; `erasure::given_cover_during_a_read_then_the_erasures_before_and_after_it_keep_their_rows_out`
- p6_floor_newest_row: 7 tests; `prefill::given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row`
- p7_floor_when_more_than_one: 3 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- c2_cover_ends_reading: 2 tests; `erasure::given_cover_during_a_read_then_the_erasures_before_and_after_it_keep_their_rows_out`
- d1_drop_erased_lowers_wm: 2 tests; `prefill::given_a_higher_floor_held_then_an_early_stop_sets_the_floor_below_its_oldest_row`
- g1_keep_above_floor: 1 tests; golden only
- g2_keep_positive: 1 tests; golden only
- g3_drop_positive_only: 1 tests; golden only
- g4_read_wm_nonneg: 2 tests; `reader_buffer::given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero`
- g5_stats_wm_nonneg: 3 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- g6_first_above_wrapping_add: 4 tests; `event_buffer::first_above_is_the_index_of_the_first_entry_with_a_higher_sequence`
- g8_below_via_sub: 2 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- g9_stats_oldest_min0: 4 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- g10_prefill_floor_checked: 3 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- g11_take_ignore_nonpos: 3 tests; `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`
- g12_prefill_skip_above_wm: 2 tests; `prefill::given_rows_above_the_watermark_then_prefill_leaves_the_watermark`
- h1_below_saturating: 1 tests; `prefill::given_an_early_stop_at_the_lowest_sequence_then_the_floor_wraps_to_the_highest`

## Notes

- Eight variants are refused by the golden file alone: e9 (`drop_erased`
  raises the floor), r13 ("below" only with entries held), r19 (`Nothing`
  reports floor 0), r35 (`BelowFloor` counts from the position), n2
  (`cover` clamps at zero), g1 (erasures kept only above the floor), g2
  (erasures kept only for positive sequences), g3 (`drop_erased` drops only
  positive sequences). A unit test for each would name the behaviour.
- Survivors were found by `cargo nextest run` only; `scripts/check` was not
  run on them.
