Commit: 602ce2877f548b7b06669def4821a78887a19eb5
Verdict: pass

# Fidelity review of slice SQ1, round 3 (second confirm pass)

Reviewed: 602ce2877f548b7b06669def4821a78887a19eb5, against round 2's commit b8aeba4693cfc941c7efbabfc7376221d326e7cd. Go reference: /home/user/gotoes at d9c89c7. I did not build; the change is small enough to check by reading the diff.

## What changed

`git diff b8aeba4 602ce28` touches these files outside `reviews/`: `crates/gotoes-sqlite/src/open/tests.rs`, the new `crates/gotoes-sqlite/src/open/tests/lock_tests.rs`, the library files `sql.rs` and `stream.rs`, and `TIDY.md` (items 13 and 14 of slice SQ1). It changes nothing in `crates/gotoes-memorystore`, `crates/gotoes-testkit`, `crates/gotoes` or `MAPPING.md`, and nothing in `gotoes-sqlite`'s `fixture_tests.rs`, `storage_tests.rs`, `tests/`, the `#[path]` lines, or the three ported copies (`append/tests.rs`, `erasure/expired_tests.rs`, `lifecycle/tests.rs`). The source of every Go-derived test that runs on the SQLite store is therefore byte for byte what rounds 1 and 2 checked.

Library changes: `sql::counter` also refuses a counter whose highest sequence is below its seed (`the sequence counter holds {last}, below its seed {seed}`); the doc comment of `QueryStream`'s `Debug::fmt` is reworded. The new refusal cannot be met by a database the store wrote (the store writes the seed as the highest sequence and only moves it up), so it changes no Go-derived test's outcome.

## The account of which memory-store tests run on the SQLite store still holds

No file that carries or includes a memory-store test changed, and no `mod` or `#[path]` line that brings them in changed (the only new `mod` line is `mod lock_tests;` in `open/tests.rs`). The round-1 table below therefore holds unchanged for this commit.

## Go-derived tests lost or weakened

None. The diff removes and rewrites tests only in `open/tests.rs`, all of which are Area Q only (Go has no SQLite store):

- `given_another_connection_holding_the_write_lock_when_appended_then_storage_at_once` moved from `open::tests` to `open::tests::lock_tests` with its body unchanged. Not weakened.
- `given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused` keeps its two cases and their exact details, adds a third (highest sequence 4 below seed 5), and now opens each case both with `seeded_after(5)` and without a seed (6 opens, was 2). More cases, the same exact comparison: not weakened.

## New Rust tests and what supports them

- `lock_tests::given_another_connection_holding_the_write_lock_when_opened_then_storage_at_once`: the `SqliteStore` row ("a statement that meets such a writer's lock fails at once with `Error::Storage` (`OpenError::Storage` while opening)"). The 1 s bound is against rusqlite's 5 s default, and the comment says so.
- `lock_tests::given_an_opened_store_then_its_connection_does_not_wait_for_a_lock` (`PRAGMA busy_timeout` reads 0 on an in-memory and a file store): the same row ("Until slice SQ3 sets `busy_timeout`"). It checks the mechanism behind the row's rule rather than the rule itself; it asserts nothing beyond the row.
- The third case of `given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused` (highest sequence below the seed): not supported by any Go test, Go source or Area Q row. Like the two cases round 2 reported (item 1 under "Not supported"), it asserts a refusal at `open` with `OpenError::Storage` and the store's own text, where the `OpenError` row describes `Storage` as SQLite failing to open or create the tables with SQLite's message as `detail`. `TIDY.md` item 14 (a) now records this for the founder, covering all three cases. It is consistent with the `seeded_after` row's account of the counter (it starts at S and holds the highest sequence given), but no row states the refusal.

Round 2's other unsupported item (`storage_tests::given_metadata_that_cannot_be_written_as_json_when_appended_then_storage_and_nothing_stored`, `TIDY.md` item 9) and its inferred item (an unresolved live query after `close` yields `StreamClosed`, now `TIDY.md` item 14 (b)) are unchanged. `MAPPING.md` has not been changed for any of them; they remain for the founder and are not missing or weakened Go tests.

## Missing or weakened

None.

---

# Fidelity review of slice SQ1, round 2 (confirm pass)

Reviewed: b8aeba4693cfc941c7efbabfc7376221d326e7cd, against round 1's commit 6bc26f545ffdccef4df25d98666e63936c7c9c69. Go reference: /home/user/gotoes at d9c89c7.

## What changed

`git diff 6bc26f5 b8aeba4` touches these files in `crates/`: `gotoes-sqlite/src/open/tests.rs`, `src/storage_tests.rs`, `tests/sequences.rs` (its header comment only), and the library files `open.rs`, `sql.rs`, `stream.rs`, `lifecycle.rs` and `public-surface.txt`. It changes nothing in `crates/gotoes-memorystore`, `crates/gotoes-testkit` or `crates/gotoes`, and nothing in `gotoes-sqlite`'s `fixture_tests.rs`, `tests/contracts.rs`, the `#[path]` lines, or the three ported copies (`append/tests.rs`, `erasure/expired_tests.rs`, `lifecycle/tests.rs`). The source of every Go-derived test that runs on the SQLite store is therefore byte for byte what round 1 checked.

The library changes are: rusqlite's busy timeout set to zero at open; `sql::counter` refuses a counter whose highest sequence is below 0 or whose seed is below 1; an unresolved query whose store has closed since resolves to `StreamClosed`; and comment and `#[expect]` reason text. None of them changes what a Go-derived test asserts.

## The account in round 1 still holds

I built the crate in a scratch worktree (own `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=2`, under `timeout`) and then removed it. Every test passes:

| Binary | gotoes-sqlite at round 1 | at b8aeba4 |
|---|---|---|
| unit tests (`src/`) | 198 | 211 |
| `tests/contracts.rs` | 10 | 10 |
| `tests/public_api.rs` | 2 | 2 |
| `tests/sequences.rs` | 2 | 2 |

I compared the `--list` output of the two unit-test binaries again. All 176 of the memory store's unit tests still run in `gotoes-sqlite` under the same path and name, except the two renamed in the ported `append/tests.rs`, as in round 1. The 211 are 174 shared names, the 2 renamed tests, 18 in `open::tests` (was 14) and 17 in `storage_tests` (was 8). `tests/contracts.rs` runs the same ten kit suites. The round-1 table below therefore holds unchanged for this commit.

## Go-derived tests lost or weakened

None. One test was removed and replaced in `open/tests.rs`, and it has no Go counterpart (Area Q only):

- `given_a_table_without_a_column_the_store_uses_when_opened_then_it_is_refused` keeps its name. Before, it removed `has_expiry` and `data` from `events` and `seed` from `sequence_counter`, and checked that the detail contained the column's name. Now it removes every column of both tables in turn (13 cases, the 3 old ones included) and checks that the detail starts with `no such column: <name> `. More cases and a stricter comparison: not weakened.

`storage_tests::given_storage_then_its_text_and_kind` gains three assertions (no `source`, no held store error, no batch position), which closes the MAPPING gap round 1 reported.

## New Rust tests and what supports them

Go has no SQLite store, so none of these has a Go test behind it. Each is checked against `MAPPING.md` Area Q.

Supported by an Area Q row:

- `open::tests::given_events_and_a_counter_table_without_its_row_when_opened_then_it_is_refused`: the `seeded_after` row ("a database that holds events and no counter row is refused at `open` with `OpenError::Storage`"). It asserts the exact detail, as the round-1 test of the same refusal does; the row gives no text (round 1's note applies).
- `open::tests::given_another_connection_holding_the_write_lock_when_appended_then_storage_at_once`: the `SqliteStore` row ("a statement that meets such a writer's lock fails at once with `Error::Storage`"). The 1 s bound is against rusqlite's 5 s default, and the comment says so.
- `open::tests::given_a_file_seeded_after_1_when_opened_again_with_that_seed_then_it_is_taken`: the `seeded_after` row (a seed on a database created before is checked; the same seed is taken; the first event is S + 1).
- `storage_tests::given_an_insert_refused_part_way_through_a_batch_then_nothing_is_stored`: the `Error` row ("A failed append stores nothing ... and takes no sequence").
- `storage_tests::given_an_unreadable_expiring_row_when_expired_events_are_erased_then_none_are_and_the_run_fails`: the `start`/`close` row (a failed run is rolled back) and the `Error` row.
- `storage_tests::given_an_unreadable_row_when_a_snapshot_is_taken_then_storage_before_the_build`: the trait-impl row (`Error::Storage` added to each method's errors; the snapshot's behaviour is the memory store's, which reads before it calls the builder).
- `storage_tests::given_an_unresolved_latest_n_query_when_mended_then_its_window_is_reported_first`, `..._time_query_when_mended_then_its_start_time_is_reported_first`, `given_an_unreadable_row_when_a_live_query_is_made_then_storage_until_it_is_mended`: the `QueryStream` row's unresolved-query rule.
- `storage_tests::given_a_live_read_with_a_limit_then_a_storage_error_is_not_counted_against_it`: the `QueryStream` row (a failed live poll yields `Storage` and reads again from the same position) with the memory store's limit rule (slice Q1), which counts events, not errors.
- `storage_tests::given_an_unresolved_live_query_when_the_store_is_closed_then_the_stream_is_closed`: supported by inference, not by explicit text. The `QueryStream` row gives the memory store's ends and refusals (a live stream yields `StreamClosed` once `close` is called; `QueryStart` gives `StreamClosed` for a live read the store has closed) and, separately, says an unresolved query yields `Storage` while its reads fail. It does not say which applies to an unresolved live query after `close`. The test picks `StreamClosed`, which matches Go's memory store (`Next` after `Close` returns `ErrStreamClosed`). The row could say so.

Not supported by any Go test, Go source or Area Q row (for the founder; not a missing or weakened Go test):

1. `open::tests::given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused` asserts that a counter with `last_seq` below 0 or `seed` below 1 is refused at `open` with `OpenError::Storage` and the exact details `the sequence counter holds -1, below 0` and `the sequence counter's seed is 0, below 1`. No row states this refusal. The `OpenError` row describes `Storage` as SQLite failing to open or create the tables, with SQLite's message as the detail; these details are the store's own text. `TIDY.md` item 11 records the change (cold finding 6) but no row was added.
2. `storage_tests::given_metadata_that_cannot_be_written_as_json_when_appended_then_storage_and_nothing_stored` asserts that an event whose expiry is in the year -1 is refused with `Error::Storage`. The `Error` row defines `Storage` as a failed statement or an unreadable stored row, which this is not, and the trait-impl row says each method's behaviour is the memory store's, which stores such an event (as Go's memory store does; no Go test uses such a time, checked by searching Go's tests at d9c89c7). This test asserts a departure from the memory-store contract. `TIDY.md` item 9 records it for the founder with two choices (add it to the row, or store the times as columns in SQ2).

## Missing or weakened

None.

---


# Fidelity review of slice SQ1, round 1

Reviewed: 6bc26f545ffdccef4df25d98666e63936c7c9c69. Verdict at that commit: pass.

Base: f85d753bdbe1e6351c2c1a0ee06205895ab8bb55. Go reference: /home/user/gotoes at d9c89c7.

Go has no SQLite store. The Go tests that cover the slice's behaviour are the ones Go runs on any store: `memorystore/*_test.go` (26 files, 76 test and benchmark functions) and the `internal/testutil` contract suites and `eventstore_test.go` / `example_migration_test.go`. The memory store's ports of these already exist (`crates/gotoes-memorystore`, `crates/gotoes-testkit`). This review checks that each one runs on `SqliteStore` and asserts no less there.

## How the memory store's tests reach the SQLite store

I built and ran both crates in a scratch worktree (own `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=2`, under `timeout`), then removed it. All tests pass:

| Binary | gotoes-memorystore | gotoes-sqlite |
|---|---|---|
| unit tests (`src/`) | 176 | 198 |
| `tests/contracts.rs` | 10 | 10 |
| `tests/public_api.rs` | 1 | 2 |
| `tests/sequences.rs` | none | 2 |

I compared the `--list` output of the two unit-test binaries. Every one of the memory store's 176 unit tests runs in `gotoes-sqlite` under the same module path and name. The only exceptions are two renamed tests in the ported `append/tests.rs` (below). The other 22 SQLite unit tests are new: `open::tests` (14) and `storage_tests` (8).

### Compiled unchanged with `#[path]` (the same source file, so the same assertions)

- `append/batch_tests.rs`, `append/idempotency_tests.rs`, `append/random_seq_ref_tests.rs`, `append/seq_ref_tests.rs` (`crates/gotoes-sqlite/src/append.rs:18-29`)
- `erasure/aggregate_tests.rs`, `erasure/tests.rs` (`erasure.rs:17-24`)
- `error/tests.rs` (`error.rs:10-12`)
- `traits/tests.rs` (`traits.rs:21-23`)
- `query/at_least_tests.rs`, `query/latest_schema_tests.rs`, `query/start_tests.rs`, `query/tests.rs` (`query.rs:20-31`)
- `live/contract_tests.rs`, `live/race_tests.rs`, `live/reported_start_tests.rs`, `live/start_tests.rs`, `live/tests.rs` (`live.rs:31-45`)
- `filter_contract_tests.rs`, `limit_tests.rs` (`lib.rs:73-81`)

These files use the store only through `crate::MemoryStore` and the helpers in `fixture_tests.rs`. `crates/gotoes-sqlite/src/fixture_tests.rs` gives them the same names. I compared it with the memory store's `fixture_tests.rs`, and every shared helper keeps its meaning:

- `MemoryStore` is a type alias for `SqliteStore`.
- `new`, `with_clock` and `with_parts` open a new database in memory.
- `write()` returns the locked connection. `live/race_tests.rs:198` holds it to keep an append waiting, and holding it blocks the store as the memory store's write lock does.
- `stored_ids` reads `SELECT id FROM events ORDER BY seq`, which is Go's `StoredIDs` (`export_test.go`).
- `stored_keys` counts rows where the memory store counted entries of its idempotency index. In SQLite the key is the row's `UNIQUE` constraint (`sql.rs:42`), with no index kept beside it, so the count measures the same thing. No Go test asserts a key count: Go's `export_test.go` has no such accessor. Go's behaviour, that an erased ID can be appended again, is checked by `given_an_erased_event_when_its_id_is_appended_again_with_other_content_then_it_is_a_new_event` and `given_a_removed_event_then_its_id_can_be_appended_again`, which both run on SQLite. Not weakened.

### Ported copies (I diffed each against the memory store's original)

- `crates/gotoes-sqlite/src/append/tests.rs` against `gotoes-memorystore/src/append/tests.rs`.
  - Four lines that set `store.write().highest` now call `set_highest`, which sets the database's counter (`UPDATE sequence_counter SET last_seq`). The assertions that follow are unchanged.
  - The `Debug` text is `SqliteStore { .. }`, as in MAPPING Area Q.
  - `given_a_default_store_...` and `given_two_default_stores_...` became `given_a_new_store_...` and `given_two_new_stores_...`, built with `new()` (`open_in_memory`), because MAPPING Area Q says the store has no `Default`. Their assertions are the same.
  - No assertion was removed or loosened. Not weakened.
- `crates/gotoes-sqlite/src/erasure/expired_tests.rs` against the memory store's. The only change is `.expect("a run")` on `erase_expired_at`, which returns a `Result` here. Every `assert_eq!` on the count erased and on `stored_ids` / `stored_keys` is kept. Not weakened.
- `crates/gotoes-sqlite/src/lifecycle/tests.rs` against the memory store's. The only change is the three `StartError` texts, `memorystore:` to `sqlite:`, as MAPPING Area Q's `StartError` row gives them. Not weakened.

### Contract suites from `gotoes-testkit`

`crates/gotoes-sqlite/tests/contracts.rs` runs the same ten kit suites as `crates/gotoes-memorystore/tests/contracts.rs`:

- `assert_start_position`, `assert_time_erasure`, `assert_latest_schema_type`, `assert_reserved_keys`, `assert_seq_ref_encoding`, `assert_snapshot_append`, `assert_store_lifecycle`, `assert_behind_consumer`, `assert_stream_ordering`, `assert_all_stores`
- with the same `NOW_START` (`AfterNewest`, Go's `FromNowAfterNewest` in `memorystore/start_position_test.go`) and the same runtime flavour.

`assert_all_stores` also runs `assert_query_start` (`crates/gotoes-testkit/src/contract/all_stores.rs:51-56`).

### Memory-store Go tests whose Rust port lives elsewhere

- `crates/gotoes-testkit/tests/memory_store.rs` runs the kit's suites on the memory store as the kit's own check. On SQLite every suite in it runs from `tests/contracts.rs`; `assert_query_start` runs inside `assert_all_stores`. Some of its tests are not repeated on SQLite, and none is a store contract from Go:
  - the run of `assert_all_stores` and `assert_query_start` on a `current_thread` runtime;
  - the check of `BEHIND_CONSUMER_BOUND_BYTES`, a kit constant;
  - the two `should_panic` tests of the kit's runtime check.
- `crates/gotoes-server` ports some memory-store Go tests through the server: `batch_test.go`, `get_by_seq_test.go`, `health_test.go`, `TestMemoryStore_BasicOperations`, `TestMemoryStore_Idempotency`, `TestQueryEvents_MultipleFilters`, `TestReservedKeyContract`. Each also has a port in the memory store's `src/` or the kit, and that port runs on SQLite (table below). The server tests check the server over the memory store, and are out of this slice.
- `TestHistoricalStream_GetChannel`, `TestLiveStream_GetChannel` and `TestLiveStream_GetChannelWithOptions` are ported through `gotoes::ErrorBackoff` in `traits/tests.rs`, which is compiled into `gotoes-sqlite`.
- `crates/gotoes-memorystore/tests/public_api.rs` has no Go counterpart: it checks the public items. `crates/gotoes-sqlite/tests/public_api.rs` is the same test with SQLite's items, plus a second test for `OpenOptions` and `OpenError`. Nothing from the memory store's version is dropped except `MemoryStore::default()`, which SQLite does not have (MAPPING Area Q).

## Go tests and their status on the SQLite store

"Unchanged" means the memory store's file, compiled into `gotoes-sqlite` with `#[path]`. "Copy" means a ported copy, checked above. Every Rust test named below runs in both crates.

### `memorystore/*_test.go`

| Go test | Status | Rust test (file; runs on SQLite as) |
|---|---|---|
| `TestMemoryStore_BasicOperations` | ported | `append::tests::given_an_event_when_appended_then_it_takes_sequence_1_and_reads_back` (copy) |
| `TestMemoryStore_Idempotency` | ported | `append::tests::given_an_event_with_an_id_when_appended_twice_then_the_second_reports_the_first_sequence` (copy) |
| `TestMemoryStore_LiveStreaming` | ported | `live::tests::given_a_live_stream_when_an_event_is_appended_on_another_task_then_it_is_received` (unchanged) |
| `TestAddEventBatch_GivenAnEmptyBatch_*` | ported | `append::batch_tests::given_an_empty_batch_when_appended_then_it_returns_no_sequences` (unchanged) |
| `TestAddEventBatch_GivenALaterValidationFailure_*` | ported | `append::batch_tests::given_a_later_event_that_is_refused_when_appended_then_nothing_is_stored_and_sequences_are_unchanged` (unchanged) |
| `TestAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_*` | ported | `append::batch_tests::given_an_id_repeated_with_another_payload_within_the_batch_...` (unchanged) |
| `TestAddEventBatch_GivenAConflictingIDAlreadyInTheStore_*` | ported | `append::batch_tests::given_an_id_already_stored_with_another_payload_when_a_batch_repeats_it_...` (unchanged) |
| `TestAddEventBatch_GivenAReferenceToAnEarlierEvent_*` | ported | `append::batch_tests::given_a_reference_to_an_earlier_event_when_appended_then_it_reads_back_as_that_events_sequence` (unchanged) |
| `TestAppend_GivenOneEvent_WhenUsingSingleOrBatchAppend_*` | ported | `append::batch_tests::given_one_event_when_appended_alone_or_as_a_batch_then_the_stored_events_are_the_same` (unchanged) |
| `TestMemoryAppend_GivenAnIdenticalEventKeyAndContent_*` | ported | `append::idempotency_tests::given_an_identical_key_and_content_when_retried_then_it_already_exists_at_the_original_sequence` (unchanged) |
| `TestMemoryAppend_GivenAnIdenticalEventKeyAndPayloadWithDifferentOrigin_*` | ported | `append::idempotency_tests::given_an_identical_key_and_payload_with_another_origin_when_retried_then_the_original_origin_is_kept` (unchanged) |
| `TestMemoryAppend_GivenAnIdenticalEventKeyWithDifferentContent_*` | ported | `append::idempotency_tests::given_an_identical_key_with_another_payload_...`, `..._with_another_schema_type_...` (unchanged) |
| `TestMemoryAddEventBatch_GivenAConflictingStoredDuplicate_*` | ported | `append::idempotency_tests::given_a_batch_holding_a_conflicting_stored_key_when_appended_then_nothing_from_the_batch_is_stored` (unchanged) |
| `TestAtLeastSequence_GivenASequenceTheStoreHolds_*` | ported | `query::at_least_tests::given_a_sequence_the_store_holds_then_the_read_returns_its_events` (unchanged) |
| `TestAtLeastSequence_GivenASequenceAboveEveryCommittedOne_*` | ported | `query::at_least_tests::given_a_sequence_above_every_assigned_one_then_the_read_is_refused_naming_both` (unchanged) |
| `TestAtLeastSequence_GivenToSequenceAtTheTipAndAnAtLeastSequenceAboveIt_*` | ported | `query::at_least_tests::given_an_upper_bound_at_the_highest_and_at_least_above_it_then_the_read_returns_its_events` (unchanged) |
| `TestAtLeastSequence_GivenTheTipsEventErased_*` | ported | `query::at_least_tests::given_the_highest_event_erased_when_a_read_asks_for_its_sequence_then_it_returns_the_events_below` (unchanged) |
| `TestAtLeastSequence_GivenANegativeValue_*`, `TestAtLeastSequence_GivenALiveQuery_*` | not applicable | MAPPING.md row "`TestAtLeastSequence_GivenANegativeValue_*`; ..." (no Rust form) |
| `TestFromPrimary_GivenAHistoricalQuery_ThenItReadsAsWithout` | ported | `query::tests::given_a_read_from_the_primary_then_it_reads_as_without` (unchanged) |
| `TestFromPrimary_GivenALiveQuery_*` | not applicable | same MAPPING.md row |
| `TestGetEventBySeq_GivenAStoredEvent_*` | ported | `query::tests::given_a_stored_event_when_read_by_sequence_then_it_is_returned` (unchanged) |
| `TestGetEventBySeq_GivenAMissingSequence_*` | ported | `query::tests::given_a_missing_sequence_when_read_then_it_is_not_found` (unchanged) |
| `TestGetEventBySeq_GivenAnExpiredEvent_*` | ported | `query::tests::given_an_expired_event_when_read_by_sequence_then_it_is_not_found` (unchanged) |
| `TestEraseAggregateEventsDeletesFactsAndRollupsForExactlyOneAggregate` | ported | `erasure::aggregate_tests::given_an_aggregate_and_neighbours_differing_by_one_part_when_erased_then_only_its_events_go` (unchanged) |
| `TestEraseAggregateEventsRejectsEmptyParametersWithoutDeleting` | ported | `erasure::aggregate_tests::given_a_scope_with_an_empty_part_when_erased_then_it_is_refused_naming_it_and_nothing_goes` (unchanged) |
| `TestEraseAggregateEventsRemovesIdempotencyKeysSoErasedIDsCanBeReused` | ported | `erasure::aggregate_tests::given_an_erased_event_when_its_id_is_appended_again_with_other_content_then_it_is_a_new_event` (unchanged) |
| `TestEraseAggregateEventsReturnsZeroWhenNothingMatches` | ported | `erasure::aggregate_tests::given_no_event_of_the_aggregate_when_erased_then_none_are_removed` (unchanged) |
| `TestEraseExpired_GivenEventsExpiredBeforeAndWithinTheMarginAndUnexpired_*` | ported | `erasure::expired_tests::given_events_expired_before_and_within_the_margin_and_unexpired_then_only_those_before_the_margin_go` (copy); `erasure::tests::given_events_expired_before_and_within_the_margin_and_unexpired_then_only_the_first_is_erasable` (unchanged) |
| `TestEraseExpired_GivenARemovedEvent_ThenItsIDCanBeAppendedAgain` | ported | `erasure::expired_tests::given_a_removed_event_then_its_id_can_be_appended_again` (copy) |
| `TestEraseExpired_GivenALiveStreamBehindTheRemovedEvents_*` | ported | `erasure::expired_tests::given_a_live_stream_behind_a_removed_event_then_it_delivers_the_rest_in_order` (copy) |
| `TestErasureLoop_GivenAnEventExpiredPastTheMargin_*` | ported | `lifecycle::tests::given_an_event_expired_past_the_margin_when_a_minute_passes_after_start_then_it_is_removed` (copy) |
| `TestErasureLoop_GivenAStoreClosedStraightAfterStart_*` | ported | `lifecycle::tests::given_a_store_closed_straight_after_start_when_a_minute_passes_then_nothing_is_removed` (copy) |
| `TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose` | ported | `lifecycle::tests::given_a_store_before_start_while_started_and_after_close_then_its_health_is_ok_with_no_reasons` (copy) |
| `TestFilterContract_GivenAMemoryStore_WhenQueriedHistorically_*` | ported | `query::tests::given_the_filter_contract_when_each_case_is_read_historically_then_it_returns_the_contracts_events` (unchanged; every case of `golden/filter_contract.json`) |
| `TestFilterContract_GivenAMemoryStore_WhenStreamed_*` | ported | `live::contract_tests::given_the_filter_contract_when_each_case_is_streamed_then_it_delivers_the_contracts_events_before_the_sentinel` (unchanged) |
| `TestLiveStreamDeliversEveryEventOnceInOrderAcrossTheHistoryBoundary` | ported | `live::tests::given_history_read_in_part_when_events_are_appended_while_it_reads_then_each_is_delivered_once_in_order` (unchanged) |
| `TestLiveStreamNextAfterCloseReturnsStreamClosedEvenWithEventsUnread` | ported | `live::tests::given_unread_events_when_the_store_is_closed_then_every_read_is_stream_closed` (unchanged) |
| `TestLiveStreamOnlineIsFalseForHistoryAndTrueForEventsAppendedAfterItOpened` | ported | `live::tests::given_two_events_before_the_stream_and_one_after_then_only_the_last_is_online` (unchanged) |
| `TestLiveStreamSubscribersAtDifferentSpeedsEachSeeEveryEventOnceInOrder` | ported | `live::tests::given_eight_readers_at_different_speeds_then_each_sees_every_event_once_in_order` (unchanged) |
| `TestAppendsConcurrentWithLatestNStreamCreationDoNotDeadlock` | ported | `live::tests::given_appends_on_one_thread_when_latest_n_streams_are_made_on_another_then_both_finish` (unchanged) |
| `TestLiveStreamStillDeliversUnreadEventsAfterAnAggregateIsErased` | ported | `live::tests::given_a_reader_past_an_aggregate_when_it_is_erased_then_the_unread_events_still_come_in_order` (unchanged) |
| `TestFromLatestSchemaTypeLiveStreamRefusesOtherStartSelectorsAndDeliversTheTail` | ported | `live::tests::given_a_live_read_from_the_latest_schema_type_when_more_are_appended_then_it_delivers_the_boundary_and_the_tail` (unchanged) |
| `TestLiveStreamReturnsTheCreationContextErrorBeforeDeliveringUnreadEvents`, `TestLiveStreamReturnsTheNextContextErrorBeforeDeliveringUnreadEvents` | not applicable | MAPPING.md row "`RunStreamLifecycleContract` (`TestStreamLifecycleContract`), the context cases of `live_stream_test.go`, ..." |
| `TestLiveStreamEventDelivery` (`stream_test.go`) | ported | `live::tests::given_a_reader_waiting_when_a_second_event_is_appended_then_each_is_delivered_once` (unchanged) |
| `TestLiveStreamSinceSequence` (`stream_test.go`) | ported | `live::tests::given_five_events_when_read_live_after_the_third_then_the_fourth_and_fifth_come` (unchanged) |
| `TestCloseRemovesTheSubscriptionFromThePublisherSet` | ported | `live::tests::given_two_live_streams_when_one_is_dropped_then_only_the_other_is_registered` (unchanged) |
| `TestPublisherSignalsOnlyTheSubscribersWhoseStreamWouldReturnTheEvent` | ported | `live::tests::given_readers_of_two_namespaces_when_events_of_one_are_appended_then_only_its_reader_is_woken_once` (unchanged) |
| `TestSignalWithAPendingSignalReturnsAtOnce` | not applicable | MAPPING.md row "`subscription_test.go` / ported in part" |
| `TestStore_WaitForSequence` | ported | `traits::tests::given_a_sequence_assigned_or_not_when_waited_for_then_it_returns_at_once_or_is_refused` (unchanged) |
| `TestStore_EventMatchesSingleFilter` | ported | `query::tests::given_two_events_when_read_with_each_filter_then_the_filter_decides_which_is_returned` (unchanged) |
| `TestQueryEvents_MultipleFilters` | ported | `query::tests::given_two_filters_when_read_then_events_either_accepts_are_returned_in_order` (unchanged) |
| `TestLiveStream_GetChannel`, `TestLiveStream_GetChannelWithOptions` | ported | `traits::tests::given_a_live_read_through_the_back_off_when_five_events_are_appended_then_each_comes` and its neighbours (unchanged) |
| `TestHistoricalStream_GetChannel` | ported | `traits::tests::given_three_events_when_read_historically_through_the_back_off_then_three_come_and_it_ends` (unchanged) |
| `TestStore_AddEvent_Errors` | not applicable | MAPPING.md row "`TestStore_AddEvent_Errors` / no Rust form" |
| `TestStartPositionContract`, `TestTimeErasureContract` | ported | `tests/contracts.rs`: `given_the_start_position_contract_...`, `given_the_time_erasure_contract_...` |
| `TestFromLatestSchemaTypeContract` | ported | `tests/contracts.rs`: `given_the_latest_schema_type_contract_...` |
| `TestStreamOrderingContract` | ported (cases with no append in flight) | `tests/contracts.rs`: `given_the_stream_ordering_contract_...`. The cases that need an append in flight are not applicable: MAPPING.md row "the cases of `RunStreamOrderingContract` that need an append in flight". Go skips them on the memory store too. |
| `TestReservedKeyContract`, `TestSnapshotAppendContract` | ported | `tests/contracts.rs`: `given_the_reserved_key_contract_...`, `given_the_snapshot_append_contract_...` |
| `TestSeqRefEncodingContract` | ported | `tests/contracts.rs`: `given_the_seq_ref_encoding_contract_...`; the marker cases also in `append::random_seq_ref_tests`, `append::seq_ref_tests` (unchanged) |
| `TestStoreLifecycleContract` | ported | `tests/contracts.rs`: `given_the_store_lifecycle_contract_...` |
| `TestBehindConsumerContract` | ported | `tests/contracts.rs`: `given_the_behind_consumer_contract_...` |
| `TestStreamLifecycleContract` | not applicable | MAPPING.md rows "`RunStreamLifecycleContract` ..." (Area M) and "`testutil.RunStreamLifecycleContract`, ..." (Area T) |
| `TestPayloadIsolationContract`, `TestPayloadDecodeContract`, `TestExternalRegistryContract` (`payload_isolation_test.go`) | not applicable | MAPPING.md row "`payload_unregistered_test.go`, `stream_decode_failure_test.go`, `TestPayloadIsolationContract`, ..." |
| `TestGetEventBySeq_GivenASchemaTypeTheRegistryCannotDecode_*` (`payload_unregistered_test.go`) | not applicable | same row |
| `TestHistoricalStream_GivenAnUndecodableEventAndEightReaders_*`, `TestStreams_GivenADecodeErrorWasReturned_*` (`stream_decode_failure_test.go`) | not applicable | same row |
| `TestAddEvent_GivenSixteenTimesTheHistory_*`, `BenchmarkReviewMemoryAppend` (`append_cost_test.go`) | not applicable | MAPPING.md row "`append_cost_test.go` / no Rust form" |
| `BenchmarkHistoricalRead1000` (`read_bench_test.go`) | not applicable | MAPPING.md row "`TestHistoricalStream_GetChannel` (`store_extended_test.go`), `read_bench_test.go`" |

### `internal/testutil`

| Go test | Status | Rust test |
|---|---|---|
| `TestAddEvent`, `TestIdempotency`, `TestQueryEvents`, `TestQueryWithFilters`, `TestWaitForSequence`, `TestStreaming` (`eventstore_test.go`, under `RunWithAllStores`) | ported | `tests/contracts.rs`: `given_the_tests_of_every_store_then_the_store_keeps_them` (`assert_all_stores`) |
| `TestExample_NewStyle` (`example_migration_test.go`) | ported | the same test |
| `TestExample_OldStyle` | ported (covered) | It appends one typed event to a new memory store and asserts a sequence above 0. `append::tests::given_a_new_store_then_it_is_empty_and_appends_from_sequence_1` (copy) asserts sequence 1 on a new store. No Rust comment names `TestExample_OldStyle`, and MAPPING.md has no row for it. The gap was already there before SQ1 and is not in this slice's diff. |
| `TestExample_Specific` | nothing to port | Its two subtests have empty bodies and assert nothing. As with `TestExample_OldStyle`, no MAPPING.md row names it. |
| `postgres_*_test.go` (`TestPlanDrop_*`, `TestDropTestObjects_*`, `TestListCandidates_*`, `TestDropObjects_*`, `TestIsDroppable_*`, `TestPostgresTableFromEnv_*`, `TestPostgresSchemaFromEnv_*`, `TestDropOrFail_*`, `TestPostgresFullSweep_*`, `TestNewObjectName_*`, `TestObjectName_*`), `TestMain` | not applicable to this slice | Go's PostgreSQL test harness, not a store contract. Out of the slice. |

The table cases inside these Go tests are not re-audited case by case here. The memory store's ports were reviewed in their own slices, and SQ1 runs the same source files unchanged (or copies with no assertion removed), so each table case asserted on the memory store is asserted on the SQLite store.

## Rust tests in `gotoes-sqlite` with no Go test or Go source behind them

None of these asserts behaviour against Go. Each is specified by MAPPING.md Area Q, as the lead's brief expects, and is not a fault.

- `src/open/tests.rs` (14 tests): the seed (decision 97), reopening a file, the seed checked on reopen (`SeedMismatch`), refusing a database with events and no counter, refusing tables that lack a column, a path in a missing directory, `OpenError` texts, `OpenOptions` `new`/`default`/clock. Each matches the Area Q rows for `SqliteStore`, `OpenOptions`, `seeded_after` and `OpenError`.
  - `given_events_and_no_counter_when_opened_then_it_is_refused_and_nothing_is_changed` (line 239) asserts the exact detail `the database holds events and no sequence counter`. The `OpenError` row describes `detail` as "SQLite's message" and gives no text for this refusal. The assertion is stricter than the row, not looser. The row could name the text.
- `src/storage_tests.rs` (8 tests): `Error::Storage` from an unreadable row (historical read, query resolution, live poll, read by sequence, append against the row's key), a refused delete (time erasure, aggregate erasure), and `Storage`'s text and kind. They match the Area Q rows for `Error` and `QueryStream`. The row also says `Storage` has no source and no batch position. No test asserts those two; this is a gap against MAPPING, not against Go.
- `tests/sequences.rs` (2 tests): sequences are not given again after the newest event is erased and the file is reopened. This is from the Area Q `EventStore` row ("the counter, not `max(seq)`"). Go's memory store gives the same rule in memory (`nextSeq`). The file's header says "Go: the counter rule of founder decision 97", which credits Go with a founder decision. The wording could be "Founder decision 97".
- `tests/public_api.rs` `given_the_public_items_then_a_store_opens_seeded_and_an_open_is_refused`: checks the public surface of `OpenOptions` and `OpenError` (Area Q).
- MAPPING-only behaviour with no test (not a fidelity fault): the Area Q `start`/`close` row says a failed erasure run is rolled back and tried again at the next minute. `storage_tests::given_a_delete_refused_when_expired_events_are_erased_then_none_are_and_the_run_fails` covers the rollback of one run; no test covers the retry by the loop.

## Missing or weakened

None.
