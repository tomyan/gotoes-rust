Commit: e1bf7e35055a4b807c5a5f3c63329e29fd77cef3
Verdict: fail

# Fidelity review of slice E2a

Reviewed: branch `slice-E2a-main`, commits `c68b533` and `e1bf7e3`, against Go `gotoesdev/gotoes` at `d9c89c7`.
Tests run: `cargo nextest run -p gotoes-postgres append` under `timeout 60`: 79 passed in 3.4 s. The 38 database tests of `append_tests` were run three more times: 38 passed each time, 3.4 to 4.2 s.

## Why the verdict is fail

The brief asks that every Go test of the append either has a Rust test that names it, or has a MAPPING row that defers it with a true reason. Three tests of `append_get_by_seq_test.go` do neither:

- `TestPostgresAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_WhenAppended_ThenWritesNothing`
- `TestPostgresAddEventBatch_GivenAConflictingIDAlreadyInTheStore_WhenAppended_ThenWritesNothing`
- `TestPostgresAddEventBatch_GivenAReferenceToAnEarlierEvent_WhenAppended_ThenResolvesItsSequence`

MAPPING.md (section "Append (slice E2a)", the E2c row) defers them as part of "the rest of `append_get_by_seq_test.go`". The reason given is that they "need the store's methods, its errors and the logging facade (design choices 3 to 6) and `PreparedEvent` from slice A2c". That is not true of these three. Each one is an `AddEventBatch` and a check of the error class or of the stored rows. The slice ports tests of exactly that kind at the append: the four tests of `idempotency_conflict_test.go` and the three of `append_statement_duplicate_test.go` assert `ErrIdempotencyConflict` and `ErrEventAlreadyExists` through `Duplicate`. The stand-in `PreparedEvent` holds everything these three tests need.

Their behaviour is not lost. Rust tests already in the slice assert it, but none of them names these Go tests:

| Go test | Rust test that asserts the same behaviour |
|---|---|
| `..._GivenConflictingDuplicateIDsWithinTheBatch_...` | `duplicate_tests::given_a_key_repeated_with_another_payload_when_appended_then_it_conflicts_with_its_copy`, its `unstored` half: `[repeated/one, repeated/two]` gives `IdempotencyConflict { sequence: 0, PayloadDiffers }` and writes nothing. |
| `..._GivenAConflictingIDAlreadyInTheStore_...` | `duplicate_tests::given_a_conflicting_stored_duplicate_when_a_batch_is_appended_then_nothing_from_the_batch_is_written`: the same shape, a new event followed by a changed stored key, one row left. |
| `..._GivenAReferenceToAnEarlierEvent_...` | `retry_tests::given_a_batch_whose_second_sequence_is_taken_...`, which uses the same two-event batch with a reference to position 0, and `order_tests::given_a_large_batch_where_each_event_references_the_previous_...`. |

Fix: either port the three at the append, naming each one in a comment as the other ports do, or move them to the "ported" rows and cite the Rust tests above. Then take them out of the E2c row. Nothing else blocks a pass.

## Go tests and their status

### `append_statement_order_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestAppendStatement_GivenALargeBatch_..._ThenStoredSequencesIncreaseWithBatchPosition` | ported | `order_tests::given_a_large_batch_when_appended_then_stored_sequences_increase_with_batch_position`. Same 200 events, the same per-position order check, and the rows' seq and id against `seqs`. The table is read with SQL where Go uses `QueryEvents`. |
| `TestAppendStatement_GivenALargeBatchWhereEachEventReferencesThePrevious_...` | ported | `order_tests::given_a_large_batch_where_each_event_references_the_previous_...`. Same 200 events, and every reference is checked against the previous sequence. |

### `append_statement_duplicate_test.go`

| Go test | Status | Rust |
|---|---|---|
| `..._GivenAKeyRepeatedInTheBatchAndAlreadyStored_..._ThenTheStoredSequenceIsReported` | ported | `duplicate_tests::given_a_key_repeated_in_the_batch_and_already_stored_...`. Asserts `EventAlreadyExists { sequence: stored }` and 1 row. |
| `..._GivenAKeyRepeatedInTheBatchAndAnEarlierPositionAlreadyStored_...` | ported | `duplicate_tests::given_a_key_repeated_in_the_batch_and_an_earlier_position_already_stored_...`. Asserts the sequence and `PayloadDiffers`. |
| `..._GivenAKeyRepeatedInTheBatchAndNothingStored_..._WithNoSequence` | ported | `duplicate_tests::given_a_key_repeated_in_the_batch_and_nothing_stored_...`. Asserts sequence 0 and an empty table. |

### `append_statement_race_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestAppendStatement_GivenGapFillersRacingForTheNextSequence_...` | ported | `retry_tests::given_gap_fillers_racing_for_the_next_sequence_...`. The same 300 batches, the same error text for an exhausted batch, and a reference check on each success. It also checks that succeeded + exhausted = 300, that markers > 0, that failed attempts (consumed/2 − succeeded) > 0, and that the non-marker rows number 2 × succeeded. A filler error panics the filler task, and that panic is asserted after `abort`. This stands in for Go's `require.Empty(filler.errs)`. |

### `append_statement_as_written_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestPrepareBatchEvent_GivenReferencesToTwoPositions_...` | ported | `append::tests::prepare_tests::given_references_to_two_positions_...`. Asserts 3 markers and asserts the as-written bytes exactly, which is stronger than Go's `Equal(written)`. Go's `NotEqual(written, Data)` has no explicit assert, but the input data holds the markers and the as-written text is asserted literally, so nothing is weakened. Go encodes the payload through the registry; that is A2c's (the stand-in row in MAPPING). |

### `append_statement_sql_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestBuildAppendStatement_GivenOneShapeWithDifferentMarkers_...`, bound-value half | ported | `order_tests::given_markers_in_a_number_and_a_string_...`. This is the database test: each marker replaced, every column stored at its own position. `parameter_tests::given_a_batch_then_each_value_is_the_one_its_parameter_describes` checks that each marker is bound as its decimal digits and the data as text. The text half was ported in P3. |

### `append_sequence_retry_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestAppendRetry_GivenFourSequencesTakenByGapMarkers_..._ThenTheFifthAttemptSucceeds` | ported | `retry_tests::given_four_sequences_taken_...`. Asserts `seqs == [next+4]`, as Go does. It also asserts 5 clock reads; Go supports this because `runAppendStatement` reads `time.Now()` once per attempt. |
| `TestAppendRetry_GivenFiveSequencesTakenByGapMarkers_..._NamingEachLostSequence` | ported, stronger | `retry_tests::given_five_sequences_taken_...`. Asserts the whole text, which is Go's `appendBatch` `Errorf`, where Go checks that it contains each sequence. It also asserts that only the 5 markers are stored. |
| `TestAppendRetry_GivenABatchWhoseSecondSequenceIsTaken_...` | ported | `retry_tests::given_a_batch_whose_second_sequence_is_taken_...`. Asserts len 2, `seqs[0] > next+1`, no row at `next`, and that the reference resolves. |
| `TestAppendRetry_GivenAConcurrentAppendOfTheSameEventKey_..._NotRetried` | ported, timing replaced, not weaker | `retry_tests::given_a_concurrent_append_of_the_same_event_key_...`. Go sleeps 200 ms. Rust waits, at most 5 s, until `pg_stat_activity` shows a backend with `wait_event_type = 'Lock'` running a statement that names the table. That backend can only be the append's statement waiting on the held key: the statement has already taken its `nextval` and waits at the unique index. So `after_blocked_insert` is read after the append's sequence is consumed, every time, where Go only probably reads it then. The assertions are Go's: `EventAlreadyExists` (Go checks only the class, as Rust does), the result within 5 s, and no further identity value taken. The held insert has Go's `HoldAppend` columns. |
| `TestAppendRetry_GivenAPoolOfOneConnection_...` | not applicable: MAPPING row "with slice E2b" | True: it tests the pool (design choice 1). |

### `idempotency_conflict_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestPostgresAppend_GivenAnIdenticalEventKeyAndContent_..._KeepsOneEvent` | ported at the append; split stated | `duplicate_tests::given_an_identical_event_key_and_content_...`. `retrySeq == firstSeq` from `AddEvent` is deferred to E2c, and the MAPPING row says so. `duplicate.Sequence`, the single row and its data are asserted. |
| `..._GivenAnIdenticalEventKeyAndPayloadWithDifferentOrigin_..._KeepsTheOriginalOrigin` | ported at the append; split stated | `duplicate_tests::given_an_identical_event_key_and_payload_with_different_origin_...`. Rust also asserts the sequence, which Go asserts only through `retrySeq`. |
| `..._GivenAnIdenticalEventKeyWithDifferentContent_..._ReturnsAConflict...` (2 cases) | ported at the append; split stated | `duplicate_tests::given_an_identical_event_key_with_different_content_...`. Both cases, with the same reasons, sequence, row count, schema type and data. Go's `require.Zero(retrySeq)` is `AddEvent`'s return, deferred to E2c under "AddEvent returning the sequence with a duplicate error". |
| `TestPostgresAddEventBatch_GivenAConflictingStoredDuplicate_...` | ported | `duplicate_tests::given_a_conflicting_stored_duplicate_...`. |

### `notification_channel_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestAddEvent_GivenAStoreOnItsOwnTable_..._TheTablesChannelIsNotified` | database half ported, stronger | `notify_tests::given_a_listener_on_the_tables_channel_when_an_event_is_appended_...`. Go waits for a payload equal to seq. Rust asserts that exactly `[seq]` arrives before a sentinel. |
| `TestAppendEventFromSnapshot_..._Notified` | not applicable: MAPPING row "with slice E2c" | True: the snapshot path is not ported. |
| `TestAddEventBatch_GivenAListenerOnTheTablesChannel_..._HighestSequence` | ported | `notify_tests::given_a_listener_on_the_tables_channel_when_ten_events_are_appended_...`. The same sentinel method, len 10, and only the highest payload. |
| `TestAddEventBatch_GivenALiveStream_...` | not applicable: MAPPING row "with slice E5" | True: it reads a live stream. |

### `notify_failure_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestAddEvent_GivenPgNotifyFails_..._AWarningNamesIt` | ported but for the log; split stated | `notify_tests::given_pg_notify_fails_when_appending_...`. The append stands with 1 row. `NotifyFailure` names the table, the channel, the sequence, batch size 1 and the cause `simulated pg_notify failure`: every field Go's `requireNotifyWarning` checks. Writing the Warn is E2c's (MAPPING). |
| `TestAppendEventFromSnapshot_GivenPgNotifyFails_...` | not applicable: MAPPING row "with slice E2c" | True. |
| `TestAddEventBatch_GivenPgNotifyFails_..._HighestSequenceAndTheBatchSize` | ported but for the log; split stated | `notify_tests::given_pg_notify_fails_when_ten_events_are_appended_...`. 10 rows, the highest sequence, `batch_size` 10, table, channel and cause. Go's "exactly one warning" corresponds to the single `Option<NotifyFailure>`; counting the log lines is E2c's. |

### `append_get_by_seq_test.go`

| Go test | Status | Rust |
|---|---|---|
| `TestPostgresAddEventBatch_GivenAnEmptyBatch_..._ReturnsNoSequences` | ported at the append | `order_tests::given_an_empty_batch_when_appended_then_no_sequences_and_nothing_runs`. This is stronger: it runs on a closed client and reads no clock. Go returns before preparing or reading the clock, so the source supports both. |
| `TestPostgresAddEventBatch_GivenALaterValidationFailure_...` | not applicable: MAPPING row "with slice E2c" | True: validation is `store.PrepareBatchEvent`, slice A2c. |
| `TestPostgresAddEventBatch_GivenConflictingDuplicateIDsWithinTheBatch_...` | **deferred with an untrue reason** (see above) | Its behaviour is asserted by `duplicate_tests::given_a_key_repeated_with_another_payload_...`. |
| `TestPostgresAddEventBatch_GivenAConflictingIDAlreadyInTheStore_...` | **deferred with an untrue reason** | Its behaviour is asserted by `duplicate_tests::given_a_conflicting_stored_duplicate_...`. |
| `TestPostgresAddEventBatch_GivenAReferenceToAnEarlierEvent_...` | **deferred with an untrue reason** | Its behaviour is asserted by `retry_tests::given_a_batch_whose_second_sequence_is_taken_...`. |
| `TestPostgresAppend_GivenOneEvent_WhenUsingSingleOrBatchAppend_...` | not applicable: E2c | True: it compares `AddEvent` with `AddEventBatch` through `GetEventBySeq`. |
| `TestPostgresGetEventBySeq_GivenAMissingSequence_...`, `..._GivenAnExpiredEvent_...` | not applicable: E2c | True: these are reads, not the append. |

### `append_statement_cache_test.go`, `append_statement_shapes_test.go`

| Go test | Status |
|---|---|
| `TestAppendStatementCache_*` (4) | not applicable: MAPPING row "with slice E2b". True: the cache is not ported (design choice 2). |
| `TestAppendStatement_GivenMoreBatchShapesThanTheCacheHolds_...` | not applicable: E2b. True. |

### `append_catalogue_cancel_test.go`, `append_hold_window_test.go`

| Go test | Status |
|---|---|
| `TestAddEvent_GivenAFreshStoreWhoseIdentitySequenceReadIsInFlight_...` (cancel, deadline) | not applicable: MAPPING row "with slice E8". True: a context error through a freezing proxy and the store. Its last part, that a failed catalogue read is not kept and the next append works, is asserted at the append by `failure_tests::given_catalogue_reads_then_names_are_kept_once_read_and_failures_are_not` and `given_an_empty_sequence_name_...`. |
| `TestHoldWindow_*` (2) | not applicable: E8. True: they need the freezing proxy and a pool of one through the store. `drop_tests.rs` covers a related point, a statement committed without its caller. It does not cover Go's assertion that a gap fill at that sequence does not wait; that stays owed by E8, as the row says. |

## Other Go tests that reach the append and have no MAPPING row

None of these tests E2a's code alone, and none is lost by this slice. They have no row anywhere in MAPPING.md, so they should get one with E2c:

- `snapshot_retry_test.go`, `TestSnapshotAppend_GivenAGapFillerTookTheBuiltEventsSequence_...`. It tests `snapshot_append.go`'s own retry loop, which E2a does not port. The E2a section names only the snapshot notification tests.
- `origin_integration_test.go`, `TestPostgresOrigin_GivenTheSameEventKeyWithDifferentOrigins_..._KeepsTheFirstOrigin`. Its append half has the same behaviour as the ported second idempotency test, and the rest is `AddEvent`'s return.
- `context_error_test.go`, the `AddEvent` and `AddEventBatch` cases of `TestStoreCall_GivenAStatementBlockedOnALock_...`. This is the store's context error.

## Rust tests that assert behaviour no Go test asserts

Each was checked against the Go source at `d9c89c7`:

- `failure_tests.rs` (10 tests). The error texts are Go's `Errorf` texts in `append.go`, `append_statement.go` and `sequence_taken.go`. The order holds too: the in-batch duplicate read comes before the identity sequence read, as in `runAppendStatement`. Covered: the empty or NULL sequence name refused, a non-primary-key unique violation reported "unread", the `sequence not named by PostgreSQL:` detail, no primary key giving `sql: no rows in result set`, and catalogue names kept and failures not kept. All are supported by the source. TIDY item 8 records them.
- `stored_failure_tests.rs` (3 tests). These assert behaviour Go does not have. On a table whose `seq` is `integer`, Go's lib/pq scans the value into `int64` and the append succeeds; the Rust append fails `read append result` or `check event N for duplicates` or `read event N after duplicate insert`. The error texts are Go's, but the trigger is Rust only. The tests' header and TIDY item 6.3 state this as a difference for the founder. It is not a fidelity loss, but it is Rust-only behaviour that the tests fix in place.
- `drop_tests.rs` (3 tests). Go has no form of this; `PLAN.md` section 8, "Cancellation by drop", supports it. The notify-drop test's claim that "the event stands" matches Go's `notifyCommitted`, which runs after the commit.
- `order_tests::given_a_creation_time_with_nanoseconds_...` and `parameter_tests.rs`. These assert lib/pq v1.10.9 `FormatTimestamp` text and server rounding, which are recorded in `golden/gen/pq_format_timestamp.go.txt`. They are supported.
- `result_tests.rs`, `text_tests.rs`, and the rest of `prepare_tests.rs`. They follow `readAppendResult` (any non-`existing` row counts as inserted; NULL schema type and data compare as empty), `prepareBatch` (the first repeat against the first copy, as written) and Go's query texts. All are supported.

## Smaller points

1. MAPPING.md, the `append_sequence_retry_test.go` row, says the port "waits until `pg_locks` shows the wait". The code (`drop_tests::await_lock_wait`) queries `pg_stat_activity` for `wait_event_type = 'Lock'`. The row should say `pg_stat_activity`.
2. `idempotency_conflict_test.go`'s third test also asserts `retrySeq == 0` for a conflict. The E2c row's wording, "`AddEvent` returning the sequence with a duplicate error", covers the duplicate case. It would be clearer if it also named the zero returned with a conflict.
