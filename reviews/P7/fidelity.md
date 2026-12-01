Commit: 549e393550c83a73246614098a7ae231b85c873f
Verdict: pass

# Fidelity review, slice P7 (the PostgreSQL store's buffer of recent events)

- Base commit: ef601ae5b80f4ffe193d01887e2636ffbbd5acc1 (slice P5's reviewed head)
- Previous fidelity reviews: pass at 1c5c8a603d6d2c4c41691e7a04d2ce388714ea31 and at 47641e336136608cc7ae2674f048657ba5e2e1b2. This review covers the whole slice at 549e393 and the changes since 1c5c8a6. Between 47641e3 and 549e393 the only changes outside `reviews/` are one new test in `buffer/tests/reader_buffer.rs` and the counts in `MAPPING.md` (45 to 101 scripts, 1,407 to 5,043 steps).
- Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. The local Go checkout is at efa2219; `git diff 9bdd029 efa2219 -- postgresstore` is empty.
- Go test files reviewed: `postgresstore/buffer_bound_test.go`, `buffer_bound_sweep_test.go`, `buffer_cost_test.go`, `buffer_erase_test.go`, `buffer_prefill_test.go`, `buffer_queued_count_test.go`, `buffer_stats_test.go`: 19 test functions (4 + 1 + 3 + 2 + 4 + 3 + 2), no table cases. Go source checked by hand: `buffer.go`, `buffer_stats.go`, `buffer_erase.go`, `shared_reader_buffer.go`.
- Rust tests reviewed: `crates/gotoes-postgres/src/buffer/tests.rs`, `buffer/tests/{event_buffer,reader_buffer,erasure,prefill,golden}.rs`, `crates/gotoes-postgres/tests/buffer_stats_api.rs`.

## Summary

Nothing is missing and nothing is weakened.

All 19 Go test functions run against PostgreSQL through `Store`. None can be
ported as written to a slice with no store. The last row of the "Store buffer
(slice P7)" section of `MAPPING.md` names all seven files and leaves them to
slices E5 and E7, so each Go test is "not applicable" here with that row as
the reason, and is still owed. The parts that need the reader or a database
have rows of their own: `Store.BufferStats` (E5); `publish`, `wake`,
`proveToTip`, `advanceToTip`, `takeRows`, `readNewest`, `prefillEvents`,
`prefillBytes` (E5); `trackBuffer`, `untrackBuffer`, `Store.dropErased` (E7);
`Config.BufferBytes` and its validation.

The row says 16 of the 19 have their buffer part checked by a test under
`buffer/tests/` that names them. That is true: each of the 16 is named in a
Rust comment, and the three `TestBufferCost_*` tests are named by none. I
checked each of those Rust tests against the Go test's inputs and expected
values and against the Go source. Each asserts at least what the Go test
asserts about the buffer.

Since 1c5c8a6 no Rust test was removed or loosened. The diff is additions
(five tests, 56 generator scripts, 3,636 golden steps), two counts in
`golden.rs` raised to the new totals, one test comment corrected and three
`MAPPING.md` sentences rewritten. No library code changed. Since 47641e3 the
golden file and the generator are unchanged (same git blobs, `67ade46` and
`917e335`).

## What I ran

- Regenerated `golden/postgres_buffer.json` from a clean Go 9bdd029. I used a
  detached `git worktree` of Go and one of the Rust repository at 47641e3,
  both in the scratch directory and removed afterwards; neither checkout was
  changed. I ran the commands in the generator's header with `DATABASE_URL`
  unset. The test ran (`ok`, 0.201s), and the output is byte-identical to the
  committed file: 101 scripts, 5,043 steps. At 549e393 the committed file is
  the same blob, and its SHA-256 (`4e680642...89ea2f73`) equals that of the
  regenerated file.
- The first 45 scripts of the new file, decoded as JSON, equal all 45 scripts
  of the file at 1c5c8a6. The `genPayload` change (`((x%26)+26)%26`) gives the
  same letters as before for every sequence that is not negative, and matches
  the Rust `payload`'s `rem_euclid` for negative ones.
- The 56 new "wide random" scripts do what the commit says. They have 226
  prefills (85 stopped early, 177 inside a read), 445 covers between
  `begin_read` and `end_read`, 1,803 steps with a negative oldest sequence and
  1,168 with the floor below -2^62. They start at 1, 0, -1, -7, -1000,
  `MinInt64`, `MinInt64 + 1` and `MinInt64 + 6`. Every value in them was
  written by Go's own `sharedReader` and `eventBuffer`. The generator's
  `prefill` still repeats the statements of `sharedReader.prefill` after its
  query, word for word.
- `cargo test -p gotoes-postgres --offline` at 549e393 (a scratch worktree,
  removed afterwards), under a timeout, in a separate target directory. All
  test binaries pass with 0 ignored, including 152 unit tests (147 at
  1c5c8a6, plus 4 at 47641e3 and 1 at 549e393) and the 2 tests in
  `tests/buffer_stats_api.rs`. The golden replay asserts 101 scripts and
  5,043 steps. It compares the stats, the floor, every read (outcome,
  sequence, size, payload prefix, floor, queued, watermark) and every drain
  after each step, with `deny_unknown_fields`.

## Go tests and their status

"n/a (row)" means not applicable in this slice; the reason is the
`MAPPING.md` row for the seven test files, left to slices E5 and E7.

### buffer_bound_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferBound_GivenMoreThanTheBoundAppended_ThenBytesStayAtOrBelowItAndTheOldestEntryMoved` | n/a (row) | `event_buffer::given_three_times_the_bound_added_then_bytes_stay_at_the_bound_and_the_oldest_entry_moved` | Same bound (16 KiB) and count (48 rows of 1,024). Go: bytes <= bound, oldest > first, newest == last, entries >= 8, watermark == newest. Rust: bytes <= bound after every add, then exactly (16, 16,384, 33, 48), floor 32. Watermark == newest: `reader_buffer::each_row_taken_raises_the_watermark_to_its_sequence` and the golden script "eviction of the oldest entries". |
| `TestBufferBound_GivenAnAppendHeldAtTheTip_WhenLaterAppendsAndThenTheHeldOneCommit_ThenNothingAboveTheHeldSequenceIsBufferedUntilItCommitsAndTheBoundHolds` | n/a (row) | `event_buffer::given_a_buffer_at_its_bound_when_a_row_and_twice_the_bound_above_it_are_added_then_the_bound_holds_and_that_row_is_evicted` | Same fill (16 x 1,024), then the held row and 32 above it. Go after commit: bytes <= bound, oldest > held. Rust: bytes <= bound after every add, exact stats, oldest > held. Nothing being buffered above a held sequence is the reader's rule (E5). |
| `TestBufferBound_GivenOneRowLargerThanTheBound_ThenItIsHeldAloneAndTheNextRowEvictsIt` | n/a (row) | `event_buffer::given_one_row_larger_than_the_bound_then_it_is_held_alone_and_the_next_row_evicts_it` | Same bound and sizes (4 x bound, then 1,024). Each Go assertion is asserted exactly, plus the floor. |
| `TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter` | n/a (row) | `reader_buffer::given_evicted_rows_then_a_read_below_the_floor_says_so_and_one_at_the_floor_finds_the_oldest_entry` | `Online` belongs to the live stream (E5). The buffer's part, `below` under the floor and `found` from it, is asserted with floor, queued and watermark. |

### buffer_bound_sweep_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferBound_GivenTwoHundredMegabytesAppended_ThenBytesNeverExceedTheDefaultBound` | n/a (row) | `event_buffer::given_two_hundred_mebibytes_added_then_bytes_never_exceed_the_default_bound`; `event_buffer::the_default_bound_is_64_mebibytes`; golden script "the default bound" | Go: 3,200 appends of 64 KiB at `DefaultBufferBytes`; peak <= bound, peak > bound/2, final <= bound. Rust: 200 rows of 1 MiB; bytes <= bound after every add, final exactly (64, 64 MiB, 137, 200), which implies peak > bound/2. The comment now states both shapes correctly (finding 1 of the previous round is resolved). |

### buffer_cost_test.go

| Go test | Status | Rust test | Comparison |
|---|---|---|---|
| `TestBufferCost_GivenTwentyLiveStreams_ThenTheServerHoldsOneMoreConnectionThanBeforeStartAndIdleQueriesAreThePollsAlone` | n/a (row) | none | Server connections and pool queries; nothing about what the buffer holds. |
| `TestBufferCost_GivenTenLiveStreamsAndTwoHundredAppends_ThenPoolQueriesAreTheAppendsAndTheReadersAdvancesNotOnePerStream` | n/a (row) | none | As above. |
| `TestBufferCost_Measure` | n/a (row) | none | A measurement, gated by `RequirePostgresFullSweep`; asserts only delivery. |

### buffer_erase_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestEraseAggregateEvents_GivenTheReadersReadOfTheRowsHasRun_WhenTheEraseCommitsBeforeTheReaderTakesThem_ThenNoStreamReceivesThem` | n/a (row) | `erasure::given_a_read_in_progress_when_a_row_is_erased_before_it_is_taken_then_the_buffer_never_holds_it` | Same order: the read begins, the erasure arrives, the read gives the erased row, and one row is appended after. Go: next event is the kept one; `Entries == 1`. Rust: after the first read, 0 entries and the watermark past the row; then the kept row is the only one found, and `entries == 1`. |
| `TestEraseAggregateEvents_GivenStartsPrefillHasRun_WhenTheEraseCommitsBeforeStartTakesTheRows_ThenTheBufferNeverHoldsThem` | n/a (row) | `prefill::given_a_row_erased_while_the_fill_is_read_then_the_buffer_holds_only_the_other_row` | Same two rows, with the erasure between the read's start and its rows. Go: `Entries == 1`, `OldestSeq == kept`, first delivery is kept. Rust: the whole stats value, and a read from 0 finds the kept row. |

### buffer_prefill_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferPrefill_GivenATableOfFifteenHundredRows_WhenStarted_ThenTheBufferHoldsTheLastThousandEndingAtTheTip` | n/a (row) | `prefill::given_the_newest_thousand_of_fifteen_hundred_rows_then_they_are_held_and_a_stream_below_reads_the_table` | Go: 1,000 entries, newest == last, oldest == `seqs[500]`, watermark == last. Rust: (1000, 30,000, 501, 1500, 1500), floor 500. The 1,000-row limit is `prefillEvents`, E5. |
| `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_WhenStarted_ThenTheBufferHoldsFour` | n/a (row) | `prefill::given_a_read_that_stopped_after_four_of_five_rows_then_the_floor_is_just_below_the_oldest_taken` | Go: 4 entries, oldest `seqs[1]`, newest `seqs[4]`, bytes >= 4 MiB, the first event offline and the rest online. Rust: (4, 4 MiB, 2, 5, 5), floor 1, below the floor from 0, row 2 found from 1. The 4 MiB limit is `prefillBytes`, E5. |
| `TestBufferPrefill_GivenAStreamStartingBelowThePrefill_ThenItReadsTheTableUpToTheBufferAndEveryEventOnceInOrder` | n/a (row) | same test as the 1,500-row row | Buffer's part: `BelowFloor` at 499, and row 501 found from 500 with 999 queued. Delivery and `Online` belong to the live stream (E5). |
| `TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_WhenStarted_ThenTheProofFillsTheHoleAndTheReaderRecordsACheckpoint` | n/a (row) | `prefill::given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_floor_is_zero` | The proof, the gap marker and the checkpoint are E5. Buffer's part: a sequence missing among the rows leaves the rows on either side as entries. Also `reader_buffer::given_internal_rows_at_the_end_of_a_range_...` and the golden script "internal rows leave the watermark above the newest entry". |

### buffer_queued_count_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestQueuedCount_GivenFiveEventsCommittedTogether_WhenALiveStreamReadsThem_ThenEachReportsTheEntriesAboveIt` | n/a (row) | `reader_buffer::given_five_rows_when_a_stream_reads_each_in_turn_then_each_reports_the_entries_above_it` | Same five rows; `Entries == 5`; queued `4 - i`. Rust compares the whole read, and adds that a sixth read finds nothing. |
| `TestQueuedCount_GivenAFilteredStream_WhenItDeliversAMatchingEvent_ThenNonMatchingEntriesAboveItAreCounted` | n/a (row) | `reader_buffer::given_a_filter_matching_only_the_first_of_four_rows_then_the_three_above_it_are_counted` | Four rows, a filter on aggregate ID that matches only the first, queued 3. |
| `TestQueuedCount_GivenARowCommittedAboveAHeldSequence_WhenTheEventBelowIsDelivered_ThenTheRowIsNotCountedAndIsDeliveredOnceTheHoldEnds` | n/a (row) | `reader_buffer::given_one_row_taken_then_nothing_is_counted_above_it_until_the_next_row_is_taken` | Buffer's part: the row is found with queued 0 and nothing is above it; the row above the hole is found once taken. Not buffering above a held sequence is the reader's rule (E5). |

### buffer_stats_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferStats_GivenAStartedStoreWithAppends_ThenTheWatermarkReachesTheTipAndTheBufferHoldsEveryAppend` | n/a (row) | `reader_buffer::given_three_rows_taken_then_the_watermark_is_the_last_and_the_stats_count_them` | Same three rows. Go: watermark, 3 entries, oldest, newest, bytes == sum of stored lengths. Rust: the whole value, with lengths 11, 12 and 13. |
| `TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero` | n/a (row) | `event_buffer::given_no_entries_then_every_stat_is_zero`, `reader_buffer::given_a_new_buffer_then_every_stat_is_zero_and_a_read_finds_nothing`, `buffer_stats_api::the_default_buffer_stats_are_all_zero` | Go compares with `BufferStats{}`; Rust compares with `Default` and with five literal zeros. "No reader before Start" is `Store.BufferStats`, E5. |

## Rust tests with no Go test behind them

None asserts behaviour that the Go source does not support. Every case below
is also covered by a golden script that Go produced.

New since 1c5c8a6, each traced by hand through the Go source:

- `reader_buffer::given_an_entry_at_the_highest_sequence_then_a_read_at_it_finds_nothing_and_one_below_finds_it`
  (new at 549e393): `read` checks `position < floor` (floor 0, so no), then
  scans from `firstAbove(position)`, a `sort.Search` for the first entry with
  `Seq > position`. From `MaxInt64` no entry is above, so it finds nothing.
  From `MaxInt64 - 1` the entry at `MaxInt64` is first above, and it matches.
  Bound 100 and 2 bytes held mean nothing is evicted. The test asserts the
  outcome and the found sequence only. Go gives the same.
- `erasure::given_cover_during_a_read_then_the_erasures_before_and_after_it_keep_their_rows_out`:
  Go's `cover` assigns only `r.watermark`, and `erasedWhileReading` is
  cleared only by `endRead`. Both rows are kept out; the watermark is 6 from
  the last `take`.
- `prefill::given_entries_held_and_a_floor_above_zero_then_a_prefill_of_every_row_keeps_both`:
  with `stoppedEarly` false Go's `prefill` does not touch the floor and adds
  to the entries held. The floor 5 comes from evicting at bound 10.
- `prefill::given_a_floor_wrapped_to_the_highest_then_an_eviction_lowers_it_to_the_evicted_sequence`:
  `evictToBound` assigns `b.floor = entries[evicted].metadata.Seq` with no
  comparison. At bound 0, adding 1 byte evicts `MinInt64`, so the floor is
  `MinInt64`. A read from 0 is not below that floor and finds nothing above
  0.
- `reader_buffer::given_sequences_below_zero_then_the_floor_the_watermark_and_reads_are_not_clamped_at_zero`:
  floor -8 from the prefill (`-7 - 1`), then evictions to -7 and -6,
  watermark -3, and `position < floor` at -7 but not at -6. Go's int64
  arithmetic gives the same.

Unchanged since the previous round:

- `event_buffer`: the bound, eviction, `first_above`, `drop_erased`.
- `reader_buffer`: `take`, `cover`, reads and filters.
- `erasure`: erasures kept only while reading.
- `prefill`: the floor and the wrap at `i64::MIN`.
- The payload copy that `read` returns, which is Go's `registry.DecodeCopy`
  contract and is given in the `sharedReader.read` row.
- `the_default_bound_is_64_mebibytes`: `config.go:15`.
- The `Debug` text in `buffer_stats_api`: the derive is in the `BufferStats`
  row.

The difference named in the `prefill` row of `MAPPING.md` (stopped early with
no rows: Go panics, Rust leaves the floor) has no Rust test. The generator
never makes that call either (`stoppedEarly` only when there are rows).

## Findings (none changes the verdict)

1. Resolved at 549e393: the opening paragraph of "Store buffer (slice P7)"
   in `MAPPING.md` now gives 101 scripts and 5,043 steps, which are the
   numbers the generator writes and `golden.rs` asserts.
2. My report at 1c5c8a6 gave the number of Go tests as 17 and the named ones
   as 14. The files hold 19 tests, of which 16 are named, as `MAPPING.md` now
   says. That report's table already listed all 19, so no test was left
   unreviewed.
3. Carried over, still true: the prefill limits (1,000 rows, 4 MiB) are
   checked nowhere in Rust yet. The `readNewest` row and the row for the test
   files leave them to E5. There,
   `TestBufferPrefill_GivenATableOfFifteenHundredRows_...` and
   `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_...` must be ported in full.
4. Carried over, for the slices that own them: Go tests in other files also
   assert buffer contents through a store, for example
   `TestPostgresEraseAggregateEvents_GivenALiveStreamBehindTheErasure_...`,
   `TestEraseExpiredEvents_GivenAnExpiredEventInTheBuffer_...` and
   `TestInternalRows_...`. Their buffer facts are covered here. Their store
   parts belong to E5 and E7.
