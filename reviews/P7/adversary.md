Commit: 9c801b62097e920924a87e4abd71ff5165f3e956
Verdict: fail

# Adversary review of slice P7 (the PostgreSQL store's buffer of recent events)

Base: 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8. Go reference: `postgresstore`
at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514.

Method: 56 wrong implementations of `crates/gotoes-postgres/src/buffer/`,
each applied alone in a scratch worktree of the commit and run against
`cargo nextest run --workspace --all-targets`. Each variant that passed the
tests was formatted with `cargo fmt` and run against `scripts/check full`
(one exception, named in finding 1). The unmodified commit passes
`scripts/check full` (220 tests).

Result: 36 caught by the tests, 2 refused only by the structure stage of
`scripts/check`, 18 passed. Of the 18: three are forms of one class (a)
finding, twelve are class (b) or (c) (findings 2 to 11), one is a bound
variant, and two are not wrong for any state the type can reach. The
verdict is fail because of the class (a) finding and, under the rule, the
class (b) and (c) ones.

## Wrong implementations that passed

### 1. `prefill` sets the floor whether or not the read stopped early: class (a)

Two forms pass every test and `scripts/check full`. A third,
`if let (_, Some(oldest)) = (stopped_early, newest_first.last())`, passes
every test; it was not run against the full gate.

```diff
     pub(crate) fn prefill(&mut self, newest_first: Vec<BufferEntry>, stopped_early: bool) {
-        if let (true, Some(oldest)) = (stopped_early, newest_first.last()) {
+        debug_assert!(
+            !stopped_early || !newest_first.is_empty(),
+            "a read that stopped early gave at least one row"
+        );
+        if let Some(oldest) = newest_first.last() {
             self.buffer.floor = oldest.metadata.seq - 1;
         }
```

```diff
-        if let (true, Some(oldest)) = (stopped_early, newest_first.last()) {
+        if let (true, Some(oldest)) = (
+            stopped_early || !newest_first.is_empty(),
+            newest_first.last(),
+        ) {
             self.buffer.floor = oldest.metadata.seq - 1;
```

The form that leaves `stopped_early` unused altogether is refused by the
lints stage (unused variable); the two above use it and are not.

Why no test catches it: every prefill that did not stop early, in the unit
tests and in `golden/postgres_buffer.json`, either is empty or has its
oldest row at sequence 1, where `oldest - 1` is 0, the same floor as not
setting it. The cases are `prefill::given_a_read_of_every_row...` (rows
5, 4, 2, 1), `prefill_does_not_move_the_watermark` (rows 4, 3, floor not
asserted), `given_a_row_erased_while_the_fill_is_read...` (rows 2, 1) and
the golden script "prefill of every row" (oldest row 1). The random golden
scripts contain no prefill.

Why it is class (a): the mistake is a short step from the doc comment ("the
floor is then just below the oldest row given") and the flag ends up used
only for the stated precondition. It changes results for a store whose
oldest non-internal row at or below the watermark is not sequence 1 and
that holds fewer rows than the prefill's limits: the first row is internal,
or was erased, or a rolled-back append left a gap. Go leaves the floor at 0
there (`shared_reader_buffer.go`, `prefill`: "otherwise the buffer holds
every row there is"), so a stream at position 0 reads the buffer. The
variant returns `BelowFloor` to that stream, which then reads the table up
to the floor and is reported as below the buffer.

Test needed: a prefill with `stopped_early == false` whose oldest row is
above sequence 1 (for example rows 9, 8, 5 with the watermark at 9):
the floor is 0, `read(0, every)` finds row 5 with `queued == 2`, and
`read(-1, every)` is the only read below the floor. A golden script of the
same shape ("prefill of every row, the oldest above 1") would hold it to
Go.

### 2. `take` never lowers the watermark: class (b)

```diff
         self.add_unless_erased(entry);
-        self.watermark = seq;
+        self.watermark = self.watermark.max(seq);
```

No test and no golden step takes a row at or below the watermark held. Go
sets `r.watermark = entry.metadata.Seq` unconditionally. Plausible to write,
but Go's `takeRows` reads `seq > from` with `from` the watermark, so the
store never sends this input.
Test needed: `cover(40)` then `take(entry(7, 5))`; the watermark is 7 and
the entry is held.

### 3. `take` ignores a row at or below the watermark: class (c)

```diff
         let seq = entry.metadata.seq;
+        if seq <= self.watermark {
+            return;
+        }
         self.add_unless_erased(entry);
```

Same gap as 2; the same test refuses it.

### 4. `take` raises the watermark only while a read is in progress: class (b)

```diff
         self.add_unless_erased(entry);
-        self.watermark = seq;
+        if self.reading {
+            self.watermark = seq;
+        }
```

Every `take` in the tests and the golden file is between `begin_read` and
`end_read`, as in Go's `takeRows`.
Test needed: `take` on a buffer with no read begun raises the watermark to
the row.

### 5. `prefill` raises the floor but never lowers it: class (b)

```diff
         if let (true, Some(oldest)) = (stopped_early, newest_first.last()) {
-            self.buffer.floor = oldest.metadata.seq - 1;
+            self.buffer.floor = self.buffer.floor.max(oldest.metadata.seq - 1);
         }
```

A second form computes the floor after the rows are added, with the same
`max`; it passes the tests and the full gate too. Both differ from Go only when the floor is already
above `oldest - 1` at the prefill, which needs a buffer that has evicted
before `Start`'s prefill, or rows at sequence 0 or below.
Test needed: a prefill that stopped early on a buffer whose floor is
already higher (rows taken and evicted first); the floor is `oldest - 1`.

### 6. `prefill` raises the watermark to a row above it: class (b)

```diff
         for entry in newest_first.into_iter().rev() {
+            self.watermark = self.watermark.max(entry.metadata.seq);
             self.add_unless_erased(entry);
```

`prefill_does_not_move_the_watermark` gives rows 4 and 3 under a watermark
of 9, so it refuses "the watermark becomes the newest row" but not this.
The prefill's query reads `seq <= watermark`, so the store does not send a
row above it.
Test needed: a prefill with a row above the watermark held (watermark 3,
rows 5, 4); the watermark stays 3.

### 7. The erased sequences are forgotten at `begin_read`, not at `end_read`: class (b)

```diff
     pub(crate) fn begin_read(&mut self) {
         self.reading = true;
+        self.erased_while_reading.clear();
     }
     pub(crate) fn end_read(&mut self) {
         self.reading = false;
-        self.erased_while_reading.clear();
     }
```

Passes the tests and the full gate alone, and also with `add_unless_erased`
consulting the set only while `reading` is true. Alone it differs from Go when a row is taken with no
read begun, after a read during which it was erased.
Test needed: `begin_read`, `drop_erased({1})`, `end_read`, then
`take(entry(1, 10))` with no `begin_read`; the row is held.

### 8. `begin_read` forgets the erased sequences as well: class (b)

```diff
     pub(crate) fn begin_read(&mut self) {
         self.reading = true;
+        self.erased_while_reading.clear();
     }
```

Differs from Go (`beginRead` only sets `reading`) when `begin_read` is
called while a read is in progress.
Test needed: `begin_read`, `drop_erased({1})`, `begin_read`,
`take(entry(1, 10))`; the row is not held.

### 9. An erased sequence keeps one row out, not every row at it: class (b)

```diff
-        if !self.erased_while_reading.contains(&entry.metadata.seq) {
+        if !self.erased_while_reading.remove(&entry.metadata.seq) {
             self.buffer.add(entry);
```

Needs the same sequence given twice in one read.
Test needed: during a read, `drop_erased({1})`, then `take(entry(1, 10))`
twice; no entry is held.

### 10. A sequence erased from the buffer is not kept for the read in progress: class (c)

```diff
     pub(crate) fn drop_erased(&mut self, erased: &HashSet<i64>) {
+        let held: HashSet<i64> = self.buffer.entries.iter().map(|e| e.metadata.seq).collect();
         self.buffer.drop_erased(erased);
         if self.reading {
-            self.erased_while_reading.extend(erased);
+            self.erased_while_reading
+                .extend(erased.iter().filter(|seq| !held.contains(seq)));
         }
```

Test needed: during a read, `take(entry(3, 10))`, `drop_erased({3})`,
`take(entry(3, 10))`; no entry is held.

### 11. Only sequences above the newest entry are kept for the read in progress: class (c)

```diff
     pub(crate) fn drop_erased(&mut self, erased: &HashSet<i64>) {
+        let newest = self.buffer.stats().newest_seq;
         self.buffer.drop_erased(erased);
         if self.reading {
-            self.erased_while_reading.extend(erased);
+            self.erased_while_reading
+                .extend(erased.iter().filter(|&&seq| seq > newest));
         }
```

(The like variant that keeps only sequences above the watermark is caught,
by the two prefill erasure tests and the golden file.)
Test needed: the test of 10 refuses this one too.

## Bound beyond every size the tests use (not counted)

`prefill` stops adding rows once more than three sequences were erased
during its read: class (c).

```diff
         for entry in newest_first.into_iter().rev() {
+            if self.erased_while_reading.len() > 3 {
+                break;
+            }
             self.add_unless_erased(entry);
```

The tests give a prefill 0, 1 and 2 erased sequences (the unit tests and the
golden script "prefill with rows erased during its read"); reads that take
rows have up to 6. A range of sizes is covered, so this does not count.

## Passed, but not wrong for any state the type can reach (not counted)

- Eviction sets `self.floor = self.floor.max(oldest.metadata.seq)`. The
  floor is below every entry held (`add` requires ascending sequences and
  `prefill` sets the floor below its oldest row), so the evicted sequence is
  always above the floor.
- `BelowFloor` reports `entries.len() - first_above(position)` as `queued`.
  Every entry is above the floor and the position is below it, so this is
  `entries.len()`.

## Refused only by `scripts/check full` (counted as caught)

- `BufferStats` without `Eq`, and `BufferStats` with an added `Hash`: both
  pass every test; the structure stage refuses them because
  `crates/gotoes-postgres/public-surface.txt` no longer matches.

## Caught by the tests (36)

Each line: the wrong implementation, then one test that refused it
(`golden` is `buffer::tests::golden::every_script_gives_the_stats_floor_and_reads_go_recorded_after_each_step`).

`EventBuffer`:

- Evict while `bytes >= bound`: `event_buffer::given_rows_that_total_exactly_the_bound_then_none_is_evicted` and six others.
- Evict down to no entries (`len() > 0`): `event_buffer::given_one_row_larger_than_the_bound_then_it_is_held_alone_and_the_next_row_evicts_it`.
- Evict at most one entry per `add`: `event_buffer::given_a_row_that_needs_several_evictions_then_the_floor_is_the_last_sequence_evicted`.
- Floor is the new oldest entry's sequence less one: the same test; golden.
- Floor rises by one per eviction: the same test; golden.
- `first_above` by index arithmetic (assumes no gaps): `event_buffer::first_above_is_the_index_of_the_first_entry_with_a_higher_sequence`.
- `first_above` with `<` for `<=`: 18 tests.
- `drop_erased` does not subtract the bytes: `event_buffer::given_erased_sequences_then_those_entries_go_the_rest_keep_their_order_and_the_floor_stays`.
- `drop_erased` raises the floor to below the new oldest entry: golden only.
- `drop_erased` removes only a leading run of erased entries: the `given_erased_sequences` test.
- `drop_erased` removes only the first erased entry: the same test.
- `drop_erased` resets the floor to 0 when it empties the buffer: `event_buffer::given_every_entry_erased_then_the_stats_are_zero_and_later_rows_are_bounded_as_before`.
- `newest_seq` of an empty buffer is the floor: the same test.
- `bytes` in the stats recomputed from the entries while eviction uses a count that erasure does not reduce: the same test.

`ReaderBuffer`:

- `cover` never lowers the watermark: `reader_buffer::cover_sets_the_watermark_it_is_given_and_changes_nothing_else`.
- `take` of an erased row leaves the watermark: `erasure::given_an_erased_row_larger_than_the_bound_then_it_evicts_nothing`; golden.
- `prefill` never sets the floor: `prefill::given_a_gap_below_the_oldest_row_taken_then_the_floor_is_one_below_that_row`.
- `prefill` sets the floor to the oldest row's sequence: the same test.
- `prefill` adds newest first: `prefill::given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_floor_is_zero`.
- `prefill` does not leave out erased rows: `prefill::given_a_row_erased_while_the_fill_is_read_then_the_buffer_holds_only_the_other_row`.
- `end_read` does not forget the erased sequences: `erasure::given_an_erasure_during_a_read_that_has_ended_then_a_later_read_takes_that_sequence`.
- `end_read` leaves `reading` true: `erasure::given_a_read_that_has_ended_then_an_erasure_after_it_is_not_kept_for_the_next_read`.
- `drop_erased` keeps the sequences with no read in progress: `erasure::given_an_erasure_with_no_read_in_progress_then_a_later_read_takes_that_sequence`.
- `drop_erased` keeps only sequences above the watermark: `prefill::given_the_oldest_row_of_an_early_stop_erased_then_the_floor_is_still_just_below_it`.
- `drop_erased` keeps only the lowest sequence of each call: `erasure::given_a_read_in_progress_then_erasures_remove_held_entries_and_keep_out_later_ones`.
- `read` is below the floor at `position <= floor`: 21 tests.
- `read` is below the floor only when the buffer holds entries: golden only.
- `read` judges "below" by the oldest entry and not the floor: golden only.
- `BelowFloor` reports `queued` 0: `reader_buffer::given_a_floor_of_zero_then_only_a_negative_position_is_below_it`.
- `Found` counts `queued` from the first entry above the position, not from the entry found: `reader_buffer::a_read_passes_over_entries_that_do_not_match`.
- `Found` counts `queued` as the newest sequence less the found one: `reader_buffer::a_read_finds_the_first_entry_above_the_position`.
- `Nothing` reports the entries above the position as `queued`: `reader_buffer::given_a_filter_matching_only_the_first_of_four_rows_then_the_three_above_it_are_counted`.
- `Nothing` reports a floor of 0: golden only.
- `read` reports the newest sequence when it is above the watermark: `reader_buffer::cover_sets_the_watermark_it_is_given_and_changes_nothing_else`.
- `read` asks the filter about entries at or below the position: `reader_buffer::the_filter_is_asked_only_about_entries_above_the_position` (only this test).
- `read` treats a negative position as 0: `reader_buffer::given_a_floor_of_zero_then_only_a_negative_position_is_below_it`.

## Notes on what holds the code

- Four variants are refused by the golden script alone: `drop_erased`
  raising the floor, "below" only for a non-empty buffer, "below" judged by
  the oldest entry, and `Nothing` reporting a floor of 0. No unit test reads
  a `ReaderBuffer` whose floor is above 0 and whose entries are all erased,
  or reads `Nothing` under a floor above 0. The golden file covers them; a
  unit test for each would name the behaviour.
- `the_filter_is_asked_only_about_entries_above_the_position` is the only
  test that refuses a filter asked about lower entries.
