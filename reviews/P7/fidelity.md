Commit: 1c5c8a603d6d2c4c41691e7a04d2ce388714ea31
Verdict: pass

# Fidelity review, slice P7 (the PostgreSQL store's buffer of recent events)

- Base commit: ef601ae5b80f4ffe193d01887e2636ffbbd5acc1 (slice P5's reviewed head)
- Go reference: gotoesdev/gotoes at 9bdd029850e897c1fc5c037eb7c7e7a2a98d2514. The local Go checkout is at efa2219; `git diff 9bdd029 efa2219 -- postgresstore` is empty.
- Go test files reviewed: `postgresstore/buffer_bound_test.go`, `buffer_bound_sweep_test.go`, `buffer_cost_test.go`, `buffer_erase_test.go`, `buffer_prefill_test.go`, `buffer_queued_count_test.go`, `buffer_stats_test.go` (17 test functions, no table cases). Go source checked by hand: `buffer.go`, `buffer_stats.go`, `buffer_erase.go`, `shared_reader_buffer.go`.
- Rust tests reviewed: `crates/gotoes-postgres/src/buffer/tests.rs`, `buffer/tests/{event_buffer,reader_buffer,erasure,prefill,golden}.rs`, `crates/gotoes-postgres/tests/buffer_stats_api.rs`.

## Summary

Nothing is missing and nothing is weakened.

All 17 Go test functions run against PostgreSQL through `Store` (`Start`,
`AddEvent`, `QueryEvents`, `EraseAggregateEvents`, `pg_stat_activity`, a
pausing proxy, sequence control). None can be ported as written to a slice
with no store. The last row of the "Store buffer (slice P7)" section of
`MAPPING.md` ("the tests of `buffer_bound_test.go`, ... `buffer_stats_test.go`
| with the shared reader and live streams, slices E5 and E7 | ... | not yet
mapped") names all seven files, so each Go test is "not applicable" here with
that row as the reason, and is still owed. The parts that need the reader or
a database are also named row by row: `Store.BufferStats` (E5), `publish`,
`wake`, `proveToTip`, `advanceToTip`, `takeRows`, `readNewest`,
`prefillEvents`, `prefillBytes` (E5), `trackBuffer`, `untrackBuffer`,
`Store.dropErased` (E7), `Config.BufferBytes` and its validation.

The row also says that 14 of the 17 assert something about what the buffer
holds and that a test under `buffer/tests/` checks that part and names the Go
test. I confirmed this: every one of the 14 is named in a Rust comment (the
three `TestBufferCost_*` are named by none, as the row says), and I checked
each such Rust test's inputs and expected values against the Go test and the
Go source. Each asserts at least what the Go test asserts about the buffer.

## What I ran

- Regenerated `golden/postgres_buffer.json` from a clean Go 9bdd029 (a
  detached `git worktree` in the scratch directory, removed afterwards; the
  Go checkout was not changed), with the commands in the header of
  `golden/gen/postgres_buffer_gen_test.go.txt` and `DATABASE_URL` unset. The
  test ran (`ok`, 0.156s) and the output is byte-identical to the committed
  file: 45 scripts, 1,407 steps. The generator calls Go's own
  `sharedReader.beginRead`, `endRead`, `take`, `cover`, `dropErased`, `read`,
  `stats` and `addUnlessErased`; its `prefill` repeats the statements of
  `sharedReader.prefill` after the query, word for word.
- `cargo test -p gotoes-postgres --offline` at the reviewed commit, in a
  separate target directory: 147 unit tests and 2 integration tests in
  `tests/buffer_stats_api.rs` pass, 0 ignored. The golden replay asserts 45
  scripts and 1,407 steps and compares stats, floor, every read (outcome,
  sequence, size, payload prefix, floor, queued, watermark) and every drain,
  with `deny_unknown_fields`.

## Go tests and their status

"n/a (row)" means not applicable in this slice; the reason is the
`MAPPING.md` row for the seven test files, left to slices E5 and E7.

### buffer_bound_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferBound_GivenMoreThanTheBoundAppended_ThenBytesStayAtOrBelowItAndTheOldestEntryMoved` | n/a (row) | `event_buffer::given_three_times_the_bound_added_then_bytes_stay_at_the_bound_and_the_oldest_entry_moved` | Same bound (16 KiB) and count (48 rows of 1,024). Go: bytes <= bound, oldest > first, newest == last, entries >= 8, watermark == newest. Rust: bytes <= bound after every add, then exactly (16, 16,384, 33, 48), floor 32. Watermark == newest is checked by `reader_buffer::each_row_taken_raises_the_watermark_to_its_sequence` and the golden script "eviction of the oldest entries". |
| `TestBufferBound_GivenAnAppendHeldAtTheTip_WhenLaterAppendsAndThenTheHeldOneCommit_ThenNothingAboveTheHeldSequenceIsBufferedUntilItCommitsAndTheBoundHolds` | n/a (row) | `event_buffer::given_a_buffer_at_its_bound_when_a_row_and_twice_the_bound_above_it_are_added_then_the_bound_holds_and_that_row_is_evicted` | Same fill (16 x 1,024) and same rows after (the held row plus 32 above). Go after commit: bytes <= bound, oldest > held. Rust: bytes <= bound after every add, exact stats, oldest > held. "Nothing above the held sequence before it commits" is the reader's watermark rule, E5; the comment says so. |
| `TestBufferBound_GivenOneRowLargerThanTheBound_ThenItIsHeldAloneAndTheNextRowEvictsIt` | n/a (row) | `event_buffer::given_one_row_larger_than_the_bound_then_it_is_held_alone_and_the_next_row_evicts_it` | Same bound and sizes (4 x bound, then 1,024). Each Go assertion is asserted exactly, plus the floor. |
| `TestBufferBound_GivenAStreamBelowTheBuffer_ThenItReportsOfflineUntilItReachesTheBufferAndOnlineAfter` | n/a (row) | `reader_buffer::given_evicted_rows_then_a_read_below_the_floor_says_so_and_one_at_the_floor_finds_the_oldest_entry` | `Online` belongs to the live stream (E5). The buffer's part, `below` under the floor and `found` from it, is asserted with floor, queued and watermark. |

### buffer_bound_sweep_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferBound_GivenTwoHundredMegabytesAppended_ThenBytesNeverExceedTheDefaultBound` | n/a (row) | `event_buffer::given_two_hundred_mebibytes_added_then_bytes_never_exceed_the_default_bound`; `event_buffer::the_default_bound_is_64_mebibytes`; golden script "the default bound" | Go: 3,200 appends of 64 KiB at `DefaultBufferBytes`, peak <= bound, peak > bound/2, final <= bound. Rust: 200 rows of 1 MiB, bytes <= bound after every add, final exactly (64, 64 MiB, 137, 200), which implies the peak > bound/2. Asserts no less, but the row size differs from Go's and the comment misstates it (finding 1). |

### buffer_cost_test.go

| Go test | Status | Rust test | Comparison |
|---|---|---|---|
| `TestBufferCost_GivenTwentyLiveStreams_ThenTheServerHoldsOneMoreConnectionThanBeforeStartAndIdleQueriesAreThePollsAlone` | n/a (row) | none | Server connections and pool queries; nothing about what the buffer holds. |
| `TestBufferCost_GivenTenLiveStreamsAndTwoHundredAppends_ThenPoolQueriesAreTheAppendsAndTheReadersAdvancesNotOnePerStream` | n/a (row) | none | As above. |
| `TestBufferCost_Measure` | n/a (row) | none | A measurement, gated by `RequirePostgresFullSweep`; asserts only delivery. |

### buffer_erase_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestEraseAggregateEvents_GivenTheReadersReadOfTheRowsHasRun_WhenTheEraseCommitsBeforeTheReaderTakesThem_ThenNoStreamReceivesThem` | n/a (row) | `erasure::given_a_read_in_progress_when_a_row_is_erased_before_it_is_taken_then_the_buffer_never_holds_it` | Same order: read begins, erasure, the read gives the erased row, one row appended after. Go: next event is the kept one, `Entries == 1`. Rust: 0 entries and watermark past the row after the first read; then the kept row is the only one found, `entries == 1`. |
| `TestEraseAggregateEvents_GivenStartsPrefillHasRun_WhenTheEraseCommitsBeforeStartTakesTheRows_ThenTheBufferNeverHoldsThem` | n/a (row) | `prefill::given_a_row_erased_while_the_fill_is_read_then_the_buffer_holds_only_the_other_row` | Same two rows, erasure between the read's start and its rows. Go: `Entries == 1`, `OldestSeq == kept`, first delivery is kept. Rust: whole stats value and a read from 0 finds the kept row. |

### buffer_prefill_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferPrefill_GivenATableOfFifteenHundredRows_WhenStarted_ThenTheBufferHoldsTheLastThousandEndingAtTheTip` | n/a (row) | `prefill::given_the_newest_thousand_of_fifteen_hundred_rows_then_they_are_held_and_a_stream_below_reads_the_table` | Go: 1,000 entries, newest == last, oldest == `seqs[500]`, watermark == last. Rust: (1000, 30,000, 501, 1500, 1500), floor 500. The 1,000-row limit is `prefillEvents` in `readNewest`, mapped to E5; the Rust caller supplies `stopped_early`. |
| `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_WhenStarted_ThenTheBufferHoldsFour` | n/a (row) | `prefill::given_a_read_that_stopped_after_four_of_five_rows_then_the_floor_is_just_below_the_oldest_taken` | Go: 4 entries, oldest `seqs[1]`, newest `seqs[4]`, bytes >= 4 MiB, first offline and rest online. Rust: (4, 4 MiB, 2, 5, 5), floor 1, below the floor from 0, row 2 found from 1. The 4 MiB limit is `prefillBytes`, E5. |
| `TestBufferPrefill_GivenAStreamStartingBelowThePrefill_ThenItReadsTheTableUpToTheBufferAndEveryEventOnceInOrder` | n/a (row) | same test as the 1,500-row row | Buffer's part: `BelowFloor` at 499, row 501 found from 500 with 999 queued. Delivery and `Online` are the live stream's (E5). |
| `TestBufferPrefill_GivenARolledBackHoleAndNoCheckpoint_WhenStarted_ThenTheProofFillsTheHoleAndTheReaderRecordsACheckpoint` | n/a (row) | `prefill::given_a_read_of_every_row_then_the_buffer_holds_them_oldest_first_and_the_floor_is_zero` | Proof, gap marker and checkpoint are E5. Buffer's part: a sequence missing among the rows (the internal marker) leaves the rows either side as entries. Also `reader_buffer::given_internal_rows_at_the_end_of_a_range_...` and golden "internal rows leave the watermark above the newest entry". |

### buffer_queued_count_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestQueuedCount_GivenFiveEventsCommittedTogether_WhenALiveStreamReadsThem_ThenEachReportsTheEntriesAboveIt` | n/a (row) | `reader_buffer::given_five_rows_when_a_stream_reads_each_in_turn_then_each_reports_the_entries_above_it` | Same five rows; `Entries == 5`; queued `4 - i`. Rust compares the whole read and adds that the sixth read finds nothing. |
| `TestQueuedCount_GivenAFilteredStream_WhenItDeliversAMatchingEvent_ThenNonMatchingEntriesAboveItAreCounted` | n/a (row) | `reader_buffer::given_a_filter_matching_only_the_first_of_four_rows_then_the_three_above_it_are_counted` | Four rows, a filter on aggregate ID matching only the first, queued 3. |
| `TestQueuedCount_GivenARowCommittedAboveAHeldSequence_WhenTheEventBelowIsDelivered_ThenTheRowIsNotCountedAndIsDeliveredOnceTheHoldEnds` | n/a (row) | `reader_buffer::given_one_row_taken_then_nothing_is_counted_above_it_until_the_next_row_is_taken` | Buffer's part: found with queued 0, nothing above it, then the row above the hole is found once taken. Not buffering above a held sequence is the reader's rule (E5). |

### buffer_stats_test.go

| Go test | Status | Rust test for the buffer's part | Comparison |
|---|---|---|---|
| `TestBufferStats_GivenAStartedStoreWithAppends_ThenTheWatermarkReachesTheTipAndTheBufferHoldsEveryAppend` | n/a (row) | `reader_buffer::given_three_rows_taken_then_the_watermark_is_the_last_and_the_stats_count_them` | Same three rows. Go: watermark, 3 entries, oldest, newest, bytes == sum of stored lengths. Rust: the whole value, with lengths 11, 12, 13. |
| `TestBufferStats_GivenAnUnstartedStore_ThenEverythingIsZero` | n/a (row) | `event_buffer::given_no_entries_then_every_stat_is_zero`, `reader_buffer::given_a_new_buffer_then_every_stat_is_zero_and_a_read_finds_nothing`, `buffer_stats_api::the_default_buffer_stats_are_all_zero` | Go compares with `BufferStats{}`; Rust with `Default` and with five literal zeros. "No reader before Start" is `Store.BufferStats`, E5. |

## Rust tests with no Go test behind them

None asserts behaviour that the Go source does not support. Each expected
value below was traced through `buffer.go`, `shared_reader_buffer.go` and
`buffer_erase.go`, and every case the unit tests cover is also a golden
script, which Go produced:

- `event_buffer`: within the bound; exactly the bound; one byte over; several
  evictions; a row over the bound evicting everything; a bound of zero
  (`bytes > bound && len > 1`); `first_above` (Go's `sort.Search`);
  `drop_erased` keeps order and the floor; every entry erased.
- `reader_buffer`: `take` sets the watermark to its row with or without a read
  in progress and below a higher watermark (Go assigns); `cover` sets what it
  is given, including lower; filters are asked only from `firstAbove`; a
  negative position is below a floor of zero.
- `erasure`: erasures kept only while reading, forgotten by `end_read`, not by
  a second `begin_read`; an erased sequence kept out each time; an erased row
  over the bound evicts nothing and still moves the watermark.
- `prefill`: floor set before rows are added (so it holds when the oldest row
  was erased); floor set below a higher floor already held; a full read whose
  oldest row is above 1 leaves the floor at 0; the watermark is not moved;
  at `i64::MIN` the floor wraps to `i64::MAX` (Go's `Seq - 1` on int64; golden
  script "prefill that stopped early at the lowest sequence").
- `reader_buffer::given_a_consumer_that_changes_what_it_read_...`: Go's
  callers copy via `registry.DecodeCopy` (`live_stream.go:150`); the Rust copy
  inside `read` is the form the `sharedReader.read` row of `MAPPING.md` gives.
- `the_default_bound_is_64_mebibytes`: `config.go:15` (`64 << 20`) and
  `docs/design/streaming.md:100` (67,108,864).
- `buffer_stats_api::given_only_public_items_...` asserts the `Debug` text;
  the derive is in the `BufferStats` row.

The difference named in the `prefill` row (stopped early with no rows: Go
panics, Rust leaves the floor) has no Rust test, so nothing asserts behaviour
Go lacks.

## Findings (none changes the verdict)

1. `event_buffer::given_two_hundred_mebibytes_added_then_bytes_never_exceed_the_default_bound`
   says "The buffer's part, with the test's 200 rows of 1 MiB". Go's test
   appends `sweepRunBytes/sweepPayloadBytes` = 3,200 rows of 64 KiB
   (`sweepPayloadBytes = 64 << 10`). The Rust test asserts no less than Go's
   (bytes <= bound throughout, and a full buffer at the end), so it is not
   weakened, but the comment misstates Go's inputs. Correct the comment, or
   use 3,200 rows of 64 KiB, which also gives exactly 1,024 entries at the
   bound.
2. Not in this slice's files, for the slices that own them: other Go tests
   assert buffer contents through a store, e.g.
   `TestPostgresEraseAggregateEvents_GivenALiveStreamBehindTheErasure_...`
   (`erase_aggregate_test.go`),
   `TestEraseExpiredEvents_GivenAnExpiredEventInTheBuffer_...`
   (`erasure_run_test.go`) and `TestInternalRows_...`
   (`internal_rows_test.go`). Their buffer facts (`drop_erased`, internal
   rows not being entries) are covered by the Rust tests above; the store
   parts belong to E5 and E7 and should be mapped there.
3. Carried from the first round, still true: the prefill limits (1,000 rows,
   4 MiB) are checked nowhere in Rust yet. The `readNewest` row and the test
   row both say they come with E5, where
   `TestBufferPrefill_GivenATableOfFifteenHundredRows_...` and
   `TestBufferPrefill_GivenFiveRowsOfOneMegabyte_...` must be ported in full.
