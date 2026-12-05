Commit: e9d423143bcfd17db14a3655c173762c01e32d1a
Verdict: pass

Re-confirm at e9d4231 (merge of origin/main at ee439ff, slice B4): `git diff 6fa5de6 e9d4231 -- crates/gotoes-postgres` is empty, so no E3 test changed; the round 4 findings below stand.

# Slice E3: test fidelity review, round 4

Confirmed at 6fa5de6 (merge of main 9eca694, slice B2): `git diff 25a54d4 6fa5de6 -- crates/gotoes-postgres` changes only `event_row.rs` (origin set with `EventMetadata::with_origin`) and drops the `Origin::default()` argument from the test helpers in buffer/tests.rs, internal_row/tests.rs and query_stream/tests.rs; no test is removed and no assertion changed; the verdict stands.

Confirmed at 25a54d4: the `test:` commit gives the two cached-watermark fill tests and the seam cache test a store clock whose monotonic time does not move, in place of the wall-time check Go keeps (`require.Less(time.Since(loaded), cacheRefresh)`); the two fill tests still read through the store that loaded the watermark first and assert the same events and no row at the erased sequence, the seam test still asserts one load fewer on the second read, and each names its Go source (TestAdvanceWatermark_GivenAReaderWhoseCachedPersistedWatermarkIsBelowAnErasedSequence_ThenItPassesOverItWithoutAGapMarker; persistedBound.covers; persistedWatermarkValue); all three pass; the verdict stands.

Confirmed at 9798fe0: `git diff --stat f8e375e 9798fe0` touches only TIDY.md (E3 item 11) and `reviews/`, so no test or code changed since round 4; the verdict stands.

Go reference: `/home/user/gotoes` at d9c89c7. `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres`: 646 tests passed, none skipped.

Since ba269e4:

- **The merge, 5b88610 (main d256e70: tidy-T11 and slice D1b).** It changes nothing in `crates/gotoes-postgres`. In MAPPING.md it changes only D1b's `RollupID` row (sha2). The other changes are to `reviews/` and TIDY.md.
- **The new test, f8e375e.** It adds one test, `seam_tests.rs::given_two_reads_on_one_store_within_a_second_then_the_second_does_not_load_the_watermark_again`. Two reads on one store within the cache's second take exactly one connection fewer on the second read, because the persisted watermark is not loaded again. The test fails hard if the reads outlast the second. Go supports this: `persistedWatermarkValue` caches the value for `watermarkRefresh = time.Second` (`watermark_checkpoint.go:51`). No existing test is changed.

No Go test is weakened or dropped. The table of round 2 holds unchanged at this commit.


## Round 3 record (ba269e406ce23226fb575362bc10c5432f063a2c): pass

Go reference: `/home/user/gotoes` at d9c89c7. `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres`: 645 tests passed, none skipped.

Checked: `git diff f27d751 ba269e4 -- crates/gotoes-postgres MAPPING.md TIDY.md`.

- **No ported test changed, so none is weakened or newly missing.** The only edit to shared test code is `read_all`'s deadline, which drops from 5 s to 3 s (`READ_DEADLINE`). That makes the tests stricter, not looser. The tests that wait on a held append or a lock keep `WAIT` (5 s, Go's `deliveryDeadline`).
- **New tests match the Go source they cite.** Each asserts behaviour that source has:
  - `basic_tests.rs`, the source that cannot connect: `get event by sequence: %w`, with the cause given once.
  - `seam_tests.rs`, the refusing source: the fill's error is `fill gap at sequence %d` (`gap_fill.go`). The identity-sequence lookup's error is `look up the sequence of %s.seq on primary`; Go's `readSequenceBounds` returns it unwrapped on the primary path (`at_least_sequence.go:195`). The `checking the sequence on the primary failed:` prefix belongs only to the replica deadline path (phase G).
  - `stream_error_tests.rs`, the mended row: Go's `orderedReader.failure` is returned on every later call (`ordered_reader.go:225-229`).
  - `stream_error_tests.rs`, every at-least poll refused: `refuseUncommitted` runs on each `Next` until the check passes.
- **Code changes.** `ReadError`'s connection text now writes the source's error once. Moving the persisted watermark to its own field changes no test.
- **MAPPING.md and TIDY.md.** The changes are main's (B3, factoring review 810a76f) and E3 item 10 (`dead_code` expectations and `seq` copies). None changes the status of a Go test.

The table of round 2 holds unchanged at this commit.


## Round 2 record (f27d751c119625d5b4571bf9d7026122b1824db1): pass

Go reference: `/home/user/gotoes` at d9c89c7. Rust: branch `slice-E3` at the commit above. `CARGO_BUILD_JOBS=4 timeout 600 cargo nextest run -p gotoes-postgres`: 641 tests passed, none skipped.

Checked: `git diff 0353d0b f27d751 -- crates/gotoes-postgres MAPPING.md TIDY.md`. The commits since round 1 are 5d40f04 (the answers), e0c5195 (the tests for the adversary's survivors), 1372901 (main's slice B1) and f27d751 (B1's `StoreError` methods on this crate's errors).

## Round 1 findings, now answered

1. `TestBuildQuery_GivenFromTime_*`: answered. The test now passes Go's input, `2026-07-19 05:30:00 -07:00`, and asserts the parameter `2026-07-19 12:30:00Z`. `ReadQuery::select` converts to UTC itself (`checked_to_offset(UtcOffset::UTC)`).
2. `runPartialProgressCases`, historical: answered. Each of first, second, held and later is checked by ID and sequence, as Go's `requireNext` checks them.
3. `TestBatchedHistoricalQueries`, "ToSequence bounds the read across batches": answered. It asserts 150 events, each with a sequence of at most 150.
4. `..._WhenReadsPassSeveralCheckpointIntervals_*`: answered. It asserts exactly one warning of any kind (`table.warnings().len() == 1`), as Go counts `level=WARN`.
5. `store_extended_test.go`: answered. `read_tests/extended_tests.rs` ports the four tests:
   - `TestStore_QueryEvents_ComplexFilters`: all 4 cases, with Go's inputs. It compares exact order where Go uses `ElementsMatch`, which is stronger.
   - `TestStore_QueryEvents_Pagination`: `LatestN` 3 gives 3 events; after 5, the read is not empty and every sequence is above 5. Go asserts `>= 5` on `SinceSequence`, which excludes 5, so the Rust assertion is stronger.
   - `TestStore_StreamPosition`: positions are [1..5], and each state's position is its event's sequence and time.
   - `TestStore_ConcurrentOperations`: 5 writers of 10 and 3 `LatestN` 20 readers, each finishing within 5 s with no error; it also asserts 50 rows.

## Round 1 observations, now answered

- The `erased_below_persisted_test.go` row now gives the right reason for its other test: slices E5 and E6, and Go's full sweep.
- `TestStore_New`, `TestStore_AddEventRaw` and `TestStore_CreateLiveStream` are recorded in the `store_extended_test.go` row. `AddEventRaw` is an alias of `AddEvent` (Go's `store.go:142`); its unregistered-type refusal has no form here, since Rust payloads are typed.
- The `FastLoad` half of `snapshot_append_test.go` is now assigned to `gotoes-projection` (phase D).
- A row covers Go's contract suites on PostgreSQL ("with the test kit", `PLAN.md` phase E step 9; TIDY "2026-12-05, slice E3" item 9).
- `drop_tests.rs` names its Go test in a comment above the test.

## Tests added since round 1

I read each new test against the Go source it cites. Each asserts behaviour that source has; none asserts beyond it:

- `fill_tests.rs`: `persistedBound.covers` at the watermark itself, and a fill that fails other than as a refused write ends the read (`unfilledOrFailure`).
- `seam_tests.rs`: the waiting fill directly above the watermark sleeps on no clock.
- `refusal_tests.rs`: the fill-refused warning is given once per read (`fillRefusalWarned` is the reader's).
- `snapshot_tests.rs`: the snapshot holds only what the append's filters match.
- `selection_tests.rs`: `startBeforeLatestN` with filters; boundaries with `ToSequence`; deferred boundaries; the boundary failure as the stream's error; `readSequenceBounds`' assigned value; `roundFromTime` half up; `scanStored`'s columns; the stream staying ended.
- `stream_error_tests.rs`: an unreadable row; a failed read followed by a fresh read on the next `Next`. This matches `historical_stream.go`, which has no sticky error.
- `error/tests.rs`: `conflict_reason` and `batch_position`. These are B1's trait methods; no Go test.

The relay change in `watermark_read_tests.rs` makes the counted store connect through the relay. Before it, `host` added a second host beside the cluster's socket. The byte bound is unchanged.

## Table: Go tests and their status at f27d751

| Go test (file) | Status | Rust test / reason |
|---|---|---|
| `TestBuildQuery_GivenPerBranchBoundaries*` | ported | `query_sql/tests.rs::given_per_branch_boundaries_*` |
| `TestBuildQuery_GivenFromTime_*` | ported | `query_sql/tests.rs::given_a_time_start_when_built_then_it_uses_an_inclusive_utc_parameter` |
| `TestQueryBuilder_SingleFilter`, `_MultipleAggregateIDs` | ported | `basic_tests.rs` |
| `TestPostgresGetEventBySeq_*` (2) | ported | `basic_tests.rs` |
| `snapshot_retry_test.go` | ported | `snapshot_tests.rs::given_a_gap_filler_took_the_built_events_sequence_*` |
| `snapshot_append_test.go` | ported; `FastLoad` half with `gotoes-projection` (MAPPING row) | `snapshot_tests.rs::given_an_append_while_the_builder_runs_*` |
| `TestAppendEventFromSnapshot_*Notified`, `_GivenPgNotifyFails_*` | ported | `notify_tests.rs` |
| `snapshot_pool_test.go` | not applicable (MAPPING row: slice E7) | |
| `gap_fill_hold_test.go` (2) | ported at the fill (MAPPING row: E5, E8) | `fill_tests.rs` |
| `historical_refused_fill_test.go` (2) | ported | `refusal_tests.rs` |
| `checkpoint_refusal_test.go`: the three historical-read tests | ported (INSERT count not applicable, MAPPING row) | `refusal_tests.rs` |
| `checkpoint_refusal_test.go`: `TestSharedReader_*` (2), the started store's `Health` | not applicable (MAPPING rows: E5, E6) | |
| `watermark_guard_test.go` (3) | ported | `watermark_read_tests.rs` |
| `watermark_persistence_test.go`: `_WhenANewStoreReads_*`, `_GivenAnEventErasedBelowTheWatermark_*` | ported | `watermark_read_tests.rs` |
| `_GivenAPersistedWatermarkNearTheTip_*`, `_GivenOneThousandHolesInOneHundredThousandRows_*` | not applicable (MAPPING row; Go full sweep only; TIDY item 7) | |
| `erased_below_persisted_test.go` (2) | first ported (`fill_tests.rs`); second not applicable (MAPPING row: E5, E6) | |
| stream ordering contract, historical cases (page; append in flight; rolled back; gap marker but live; partial progress; concurrent readers) | ported | `contract_tests.rs` |
| stream ordering contract, live cases | not applicable (MAPPING row: E5) | |
| `TestFilterContract_GivenAPostgresStore_WhenQueriedHistorically_*` (15 cases) | ported | `filter_contract_tests.rs` |
| `TestBatchedHistoricalQueries` (4 cases) | ported | `basic_tests.rs::given_250_events_*` |
| `TestStore_WaitForSequence` | ported | `basic_tests.rs` |
| `TestStore_QueryEvents_ComplexFilters` (4), `_Pagination`, `_StreamPosition`, `_ConcurrentOperations` | ported | `extended_tests.rs` |
| `TestStore_New`, `TestStore_AddEventRaw`, `TestStore_CreateLiveStream` | not applicable (MAPPING row) | |
| `TestStoreCall_GivenAStatementBlockedOnALock_*`: the `GetEventBySeq`, `WaitForSequence`, `QueryEvents` cases | ported as decision 7 restates them (MAPPING row) | `drop_tests.rs` |
| Go's contract suites on PostgreSQL | not applicable (MAPPING row: the test kit, PLAN phase E step 9) | |

Nothing is missing or weakened.

## Round 1 record (0353d0bf57a559318dca0a22d01319d9b6418f5a)

The verdict was fail, with four weakened and one missing:

- Weakened: the `FromTime` UTC test used a UTC input.
- Weakened: the partial-progress case checked IDs only.
- Weakened: the batched `ToSequence` case had no bound check.
- Weakened: the several-intervals case counted only checkpoint warnings.
- Missing: four `store_extended_test.go` tests had no port.

There were five observations (a MAPPING reason, unmapped `store_extended` tests, the `FastLoad` attribution, no row for Go's contract suites on PostgreSQL, and a Go name only in a module doc). All are answered above.
