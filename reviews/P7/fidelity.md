Commit: 9c801b62097e920924a87e4abd71ff5165f3e956
Verdict: pass

# Fidelity review, slice P7 (the PostgreSQL store's buffer of recent events)

- Base commit: 895257ad5e3b6f4bba04fc9f93e9558c9e3be7f8
- Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514
- Go test files reviewed: `postgresstore/buffer_bound_test.go`, `buffer_bound_sweep_test.go`, `buffer_cost_test.go`, `buffer_erase_test.go`, `buffer_prefill_test.go`, `buffer_queued_count_test.go`, `buffer_stats_test.go`
- Rust tests reviewed: `crates/gotoes-postgres/src/buffer/tests.rs`, `buffer/tests/{event_buffer,reader_buffer,erasure,prefill,golden}.rs`, `crates/gotoes-postgres/tests/public_api.rs`

## Summary

Nothing is missing and nothing is weakened.

All 17 Go test functions in the seven files run against a PostgreSQL database
through `Store` (`AddEvent`, `Start`, `QueryEvents`, `EraseAggregateEvents`,
`pg_stat_activity`, a pausing proxy, sequence control). None has table cases.
None can be ported as written to a slice that has no store, and `MAPPING.md`
records that: the last row of "Store buffer (slice P7)" leaves all seven files
to slices E5 and E7 (`PLAN.md`, area E, items 5 and 7). Each is therefore
"not applicable" in this slice, with that row as the reason. The tests are not
lost: the row keeps them owed.

Where a Go test asserts something about what the buffer holds, I checked the
Rust test that names it against the Go test's inputs and expected values, and
against the Go source by hand. Each one asserts at least what the Go test
asserts about the buffer, and most assert it exactly where Go asserts a bound.

## What I ran

- Regenerated the golden file from Go. I exported the Go commit to a scratch
  directory (the Go checkout was not touched), copied
  `golden/gen/postgres_buffer_gen_test.go.txt` into `postgresstore/`, and ran
  `TestZZGeneratePostgresBufferGolden` with `DATABASE_URL` unset. The output is
  byte-identical to `golden/postgres_buffer.json` at the reviewed commit: 38
  scripts, 1,329 steps. The generator calls Go's own `sharedReader.beginRead`,
  `endRead`, `take`, `cover`, `dropErased`, `read`, `stats` and
  `addUnlessErased`; its `prefill` repeats the statements of
  `sharedReader.prefill` after the query, word for word.
- Ran `cargo test -p gotoes-postgres` at the reviewed commit in a separate
  target directory: 70 unit tests and 2 public-surface tests pass, 0 ignored.
  The 45 buffer tests include the golden replay.

## Go tests and their status

"n/a (row 121)" means: not applicable in this slice; the reason is the
`MAPPING.md` row "the tests of `buffer_bound_test.go`, ... `buffer_stats_test.go`
| with the shared reader and live streams, slices E5 and E7".

### buffer_bound_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferBound_GivenMoreThanTheBoundAppended_ThenBytesStayAtOrBelowItAndTheOldestEntryMoved` | n/a (row 121) | `event_buffer::given_three_times_the_bound_added_then_bytes_stay_at_the_bound_and_the_oldest_entry_moved` (names it) | Same bound (16 KiB), same count (48 rows). Go: bytes <= bound, oldest > first, newest == last, entries >= 8. Rust: bytes <= bound after every add, then exactly 16 entries, 16,384 bytes, 33..48, floor 32. Stricter. Go's `Watermark == NewestSeq` is a reader fact; `reader_buffer::each_row_taken_raises_the_watermark_to_its_sequence` and the golden script "eviction of the oldest entries" check it. |
| `TestBufferBound_GivenAnAppendHeldAtTheTip_WhenLaterAppendsAndThenTheHeldOneCommit_ThenNothingAboveTheHeldSequenceIsBufferedUntilItCommitsAndTheBoundHolds` | n/a (row 121) | none names it | The subject is the reader's contiguity rule (a held append, sequence control), which is not in this slice. The only buffer fact, that the bound holds once the rows are taken, is the test above. |
| `TestBufferBound_GivenOneRowLargerThanTheBound_ThenItIsHeldAloneAndTheNextRowEvictsIt` | n/a (row 121) | `event_buffer::given_one_row_larger_than_the_bound_then_it_is_held_alone_and_the_next_row_evicts_it` (names it) | Same bound, same sizes (4 x bound, then 1,024). Go: 1 entry, bytes > bound, oldest == big; then 1 entry, oldest == small, bytes <= bound. Rust asserts each exactly, and the floor. |
| `TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter` | n/a (row 121) | `reader_buffer::given_evicted_rows_then_a_read_below_the_floor_says_so_and_one_at_the_floor_finds_the_oldest_entry` (names it) | `StreamState.Online` belongs to the live stream. The buffer's part is `below` under the floor and `found` from it, which the Rust test asserts with floor, queued and watermark. |

### buffer_bound_sweep_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferBound_GivenTwoHundredMegabytesAppended_ThenBytesNeverExceedTheDefaultBound` | n/a (row 121) | `event_buffer::the_default_bound_is_64_mebibytes` (names `DefaultBufferBytes`); golden script "the default bound" | Go's test is gated by `RequirePostgresFullSweep` and samples a running store. The constant is asserted as 67,108,864. The golden script runs Go's buffer at `DefaultBufferBytes` exactly to the bound and one byte past it. No Rust test names this Go test (see finding 1). |

### buffer_cost_test.go

| Go test | Status | Rust test | Comparison |
|---|---|---|---|
| `TestBufferCost_GivenTwentyLiveStreams_ThenTheServerHoldsOneMoreConnectionThanBeforeStartAndIdleQueriesAreThePollsAlone` | n/a (row 121) | none | Counts server connections and pool queries. Nothing in it is about what the buffer holds. |
| `TestBufferCost_GivenTenLiveStreamsAndTwoHundredAppends_ThenPoolQueriesAreTheAppendsAndTheReadersAdvancesNotOnePerStream` | n/a (row 121) | none | As above. |
| `TestBufferCost_Measure` | n/a (row 121) | none | A measurement; it asserts only that the streams deliver every append. |

### buffer_erase_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestEraseAggregateEvents_GivenTheReadersReadOfTheRowsHasRun_WhenTheEraseCommitsBeforeTheReaderTakesThem_ThenNoStreamReceivesThem` | n/a (row 121) | `erasure::given_a_read_in_progress_when_a_row_is_erased_before_it_is_taken_then_the_buffer_never_holds_it` (names it) | Same order: read begins, erasure arrives, the read gives the erased row, a row is appended after. Go: the next event is the kept one and `Entries == 1`. Rust: 0 entries after the first read, watermark past the row, then the kept row is the only one a read finds and `entries == 1`. |
| `TestEraseAggregateEvents_GivenStartsPrefillHasRun_WhenTheEraseCommitsBeforeStartTakesTheRows_ThenTheBufferNeverHoldsThem` | n/a (row 121) | `prefill::given_a_row_erased_while_the_fill_is_read_then_the_buffer_holds_only_the_other_row` (names it) | Same two rows in the same order (erased first, kept second). Go: `Entries == 1`, `OldestSeq == kept`, a stream from the beginning gets the kept row first. Rust asserts the whole stats value and that a read from 0 finds the kept row. |

### buffer_prefill_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferPrefill_GivenATableOfFifteenHundredRows_WhenStarted_ThenTheBufferHoldsTheLastThousandEndingAtTheTip` | n/a (row 121) | `prefill::given_the_newest_thousand_of_fifteen_hundred_rows_then_they_are_held_and_a_stream_below_reads_the_table` (names it) | Go: 1,000 entries, newest == last, oldest == `seqs[500]`, watermark == last. Rust: stats (1000, 30,000, 501, 1500, 1500), floor 500. That 1,000 is the limit is `prefillEvents` in `readNewest`, left to E5 by the row for `readNewest`; here the caller says the read stopped early. |
| `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_WhenStarted_ThenTheBufferHoldsFour` | n/a (row 121) | `prefill::given_a_read_that_stopped_after_four_of_five_rows_then_the_floor_is_just_below_the_oldest_taken` (names it) | Go: 4 entries, oldest == `seqs[1]`, newest == `seqs[4]`, bytes >= 4 MiB, the first event offline and the rest online. Rust: stats (4, 4 MiB, 2, 5, 5), floor 1, a read from 0 is below the floor, a read from 1 finds row 2. That four rows reach the limit is `prefillBytes` in `readNewest`, left to E5. |
| `TestBufferPrefill_GivenAStreamStartingBelowThePrefill_ThenItReadsTheTableUpToTheBufferAndEveryEventOnceInOrder` | n/a (row 121) | the same test as the first row of this table (names it) | The buffer's part: `BelowFloor` at 499, row 501 found from 500 with 999 queued. Delivery in order and `Online` belong to the live stream. |
| `TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_WhenStarted_ThenTheProofFillsTheHoleAndTheReaderRecordsACheckpoint` | n/a (row 121) | none names it | The subject is the proof, the gap marker and the checkpoint. The buffer fact (internal rows are not entries, the watermark is above the newest entry) is checked by `reader_buffer::given_internal_rows_at_the_end_of_a_range_then_cover_raises_the_watermark_above_the_newest_entry` and the golden script "internal rows leave the watermark above the newest entry". |

### buffer_queued_count_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestQueuedCount_GivenFiveEventsCommittedTogether_WhenALiveStreamReadsThem_ThenEachReportsTheEntriesAboveIt` | n/a (row 121) | `reader_buffer::given_five_rows_when_a_stream_reads_each_in_turn_then_each_reports_the_entries_above_it` (names it) | Same five rows; `Entries == 5`; each read reports `4 - i`. Rust compares the whole read (entry, floor, queued, watermark) and adds that the sixth read finds nothing. |
| `TestQueuedCount_GivenAFilteredStream_WhenItDeliversAMatchingEvent_ThenNonMatchingEntriesAboveItAreCounted` | n/a (row 121) | `reader_buffer::given_a_filter_matching_only_the_first_of_four_rows_then_the_three_above_it_are_counted` (names it) | Same shape: four rows, a filter on the aggregate ID that matches only the first, queued 3. |
| `TestQueuedCount_GivenARowCommittedAboveAHeldSequence_WhenTheEventBelowIsDelivered_ThenTheRowIsNotCountedAndIsDeliveredOnceTheHoldEnds` | n/a (row 121) | none names it | The subject is that the reader does not buffer a row above a held sequence. The buffer fact (one entry, found with queued 0) is asserted in `reader_buffer::a_read_finds_the_first_entry_above_the_position` and in the golden reads. |

### buffer_stats_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferStats_GivenAStartedStoreWithAppends_ThenTheWatermarkReachesTheTipAndTheBufferHoldsEveryAppend` | n/a (row 121) | `reader_buffer::given_three_rows_taken_then_the_watermark_is_the_last_and_the_stats_count_them` (names it) | Same three rows. Go: watermark == last, 3 entries, oldest, newest, bytes == sum of stored payload lengths. Rust: the whole value, with three different lengths (11, 12, 13) so the sum is distinguishable. |
| `TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero` | n/a (row 121) | `event_buffer::given_no_entries_then_every_stat_is_zero`, `reader_buffer::given_a_new_buffer_then_every_stat_is_zero_and_a_read_finds_nothing`, `public_api::the_default_buffer_stats_are_all_zero` (all name it) | Go compares with `BufferStats{}`. Rust compares with `BufferStats::default()` and with a value whose five fields are written as zero. The store's part (no reader before `Start`) is `Store.BufferStats`, mapped to E5. |

## Rust tests with no Go test behind them

No Rust test asserts behaviour that the Go source does not support. I traced
each expected value of the tests below through `buffer.go`,
`shared_reader_buffer.go` and `buffer_erase.go`:

- `event_buffer`: rows within the bound; exactly the bound; one byte over;
  several evictions; a row larger than the bound evicting everything; a bound
  of zero (`bytes > bound && len > 1`, so empty payloads evict nothing);
  `first_above` (Go's `sort.Search`); `drop_erased` keeps order and the floor;
  every entry erased.
- `reader_buffer`: `take` raises the watermark; `cover` sets what it is given,
  including a lower value (Go assigns without comparing); reads above the
  position; filters; the filter is asked only from `firstAbove(position)`;
  a negative position is below a floor of zero (`position < floor`).
- `erasure`: erasures are kept only while a read is in progress and forgotten
  by `end_read`; an erased row larger than the bound evicts nothing
  (`addUnlessErased` returns before `add`) and still moves the watermark.
- `prefill`: the floor is the oldest row's sequence less one, set before any
  row is added, so it holds when that row was erased; adding more than the
  bound evicts further; the watermark does not move.
- `reader_buffer::given_a_consumer_that_changes_what_it_read_then_the_next_read_is_unchanged`:
  Go's `read` returns an entry that shares the stored bytes and every caller
  copies them (`registry.DecodeCopy`). The Rust `read` returns a copy, which is
  the form the `sharedReader.read` row of `MAPPING.md` gives, and the contract
  is Go's (`postgresstore/payload_isolation_test.go`).
- `public_api::given_only_public_items_...` asserts the `Debug` text of
  `BufferStats`. Go has no counterpart; the derive is in the `BufferStats` row.

The case the `prefill` row of `MAPPING.md` names as a difference (stopped
early with no rows: Go would panic, Rust leaves the floor) has no Rust test,
so nothing asserts behaviour Go does not have.

## Findings (none changes the verdict)

1. The last row of the P7 section of `MAPPING.md` says that where a Go test's
   assertion is about what the buffer holds, a test under `buffer/tests/`
   checks that part "and names the Go test". Four Go tests have a buffer fact
   that is checked but by a test that does not name them:
   `TestBufferBound_GivenTwoHundredMegabytesAppended_...` (the bound at
   `DefaultBufferBytes`, checked only by the golden script "the default
   bound"), `TestBufferBound_GivenAnAppendHeldAtTheTip_...`,
   `TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_...` and
   `TestQueuedCount_GivenARowCommittedAboveAHeldSequence_...`. The checks
   exist, and all four tests stay owed to E5 and E7 by the same row. Either
   add the names in comments or soften the sentence in the row.
2. The header comment of `golden/gen/postgres_buffer_gen_test.go.txt` says the
   Rust test is `crates/gotoes-postgres/src/buffer/golden_tests.rs`. The file
   is `crates/gotoes-postgres/src/buffer/tests/golden.rs`.
3. For the slices that take these tests (E5, E7): the Rust tests here are given
   `stopped_early` by the caller, so the two prefill limits (1,000 rows, 4 MiB,
   in `readNewest`) are not yet checked anywhere in Rust. The
   `publish`/`readNewest` row of `MAPPING.md` records that they come with E5;
   `TestBufferPrefill_GivenATableOfFifteenHundredRows_...` and
   `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_...` are the Go tests that
   must then be ported in full.
