Commit: cf8de7c3d69056320c7d95ce8b42f19e0b953561
Verdict: fail

# Fidelity review of slice E2a, confirm round

Reviewed: branch `slice-E2a-main` at `cf8de7c`, the rework of `e1bf7e3`, against Go `gotoesdev/gotoes` at `d9c89c7` and lib/pq v1.10.9 (`/root/go/pkg/mod/github.com/lib/pq@v1.10.9`, the version in Go's `go.mod`).
Tests run: `timeout 300 cargo nextest run -p gotoes-postgres append`: 90 passed in 2.8 s. Run three more times under `timeout 120`: 90 passed each time, 3.1 to 3.4 s.

## Why the verdict is fail

All the round-1 points are fixed, and every citation of a Go test is true. One record is not true. It is the record that justifies the replaced drop test.

The module doc of `crates/gotoes-postgres/src/append.rs` (lines 15 to 17) and the doc of `query_append_statement` (lines 154 to 156) say that parse, bind, execute and sync go to the server in one message, "as lib/pq sends a query with arguments". lib/pq v1.10.9 does not do that. Go's DSN has no `binary_parameters` (there is no such text anywhere in the Go repository), so `conn.query` (`conn.go` 891 to 922) calls `cn.prepareTo(query, "")`. `prepareTo` (830 to 850) sends Parse, Describe and Sync and waits for ParseComplete, the descriptions and ReadyForQuery. Only after that does `stmt.exec` (1425 to 1465) send Bind, Execute and Sync. So that is two messages, with the second sent only after the parse has finished. What is true is that lib/pq uses the unnamed statement and leaves no prepared statement. The MAPPING row for `Store.appendBatch` claims only that, and is correct.

This matters for the replaced test. `drop_tests::given_an_append_dropped_while_its_statement_waits_to_be_parsed_then_it_is_stored_when_the_lock_goes` now asserts that an append dropped while its statement waits to be parsed is stored once the lock goes. Under lib/pq the execute is never sent while the parse waits. In Go a call is abandoned only through its context, and `watchCancel` then sends a cancel request that ends the waiting Parse with 57014, so nothing is stored. The round-1 test ("nothing is stored") had the outcome Go has at that point. The new test has the opposite outcome. That is a deliberate change: it fixes the cold review's point about prepared statements left on the connection, and it agrees with `PLAN.md` section 4, "Dropped futures". But the record says the change follows lib/pq, which is false. Nothing records that Go differs here: the test comment says only "No Go test", and the E2c `withContextError` row speaks of the error, not of whether the statement runs.

Fix (records only; no code change is needed for fidelity):
1. Correct the two doc comments in `append.rs`. The Rust append sends the whole unnamed statement in one message. lib/pq sends the parse in a message of its own, waits for it, and then sends Bind and Execute. Both leave no prepared statement.
2. Record the difference where the replaced test and the MAPPING rows can be found: in the test's comment and in the `Store.appendBatch` row or a TIDY item. In Go a call abandoned at the parse, or while the statement runs, is cancelled by lib/pq's cancel request and stores nothing. A Rust append dropped at either point runs to its end and may store the event. Point to the E2c `withContextError` row and `PLAN.md` section 8 as the place where the store settles this.

If the lead wants lib/pq's outcome at the parse instead, that is a design question for the founder, not a fidelity fix.

## Round-1 points

| Round-1 point | Status at `cf8de7c` |
|---|---|
| The three batch tests of `append_get_by_seq_test.go` deferred with an untrue reason | Fixed. Each has its own "ported at the append" row citing the Rust tests, and the E2c row now names only `GivenALaterValidationFailure`, `GivenOneEvent_WhenUsingSingleOrBatchAppend` and the two `GetEventBySeq` tests. The reason given for those (A2c validation, the `GetEventBySeq` reads) is true. |
| Smaller point 1: `pg_locks` | Fixed. The row says `pg_stat_activity`, which `drop_tests::await_lock_wait_in` queries. |
| Smaller point 2: the zero returned with a conflict | Fixed. The E2c row names "the sequence with `ErrEventAlreadyExists` and 0 with `ErrIdempotencyConflict`". |
| No rows for `snapshot_retry_test.go`, the same-key test of `origin_integration_test.go`, the `AddEvent`/`AddEventBatch` cases of `context_error_test.go` | Fixed. Each has an E2c row, and each reason is true: `snapshot_append.go`'s own retry loop is not ported; the origin test's append half is the ported second idempotency test, and the rest is `AddEvent`'s return; the context error is the store's. |

## Citations checked

| Go test (`append_get_by_seq_test.go`) | Cited Rust test | Check |
|---|---|---|
| `TestPostgresAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_WhenAppended_ThenWritesNothing` | `duplicate_tests::given_a_key_repeated_with_another_payload_when_appended_then_it_conflicts_with_its_copy` | True. Go: `[duplicate/first, duplicate/second]`, `ErrIdempotencyConflict`, nothing stored. Rust, the `unstored` half: `[repeated/one, repeated/two]` gives `IdempotencyConflict { sequence: 0, PayloadDiffers }`. That is stronger than Go's class check. Neither key is written: the final count of 2 is the two rows stored before the test, and the `earliest` append also fails. The test's comment names the Go test. |
| `TestPostgresAddEventBatch_GivenAConflictingIDAlreadyInTheStore_WhenAppended_ThenWritesNothing` | `duplicate_tests::given_a_conflicting_stored_duplicate_when_a_batch_is_appended_then_nothing_from_the_batch_is_written` | True. The shape is the same: a stored key, then a batch of a new key followed by that key with another payload. Rust asserts the conflict with the stored sequence and reason, one row, its id and its data. Go asserts the class, one row and its id. The comment names the Go test. |
| `TestPostgresAddEventBatch_GivenAReferenceToAnEarlierEvent_WhenAppended_ThenResolvesItsSequence` | `retry_tests::given_a_batch_whose_second_sequence_is_taken_...` and `order_tests::given_a_large_batch_where_each_event_references_the_previous_...` | True. The retry test uses Go's two events (`domain-event`, then `reference-event` referring to position 0). It asserts len 2 and that the stored reference equals `seqs[0]`, with a gap marker added so that the batch also retries. The order test covers the case with no retry, 200 times over. The retry test's comment names the Go test. The order test does not, and MAPPING claims only that it asserts the behaviour. |

## Go tests and their status

This table is unchanged from round 1 except for the three rows above. Every row was checked again against MAPPING at `cf8de7c`.

| Go file | Go test | Status |
|---|---|---|
| `append_statement_order_test.go` | both (2) | ported: `order_tests::given_a_large_batch_when_appended_then_stored_sequences_increase_with_batch_position`, `order_tests::given_a_large_batch_where_each_event_references_the_previous_...` |
| `append_statement_duplicate_test.go` | all (3) | ported: `duplicate_tests::given_a_key_repeated_in_the_batch_and_already_stored_...`, `..._and_an_earlier_position_already_stored_...`, `..._and_nothing_stored_...` |
| `append_statement_race_test.go` | `TestAppendStatement_GivenGapFillersRacingForTheNextSequence_...` | ported: `retry_tests::given_gap_fillers_racing_for_the_next_sequence_...` |
| `append_statement_as_written_test.go` | `TestPrepareBatchEvent_GivenReferencesToTwoPositions_...` | ported: `append::tests::prepare_tests::given_references_to_two_positions_...` |
| `append_statement_sql_test.go` | `TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_...`, bound-value half | ported: `order_tests::given_markers_in_a_number_and_a_string_...`, `parameter_tests::given_a_batch_then_each_value_is_the_one_its_parameter_describes` (the text half was ported in P3) |
| `append_sequence_retry_test.go` | the first four | ported: `retry_tests::given_four_sequences_taken_...`, `..._five_sequences_taken_...`, `..._a_batch_whose_second_sequence_is_taken_...`, `..._a_concurrent_append_of_the_same_event_key_...` (Go's 200 ms sleep is replaced by a `pg_stat_activity` wait; not weaker) |
| `append_sequence_retry_test.go` | `TestAppendRetry_GivenAPoolOfOneConnection_...` | not applicable: E2b row (the pool) |
| `idempotency_conflict_test.go` | all (4, the third with 2 cases) | ported at the append: `duplicate_tests::given_an_identical_event_key_and_content_...`, `..._and_payload_with_different_origin_...`, `..._with_different_content_...` (both cases), `..._a_conflicting_stored_duplicate_...`. `AddEvent`'s return is E2c's (row). |
| `notification_channel_test.go` | `TestAddEvent_GivenAStoreOnItsOwnTable_...`, `TestAddEventBatch_GivenAListenerOnTheTablesChannel_...` | ported: `notify_tests::given_a_listener_on_the_tables_channel_when_an_event_is_appended_...`, `..._when_ten_events_are_appended_...` |
| `notification_channel_test.go` | `TestAppendEventFromSnapshot_..._Notified` | not applicable: E2c row |
| `notification_channel_test.go` | `TestAddEventBatch_GivenALiveStream_...` | not applicable: E5 row |
| `notify_failure_test.go` | `TestAddEvent_GivenPgNotifyFails_...`, `TestAddEventBatch_GivenPgNotifyFails_...` | ported but for the log: `notify_tests::given_pg_notify_fails_when_appending_...`, `..._when_ten_events_are_appended_...`. The Warn log is in the E2c row. |
| `notify_failure_test.go` | `TestAppendEventFromSnapshot_GivenPgNotifyFails_...` | not applicable: E2c row |
| `append_get_by_seq_test.go` | `TestPostgresAddEventBatch_GivenAnEmptyBatch_...` | ported: `order_tests::given_an_empty_batch_when_appended_then_no_sequences_and_nothing_runs` |
| `append_get_by_seq_test.go` | `..._GivenConflictingDuplicateIDsWithinTheBatch_...` | ported: see the citations above |
| `append_get_by_seq_test.go` | `..._GivenAConflictingIDAlreadyInTheStore_...` | ported: see the citations above |
| `append_get_by_seq_test.go` | `..._GivenAReferenceToAnEarlierEvent_...` | ported: see the citations above |
| `append_get_by_seq_test.go` | `..._GivenALaterValidationFailure_...`, `TestPostgresAppend_GivenOneEvent_...`, both `TestPostgresGetEventBySeq_*` | not applicable: E2c row |
| `append_statement_cache_test.go`, `append_statement_shapes_test.go` | all (4 + 1) | not applicable: E2b row |
| `append_catalogue_cancel_test.go`, `append_hold_window_test.go` | all (1 + 2) | not applicable: E8 row |
| `snapshot_retry_test.go` | `TestSnapshotAppend_GivenAGapFillerTookTheBuiltEventsSequence_...` | not applicable: E2c row (new) |
| `origin_integration_test.go` | `TestPostgresOrigin_GivenTheSameEventKeyWithDifferentOrigins_...` | not applicable: E2c row (new) |
| `context_error_test.go` | the `AddEvent` and `AddEventBatch` cases of `TestStoreCall_GivenAStatementBlockedOnALock_...` | not applicable: E2c row (new) |

Nothing is missing and nothing is weakened. The other Go test files that name append internals are `batched_historical_test.go` (a query test whose helper appends a batch), `append_statement_bench_test.go` and `append_concurrency_bench_test.go` (benchmarks). They assert no behaviour of this slice.

## Rust tests added in `cf8de7c` that no Go test asserts

Each was checked against the Go source at `d9c89c7`.

- `classify_tests.rs` (7 tests):
  - The closed-connection test and the not-JSON test on a table with no primary key. Supported: `sequenceTaken` returns before `primaryKeyName` when the code is not 23505, and `statementFailure` then wraps the error as `append statement: %w`. The cause texts are the driver's, which MAPPING's `cause_text` row records as differing between drivers.
  - Both keys stored first, where the first position is reported. Supported by `statementFailure`'s loop over the batch.
  - The three tests of a stored reference sent again, each a conflict. Supported: `readAppendResult`, `statementFailure` and `inBatchDuplicateError` each compare the stored row with `event.PreparedEvent`, whose data holds the markers and not the sequences.
  - The renamed primary key. Supported: `sequenceTaken` compares `pqErr.Constraint` with the name read from `pg_constraint`.
- `drop_read_tests.rs` (4 tests) and the changes to `drop_tests.rs`. Go has no form of these (`PLAN.md` section 8, "Cancellation by drop"). The reads change nothing, so "nothing stored" follows. The check that no prepared statement is left matches lib/pq, which uses the unnamed statement. The replaced test is the subject of the fail above.
- The round-1 findings on `failure_tests.rs`, `stored_failure_tests.rs`, `parameter_tests.rs`, `result_tests.rs`, `text_tests.rs` and `prepare_tests.rs` stand.
